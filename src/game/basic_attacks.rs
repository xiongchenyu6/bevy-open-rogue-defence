//! Weapon-led basic attacks. Melee contact uses the same damage resolver as ranged hits.
use bevy::prelude::*;

use super::combat::{EliteAffix, queue_melee_contact};
use super::fx::Fx;
use super::{Enemy, GameSession, Hero, HeroKind, HeroVitals};

mod class_mechanics;
pub(crate) use class_mechanics::next_ricochet_target;
pub use class_mechanics::{
    ClassBasicStats, RICOCHET_DAMAGE_RATIO, RICOCHET_RANGE, Ricochet, class_basic_stats,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BasicWeapon {
    Sword,
    Daggers,
    Axe,
    Crossbow,
    Storm,
    Spirit,
    Star,
    Frost,
}

pub(crate) const fn weapon(kind: HeroKind) -> BasicWeapon {
    match kind {
        HeroKind::StoneWarden | HeroKind::SolarVanguard => BasicWeapon::Sword,
        HeroKind::TideWalker | HeroKind::RiftDancer => BasicWeapon::Daggers,
        HeroKind::IronBerserker | HeroKind::VoidReaper => BasicWeapon::Axe,
        HeroKind::EmberRanger | HeroKind::GroveArtificer => BasicWeapon::Crossbow,
        HeroKind::StormSavant => BasicWeapon::Storm,
        HeroKind::SpiritKeeper => BasicWeapon::Spirit,
        HeroKind::StarWagerer => BasicWeapon::Star,
        HeroKind::FrostOracle => BasicWeapon::Frost,
    }
}

impl BasicWeapon {
    pub(crate) const fn melee(self) -> bool {
        matches!(self, Self::Sword | Self::Daggers | Self::Axe)
    }
    pub(crate) fn range(self, ranged_range: f32) -> f32 {
        match self {
            Self::Sword => 2.2,
            Self::Daggers => 1.8,
            Self::Axe => 2.6,
            _ => ranged_range,
        }
    }
    fn half_angle(self) -> f32 {
        match self {
            Self::Daggers => 0.72,
            Self::Axe => 1.05,
            _ => 0.88,
        }
    }
}

#[derive(Resource, Default)]
pub(crate) struct BasicAttackAim(pub(crate) Option<Vec3>);

/// The way a blade takes: share of a circle, seconds, whether it comes back the other way.
const fn sweep(kind: HeroKind) -> (f32, f32, bool) {
    match kind {
        HeroKind::StoneWarden => (0.40, 0.26, false),
        HeroKind::SolarVanguard => (0.46, 0.22, false),
        HeroKind::TideWalker => (0.36, 0.20, true),
        HeroKind::RiftDancer => (0.42, 0.16, true),
        HeroKind::IronBerserker => (0.62, 0.28, false),
        _ => (-0.70, 0.30, false),
    }
}

/// The blade is seen at the moment it cuts.
fn show_swing(fx: &mut Fx, kind: HeroKind, origin: Vec3, along: Vec3, range: f32) {
    let colour = super::hero::colour(kind);
    let (turns, life, back) = sweep(kind);
    let at = origin + Vec3::Y * 1.15;
    fx.slash(at, along, range * 1.05, turns, colour, life);
    if back {
        fx.slash(at + Vec3::Y * 0.2, along, range * 0.9, -turns, colour, life);
    }
    if kind == HeroKind::StoneWarden {
        fx.dust(origin + along * range * 0.75, 0.45, 2);
    }
}

#[derive(Component)]
pub(crate) struct PendingSwing {
    pub(crate) whoosh_consumed: bool,
    pub(crate) hero: Entity,
    pub(crate) target: Entity,
    pub(crate) kind: HeroKind,
    pub(crate) direction: Vec3,
    pub(crate) damage: f32,
    pub(crate) hit_limit: usize,
    pub(crate) remaining: f32,
}

pub(crate) fn swing_windup(kind: HeroKind, interval: f32) -> f32 {
    // Match each verified authored downswing; uncalibrated axes keep their
    // existing timing. Native 30Hz traces include the actual action window.
    let phase = match weapon(kind) {
        BasicWeapon::Sword => 0.60,
        BasicWeapon::Daggers => 0.50,
        _ => 0.42,
    };
    interval.clamp(0.03, 0.45) * phase
}

/// Targets are checked at weapon contact, not at attack start; a dodged swing misses.
pub(crate) fn melee_targets(
    origin: Vec3,
    direction: Vec3,
    range: f32,
    half_angle: f32,
    limit: usize,
    primary: Entity,
    candidates: &[(Entity, Vec3)],
) -> Vec<(Entity, Vec3)> {
    let forward = direction.with_y(0.0).normalize_or_zero();
    let mut hits: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|(_, position)| {
            let delta = (*position - origin).with_y(0.0);
            delta.length_squared() <= range * range
                && (delta.length_squared() < 0.0001
                    || forward.dot(delta.normalize_or_zero()) >= half_angle.cos())
        })
        .collect();
    hits.sort_by(|a, b| {
        (a.0 != primary)
            .cmp(&(b.0 != primary))
            .then_with(|| {
                a.1.distance_squared(origin)
                    .total_cmp(&b.1.distance_squared(origin))
            })
            .then_with(|| a.0.to_bits().cmp(&b.0.to_bits()))
    });
    hits.truncate(limit);
    hits
}

