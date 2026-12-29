//! A shot leaves the weapon when the arm is there, not when the attack is decided.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct NativeShot {
    pub kind: HeroKind,
    pub level: u32,
    pub direction: Vec3,
    pub damage: f32,
    pub speed: f32,
    pub pierce: u8,
    pub bounces: u8,
}

/// When the weapon lets go, as a share of the time from one attack to the next.
pub(super) fn release_phase(kind: HeroKind) -> f32 {
    match kind {
        HeroKind::EmberRanger => 0.25,
        HeroKind::StormSavant => 0.33,
        _ => 0.30,
    }
}

/// Height at which the rules move shots. They are drawn at the height of the weapon.
pub(crate) const LANE_HEIGHT: f32 = 0.25;

#[derive(Component)]
pub(crate) struct PendingRangedShot {
    hero: Entity,
    shot: NativeShot,
    remaining: f32,
    new: bool,
}

impl PendingRangedShot {
    pub(super) fn new(hero: Entity, shot: NativeShot, remaining: f32) -> Self {
        Self {
            hero,
            shot,
            remaining,
            new: true,
        }
    }

    pub(crate) fn blow(&self) -> super::super::deeds::Blow {
        super::super::deeds::Blow {
            contact: self.remaining.max(0.0),
            direction: self.shot.direction,
        }
    }
}

/// Lets a shot fly. This never commits an attack, rolls RNG, or selects a target.
pub(super) fn emit(
    commands: &mut Commands,
    origin: Vec3,
    figure: Option<&Figure>,
    shot: NativeShot,
    first_travel: f32,
) -> Entity {
    let lane = origin + Vec3::Y * LANE_HEIGHT;
    let muzzle = missiles::muzzle(figure, origin, shot.direction);
    let profile = if basic_attacks::weapon(shot.kind) == basic_attacks::BasicWeapon::Crossbow {
        DamageProfile::PHYSICAL_ATTACK.as_arrow()
    } else {
        DamageProfile::PHYSICAL_ATTACK
    };
    let grown = 1.0 + 0.015 * shot.level.min(30) as f32;
    let mut entity = commands.spawn((
        Transform::from_translation(lane).looking_to(shot.direction, Vec3::Y),
        Projectile {
            velocity: shot.direction * shot.speed,
            damage: shot.damage,
            radius: 0.48,
            remaining_hits: shot.pierce,
            lifetime: 1.4,
        },
        profile,
        missiles::of_class(shot.kind)
            .grown(grown)
            .leaving(muzzle, lane),
        ProjectileFirstFrameTravel(first_travel),
    ));
    if shot.bounces > 0 {
        entity.insert(basic_attacks::Ricochet::new(shot.bounces));
    }
    entity.id()
}

pub(super) fn release_pending(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    vitals: Res<HeroVitals>,
    controls: Res<SkillRuntime>,
    mut fx: ResMut<Fx>,
    heroes: Query<(&Transform, Option<&Figure>), With<Hero>>,
    mut shots: Query<(Entity, &mut PendingRangedShot)>,
) {
    for (entity, mut pending) in &mut shots {
        if session.finished
            || !vitals.can_act()
            || vitals.kind != pending.shot.kind
            || !heroes.contains(pending.hero)
            || controls.actions_blocked(pending.hero)
        {
            commands.entity(entity).despawn();
            continue;
        }
        if session.paused {
            continue;
        }
        // Creation already includes completion age. Do not subtract this frame twice.
        if pending.new {
            pending.new = false;
        } else {
            pending.remaining -= time.delta_secs();
        }
        if pending.remaining > 0.0 {
            continue;
        }
        let Ok((hero, figure)) = heroes.get(pending.hero) else {
            continue;
        };
        // Only the portion after release travels, including a catch-up launch
        // already due within this update.
        let travel = (-pending.remaining).clamp(0.0, time.delta_secs().max(0.0));
        let shot = pending.shot;
        emit(&mut commands, hero.translation, figure, shot, travel);
        let muzzle = missiles::muzzle(figure, hero.translation, shot.direction);
        fx.flash(
            muzzle,
            shot.direction,
            0.55,
            missiles::of_class(shot.kind).colour(),
            0.9,
        );
        commands.entity(entity).despawn();
    }
}