pub(crate) fn resolve_swings(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    vitals: Res<HeroVitals>,
    build: Option<Res<super::PlayerBuild>>,
    mut fx: ResMut<Fx>,
    heroes: Query<&Transform, With<Hero>>,
    enemies: Query<(Entity, &Transform, &Enemy, Option<&EliteAffix>)>,
    mut swings: Query<(
        Entity,
        &mut PendingSwing,
        Option<&super::hero_fusion::FusionAttack>,
    )>,
) {
    let candidates: Vec<_> = enemies
        .iter()
        .filter(|(_, _, enemy, affix)| {
            enemy.hp > 0.0 && !affix.is_some_and(|affix| affix.is_volatile_pending())
        })
        .map(|(entity, transform, ..)| (entity, transform.translation))
        .collect();
    for (entity, mut swing, fusion) in &mut swings {
        if session.finished
            || !vitals.can_act()
            || (swing.kind != vitals.kind && fusion.is_none())
            || !heroes.contains(swing.hero)
        {
            commands.entity(entity).despawn();
            continue;
        }
        if session.paused {
            continue;
        }
        swing.remaining -= time.delta_secs();
        if swing.remaining > 0.0 {
            continue;
        }
        let Ok(hero) = heroes.get(swing.hero) else {
            commands.entity(entity).despawn();
            continue;
        };
        let origin = fusion.map_or(hero.translation, |fusion| fusion.origin);
        let profile = weapon(swing.kind);
        let fallback = super::PlayerBuild::default();
        let stats = class_basic_stats(
            swing.kind,
            vitals.level,
            build.as_deref().unwrap_or(&fallback),
        );
        let range = stats.range;
        show_swing(&mut fx, swing.kind, origin, swing.direction, range);
        let hits = melee_targets(
            origin,
            swing.direction,
            range,
            profile.half_angle(),
            swing.hit_limit,
            swing.target,
            &candidates,
        );
        for (index, (target, position)) in hits.into_iter().enumerate() {
            let damage = swing.damage * if index == 0 { 1.0 } else { stats.cleave_ratio };
            let contact = queue_melee_contact(&mut commands, target, position, damage);
            if let Some(fusion) = fusion {
                commands
                    .entity(contact)
                    .insert((*fusion, super::hero_fusion::profile(swing.kind)));
            }
        }
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swing_hits_no_more_than_its_budget() {
        let primary = Entity::from_bits(1);
        let other = Entity::from_bits(2);
        let outside = Entity::from_bits(3);
        for kind in HeroKind::ALL
            .into_iter()
            .filter(|kind| weapon(*kind).melee())
        {
            let profile = weapon(kind);
            let range = profile.range(99.0);
            let candidates = [
                (primary, Vec3::NEG_Z * range * 0.9),
                (other, Vec3::NEG_Z * range * 0.5),
                (outside, Vec3::NEG_Z * (range + 0.01)),
            ];
            let hits = melee_targets(
                Vec3::ZERO,
                Vec3::NEG_Z,
                range,
                profile.half_angle(),
                1,
                primary,
                &candidates,
            );
            assert_eq!(hits, vec![candidates[0]], "{kind:?}");
        }
    }

    #[test]
    fn weapon_profiles_match_the_authored_equipment() {
        assert_eq!(
            HeroKind::ALL
                .into_iter()
                .filter(|kind| weapon(*kind).melee())
                .count(),
            6
        );
        assert_eq!(weapon(HeroKind::TideWalker), BasicWeapon::Daggers);
        assert_eq!(weapon(HeroKind::GroveArtificer), BasicWeapon::Crossbow);
        assert_eq!(weapon(HeroKind::FrostOracle), BasicWeapon::Frost);
        assert!(weapon(HeroKind::IronBerserker).range(99.0) < 3.0);
    }
    #[test]
    fn melee_contact_rejects_far_and_behind_targets_and_respects_hit_budget() {
        let ids = [
            Entity::from_bits(1),
            Entity::from_bits(2),
            Entity::from_bits(3),
            Entity::from_bits(4),
        ];
        let candidates = [
            (ids[0], Vec3::new(0.0, 0.0, -1.5)),
            (ids[1], Vec3::new(0.0, 0.0, -8.0)),
            (ids[2], Vec3::new(0.0, 0.0, 1.0)),
            (ids[3], Vec3::new(0.4, 0.0, -1.0)),
        ];
        let hits = melee_targets(Vec3::ZERO, Vec3::NEG_Z, 2.2, 0.88, 1, ids[0], &candidates);
        assert_eq!(hits, vec![candidates[0]]);
        let hits = melee_targets(Vec3::ZERO, Vec3::NEG_Z, 2.2, 0.88, 2, ids[0], &candidates);
        assert_eq!(hits, vec![candidates[0], candidates[3]]);
    }
    #[test]
    fn faster_attacks_keep_contact_inside_the_animation_window() {
        for kind in HeroKind::ALL {
            for interval in [0.03, 0.1, 0.45, 1.0] {
                let contact = swing_windup(kind, interval);
                assert!(contact > 0.0 && contact < interval.min(0.45));
            }
        }
        assert!(swing_windup(HeroKind::StoneWarden, 1.0) > 0.45 * 0.50);
        assert_eq!(
            swing_windup(HeroKind::SolarVanguard, 1.0),
            swing_windup(HeroKind::StoneWarden, 1.0)
        );
    }

    #[test]
    fn pending_swings_freeze_on_pause_but_cancel_on_hero_change_death_or_finish() {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<GameSession>()
            .init_resource::<HeroVitals>()
            .init_resource::<Fx>();
        let hero = app.world_mut().spawn((Hero, Transform::default())).id();
        app.world_mut().resource_mut::<HeroVitals>().kind = HeroKind::StoneWarden;
        app.world_mut().resource_mut::<GameSession>().paused = true;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(1));
        let spawn = |world: &mut World| {
            world
                .spawn(PendingSwing {
                    whoosh_consumed: false,
                    hero,
                    target: hero,
                    kind: HeroKind::StoneWarden,
                    direction: Vec3::X,
                    damage: 10.0,
                    hit_limit: 1,
                    remaining: 0.12,
                })
                .id()
        };
        let swing = spawn(app.world_mut());
        app.world_mut().run_system_once(resolve_swings).unwrap();
        assert_eq!(
            app.world().get::<PendingSwing>(swing).unwrap().remaining,
            0.12
        );
        app.world_mut().resource_mut::<HeroVitals>().kind = HeroKind::FrostOracle;
        app.world_mut().run_system_once(resolve_swings).unwrap();
        assert!(
            app.world().get_entity(swing).is_err(),
            "hero changes invalidate old weapon attacks even while paused"
        );
        app.world_mut().resource_mut::<HeroVitals>().kind = HeroKind::StoneWarden;
        let swing = spawn(app.world_mut());
        app.world_mut().resource_mut::<HeroVitals>().alive = false;
        app.world_mut().run_system_once(resolve_swings).unwrap();
        assert!(app.world().get_entity(swing).is_err());
        app.world_mut().resource_mut::<HeroVitals>().alive = true;
        let swing = spawn(app.world_mut());
        app.world_mut().resource_mut::<GameSession>().finished = true;
        app.world_mut().run_system_once(resolve_swings).unwrap();
        assert!(app.world().get_entity(swing).is_err());
    }
}
