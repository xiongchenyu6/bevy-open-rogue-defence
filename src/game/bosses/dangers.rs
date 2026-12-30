use super::COLOURS;
use crate::game::{
    BossEnemy, Core, Enemy, GameSession, Hero, HeroVitals,
    bonds::DamageElement,
    fx::{Chip, Fx, Mote, Pool, Shape, Solid},
    resources::Foe,
    road_collision::PARAPET,
};
use bevy::prelude::*;

#[derive(Debug, Clone, Copy)]
pub enum BossDangerShape {
    Circle,
    Lane { half_width: f32, length: f32 },
}

/// Exact warning and damage geometry. Visuals must use this component rather
/// than a separately estimated decorative radius.
#[derive(Component, Debug, Clone, Copy)]
pub struct BossTelegraph {
    pub boss: Entity,
    pub index: u8,
    pub kind: u8,
    pub origin: Vec3,
    pub target: Vec3,
    pub remaining: f32,
    pub duration: f32,
    pub radius: f32,
    pub enraged: bool,
    pub shape: BossDangerShape,
    pub active: bool,
    /// Against the commander, and against the wall.
    damage: f32,
    breach: f32,
    active_secs: f32,
    tick_remaining: f32,
    /// The moment it broke loose has been shown.
    shown: bool,
}

/// The kind of a danger that comes flying, between two of the great blows.
const THROWN: u8 = 2;
/// From the hand to the ground.
const FLIGHT: f32 = 1.05;

#[derive(Message, Debug, Clone, Copy)]
pub struct BossPhaseCue {
    pub boss: Entity,
    pub index: u8,
    pub origin: Vec3,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_dangers(
    commands: &mut Commands,
    boss: Entity,
    index: usize,
    origin: Vec3,
    hero: Option<Vec3>,
    gate: Option<Vec3>,
    session: &GameSession,
    variant: u8,
    enraged: bool,
    (damage, breach): (f32, f32),
    warning: f32,
) {
    let mut target = hero.unwrap_or(origin - Vec3::X * 6.0);
    // Nothing is aimed at a place behind the wall while it stands.
    if let Some(gate) = gate
        && session.core_hp > 0.0
        && session.gate_revive_remaining <= 0.0
        && origin.x >= gate.x
        && origin.z.abs() <= PARAPET
    {
        target.x = target.x.max(gate.x + 1.9);
    }
    target.y = 0.0;
    let secondary = !variant.is_multiple_of(2);
    let growth = if enraged { 1.25 } else { 1.0 };
    let (shape, radius, active_secs, center) = match (index, secondary) {
        (0, false) => (
            BossDangerShape::Lane {
                half_width: 1.25 * growth,
                length: 7.0,
            },
            1.25 * growth,
            0.1,
            target,
        ),
        (0, true) => (BossDangerShape::Circle, 2.6 * growth, 3.0, target),
        (1, false) => (
            BossDangerShape::Lane {
                half_width: 2.2 * growth,
                length: 16.0,
            },
            2.2 * growth,
            0.1,
            target,
        ),
        (1, true) => (BossDangerShape::Circle, 3.4 * growth, 2.0, target),
        (2, _) => (BossDangerShape::Circle, 1.7 * growth, 0.1, target),
        (3, _) => (
            BossDangerShape::Lane {
                half_width: 0.8 * growth,
                length: 20.0,
            },
            0.8 * growth,
            0.1,
            target,
        ),
        (4, _) => (BossDangerShape::Circle, 2.8 * growth, 4.0, target),
        _ => unreachable!(),
    };
    let count = if index == 2 && secondary {
        if enraged { 5 } else { 3 }
    } else if index == 3 && secondary {
        if enraged { 3 } else { 2 }
    } else {
        1
    };
    let power = if enraged { 1.6 } else { 1.2 };
    for mark in 0..count {
        let offset = (mark as f32 - (count - 1) as f32 * 0.5) * 2.4;
        let center = center + Vec3::Z * offset;
        commands.spawn((
            Name::new("Boss danger"),
            BossTelegraph {
                boss,
                index: index as u8,
                kind: u8::from(secondary),
                origin,
                target: center,
                remaining: warning,
                duration: warning,
                radius,
                enraged,
                shape,
                active: false,
                damage: damage * power,
                breach: breach * power,
                active_secs,
                tick_remaining: 0.0,
                shown: false,
            },
        ));
    }
}

/// Whoever keeps away from a boss that hacks at the gate is not forgotten by it.
pub(super) fn throw(
    commands: &mut Commands,
    boss: Entity,
    index: usize,
    origin: Vec3,
    hero: Vec3,
    damage: f32,
    enraged: bool,
) {
    commands.spawn((
        Name::new("Boss throw"),
        BossTelegraph {
            boss,
            index: index as u8,
            kind: THROWN,
            origin,
            target: hero.with_y(0.0),
            remaining: FLIGHT,
            duration: FLIGHT,
            radius: 1.7,
            enraged,
            shape: BossDangerShape::Circle,
            active: false,
            damage: damage * 0.8,
            breach: 0.0,
            active_secs: 0.1,
            tick_remaining: 0.0,
            shown: false,
        },
    ));
}

fn contains(danger: &BossTelegraph, point: Vec3) -> bool {
    let point = point.xz();
    match danger.shape {
        BossDangerShape::Circle => point.distance(danger.target.xz()) <= danger.radius,
        BossDangerShape::Lane { half_width, length } => {
            let direction = (danger.target.xz() - danger.origin.xz()).normalize_or(Vec2::NEG_X);
            let relative = point - danger.origin.xz();
            let along = relative.dot(direction);
            along >= 0.0 && along <= length && relative.perp_dot(direction).abs() <= half_width
        }
    }
}

fn apply_danger_damage(danger: &BossTelegraph, vitals: &mut HeroVitals) -> f32 {
    if (danger.index == 0 && danger.kind == 0) || danger.index == 2 {
        vitals.take_physical_damage(danger.damage)
    } else {
        vitals.take_magical_damage(danger.damage)
    }
}

fn gate_collision_point(danger: &BossTelegraph, gate: Vec3) -> Vec3 {
    let z = match danger.shape {
        BossDangerShape::Circle => danger.target.z,
        BossDangerShape::Lane { .. } => {
            let direction = danger.target - danger.origin;
            if direction.x.abs() > 0.001 {
                danger.origin.z + direction.z * (gate.x - danger.origin.x) / direction.x
            } else {
                danger.origin.z
            }
        }
    };
    Vec3::new(gate.x, gate.y, z.clamp(-PARAPET, PARAPET))
}

pub(super) fn tick_dangers(
    mut commands: Commands,
    time: Res<Time>,
    controls: Res<crate::game::skills::SkillRuntime>,
    mut session: ResMut<GameSession>,
    mut vitals: ResMut<HeroVitals>,
    bosses: Query<&Enemy, With<BossEnemy>>,
    hero: Query<&Transform, With<Hero>>,
    gate: Query<&Transform, With<Core>>,
    mut dangers: Query<(Entity, &mut BossTelegraph)>,
) {
    for (entity, mut danger) in &mut dangers {
        if session.finished || !bosses.get(danger.boss).is_ok_and(|enemy| enemy.hp > 0.0) {
            commands.entity(entity).despawn();
            continue;
        }
        if session.paused || session.save_active {
            continue;
        }
        // Inactive telegraphs belong to the boss-held pending windup.
        // Pause their warning with pending; released active hazards keep running.
        let delta = if danger.active {
            time.delta_secs()
        } else {
            controls.action_delta(danger.boss, time.delta_secs())
        };
        if !danger.active
            && (controls.actions_blocked(danger.boss) || (delta <= 0.0 && time.delta_secs() > 0.0))
        {
            continue;
        }
        danger.remaining -= delta;
        if danger.remaining > 0.0 {
            continue;
        }
        if !danger.active {
            danger.active = true;
            danger.remaining = danger.active_secs;
        }
        danger.tick_remaining -= delta;
        if danger.tick_remaining <= 0.0 {
            danger.tick_remaining = 0.5;
            let gate_position = gate.single().ok().map(|transform| transform.translation);
            let gate_alive = session.core_hp > 0.0 && session.gate_revive_remaining <= 0.0;
            if let Some(gate) = gate_position
                && gate_alive
                && contains(&danger, gate_collision_point(&danger, gate))
            {
                session.core_hp = (session.core_hp - danger.breach).max(0.0);
            }
            if let Ok(hero) = hero.single()
                && contains(&danger, hero.translation)
            {
                let dealt = apply_danger_damage(&danger, &mut vitals);
                if dealt > 0.0 {
                    vitals.struck_by = Some(Foe::Boss(danger.index));
                }
                if dealt > 0.0 && danger.index == 1 && danger.kind != THROWN {
                    vitals.stunned_remaining = vitals.stunned_remaining.max(0.45);
                }
            }
        }
        if danger.remaining <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// A lane as it is: where it starts and ends.
fn lane(danger: &BossTelegraph, length: f32) -> (Vec3, Vec3) {
    let from = danger.origin.with_y(0.0);
    let along = (danger.target - danger.origin)
        .with_y(0.0)
        .normalize_or(Vec3::NEG_X);
    (from, from + along * length)
}

/// Red ground before it strikes, then what strikes, then what stays on the ground.
pub(super) fn show_dangers(
    time: Res<Time>,
    session: Res<GameSession>,
    mut fx: ResMut<Fx>,
    mut dangers: Query<&mut BossTelegraph>,
) {
    let dt = if session.paused {
        0.0
    } else {
        time.delta_secs()
    };
    for mut danger in &mut dangers {
        if !danger.active {
            let filled = 1.0 - danger.remaining / danger.duration.max(0.01);
            match danger.shape {
                BossDangerShape::Circle => {
                    fx.warn(danger.target, danger.radius, filled);
                    if danger.kind == THROWN {
                        let from = danger.origin + Vec3::new(-0.6, 3.0, 0.0);
                        let high = (filled * std::f32::consts::PI).sin() * 2.2;
                        let at = from.lerp(danger.target, filled) + Vec3::Y * high;
                        thrown(&mut fx, &danger, at, filled, dt);
                    }
                }
                BossDangerShape::Lane { half_width, length } => {
                    let (from, to) = lane(&danger, length);
                    fx.warn_strip(from, to, half_width, filled);
                }
            }
            continue;
        }
        if !danger.shown {
            danger.shown = true;
            break_loose(&mut fx, &danger);
        }
        // burning ground, a whirlpool, a cloud of spores
        if danger.active_secs > 0.5 {
            let pool = match danger.index {
                0 => Pool::Fire,
                1 => Pool::Whirl,
                _ => Pool::Poison,
            };
            let colour = COLOURS[usize::from(danger.index.min(4))];
            let left = (danger.remaining / 0.4).min(1.0);
            fx.pool(danger.target, danger.radius, pool, colour, left, dt);
        }
    }
}

/// A rock out of the fire or out of the wood, and from the others a ball of what they are made of.
fn thrown(fx: &mut Fx, danger: &BossTelegraph, at: Vec3, filled: f32, dt: f32) {
    let colour = COLOURS[usize::from(danger.index.min(4))];
    if matches!(danger.index, 0 | 4) {
        let burning = danger.index == 0;
        let mut rock = Chip::new(Solid::Stone, at, 1.5);
        rock.turn = Quat::from_euler(EulerRot::XYZ, filled * 9.0, 0.4, filled * 6.0);
        rock.colour = if burning {
            Vec3::new(0.10, 0.07, 0.06)
        } else {
            Vec3::new(0.30, 0.24, 0.12)
        };
        rock.glow = if burning { 2.6 } else { 0.0 };
        fx.show_chip(rock);
        if fx.unit() < dt * 30.0 {
            let aside = fx.anywhere() * 0.4;
            if burning {
                fx.flame(at + aside - Vec3::Y * 0.4, 1.3, colour, 0.4);
            } else {
                fx.leaves(at + aside, 1, colour);
            }
        }
        return;
    }
    fx.show(
        Mote::new(Shape::Glow, at, 0.85)
            .colour(colour * 1.6)
            .cover(0.35)
            .front(3.0),
    );
    fx.show(
        Mote::new(Shape::Star, at, 0.7)
            .turned(filled * 9.0)
            .colour(Vec3::ONE.lerp(colour, 0.4) * 2.0)
            .cover(0.8)
            .front(3.1),
    );
}

fn break_loose(fx: &mut Fx, danger: &BossTelegraph) {
    let index = usize::from(danger.index.min(4));
    let colour = COLOURS[index];
    let element = [
        DamageElement::Flame,
        DamageElement::Tide,
        DamageElement::Arcane,
        DamageElement::Pure,
        DamageElement::Physical,
    ][index];
    match danger.shape {
        BossDangerShape::Circle => {
            fx.blast(danger.target, danger.radius, element);
            fx.flare(
                danger.target + Vec3::Y,
                danger.radius * 2.0,
                colour * 1.6,
                0.4,
            );
        }
        BossDangerShape::Lane { half_width, length } => {
            let (from, to) = lane(danger, length);
            let steps = (length / (half_width * 1.5).max(1.2)).ceil() as usize;
            let along = (to - from).normalize_or(Vec3::NEG_X);
            for i in 0..steps {
                let at = from.lerp(to, (i as f32 + 0.6) / steps as f32);
                match index {
                    1 => fx.splash(at, half_width * 0.7, colour),
                    3 => fx.sparks(at + Vec3::Y * 0.3, Vec3::Y, colour, 4, 1.2),
                    _ => {
                        fx.flame(at, half_width * 1.2, colour, 0.7);
                        fx.rubble(at, Vec3::Y, 2, 0.3, Vec3::new(0.34, 0.27, 0.22));
                    }
                }
                if i % 2 == 0 {
                    fx.flare(at + Vec3::Y, half_width * 2.6, colour * 1.4, 0.35);
                }
            }
            if index == 3 {
                let high = Vec3::Y * 0.7;
                fx.ray(from + Vec3::Y * 3.2, to + high, half_width, colour, 0.45);
            } else {
                fx.ring_of_dust(from + along * length * 0.5, half_width * 1.6, colour);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn danger(shape: BossDangerShape) -> BossTelegraph {
        BossTelegraph {
            boss: Entity::PLACEHOLDER,
            index: 0,
            kind: 0,
            origin: Vec3::ZERO,
            target: Vec3::X * 10.0,
            remaining: 1.0,
            duration: 1.0,
            radius: 2.0,
            enraged: false,
            shape,
            active: false,
            damage: 100.0,
            breach: 100.0,
            active_secs: 0.1,
            tick_remaining: 0.0,
            shown: false,
        }
    }
    #[test]
    fn beam_warning_matches_true_forward_strip_and_can_be_dodged() {
        let beam = danger(BossDangerShape::Lane {
            half_width: 0.8,
            length: 20.0,
        });
        assert!(contains(&beam, Vec3::new(15.0, 0.0, 0.7)));
        assert!(!contains(&beam, Vec3::new(15.0, 0.0, 0.9)));
        assert!(!contains(&beam, Vec3::new(-1.0, 0.0, 0.0)));
        assert!(!contains(&beam, Vec3::new(21.0, 0.0, 0.0)));
    }
    #[test]
    fn locked_shadow_mark_does_not_follow_a_dodging_hero() {
        let mark = danger(BossDangerShape::Circle);
        assert!(contains(&mark, Vec3::X * 10.0));
        assert!(!contains(&mark, Vec3::new(10.0, 0.0, 2.1)));
    }
    fn app_with_danger() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<GameSession>()
            .init_resource::<HeroVitals>()
            .init_resource::<crate::game::skills::SkillRuntime>()
            .add_systems(Update, tick_dangers);
        let boss = app
            .world_mut()
            .spawn((
                BossEnemy { index: 0 },
                Enemy {
                    hp: 100.0,
                    max_hp: 100.0,
                    speed: 1.0,
                    damage: 20.0,
                    xp: 0,
                    wood: 0,
                    gold: 0,
                    kill_credit: 0,
                    elite: false,
                },
            ))
            .id();
        app.world_mut()
            .spawn((Hero, Transform::from_xyz(10.0, 0.0, 0.0)));
        let mut hazard = danger(BossDangerShape::Circle);
        hazard.boss = boss;
        let hazard = app.world_mut().spawn(hazard).id();
        (app, boss, hazard)
    }
    fn step(app: &mut App, seconds: f32) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(seconds));
        app.update();
    }
    #[test]
    fn frozen_owner_holds_warning_but_released_hazard_and_death_cleanup_continue() {
        let (mut app, boss, hazard) = app_with_danger();
        app.init_resource::<crate::game::skills::SkillRuntime>();
        app.world_mut()
            .resource_mut::<crate::game::skills::SkillRuntime>()
            .freeze_relic(boss, 1.0, false, false, 10.0);
        step(&mut app, 0.5);
        assert_eq!(
            app.world().get::<BossTelegraph>(hazard).unwrap().remaining,
            1.0
        );
        app.world_mut()
            .get_mut::<BossTelegraph>(hazard)
            .unwrap()
            .active = true;
        step(&mut app, 0.25);
        assert_eq!(
            app.world().get::<BossTelegraph>(hazard).unwrap().remaining,
            0.75
        );
        app.world_mut().get_mut::<Enemy>(boss).unwrap().hp = 0.0;
        step(&mut app, 0.0);
        assert!(app.world().get_entity(hazard).is_err());
    }

    #[test]
    fn warning_pause_resistance_dodge_and_boss_death_are_real_runtime_rules() {
        let (mut app, boss, hazard) = app_with_danger();
        app.world_mut()
            .get_mut::<BossTelegraph>(hazard)
            .unwrap()
            .index = 1;
        let hp = app.world().resource::<HeroVitals>().health;
        step(&mut app, 0.5);
        assert_eq!(app.world().resource::<HeroVitals>().health, hp);
        app.world_mut().resource_mut::<GameSession>().paused = true;
        step(&mut app, 10.0);
        assert_eq!(
            app.world().get::<BossTelegraph>(hazard).unwrap().remaining,
            0.5
        );
        app.world_mut().resource_mut::<GameSession>().paused = false;
        step(&mut app, 0.5);
        assert!((app.world().resource::<HeroVitals>().health - (hp - 90.0)).abs() < 0.01);
        app.world_mut().get_mut::<Enemy>(boss).unwrap().hp = 0.0;
        step(&mut app, 0.1);
        assert!(app.world().get_entity(hazard).is_err());

        let (mut app, _, _) = app_with_danger();
        let mut hero = app
            .world_mut()
            .query_filtered::<&mut Transform, With<Hero>>();
        hero.single_mut(app.world_mut()).unwrap().translation.z = 3.0;
        let hp = app.world().resource::<HeroVitals>().health;
        step(&mut app, 1.0);
        assert_eq!(app.world().resource::<HeroVitals>().health, hp);
    }
    #[test]
    fn a_ray_that_reaches_the_wall_hurts_it_and_nobody_beside_its_way() {
        let (mut app, _, hazard) = app_with_danger();
        app.world_mut()
            .spawn((Core, Transform::from_xyz(8.0, 0.0, 0.0)));
        let mut hero = app
            .world_mut()
            .query_filtered::<&mut Transform, With<Hero>>();
        hero.single_mut(app.world_mut()).unwrap().translation.z = 1.2;
        {
            let mut hazard = app.world_mut().get_mut::<BossTelegraph>(hazard).unwrap();
            hazard.origin = Vec3::X * 15.0;
            hazard.target = Vec3::ZERO;
            hazard.shape = BossDangerShape::Lane {
                half_width: 1.0,
                length: 20.0,
            };
        }
        let hp = app.world().resource::<HeroVitals>().health;
        let gate_hp = app.world().resource::<GameSession>().core_hp;
        step(&mut app, 1.0);
        assert_eq!(app.world().resource::<HeroVitals>().health, hp);
        assert_eq!(
            app.world().resource::<GameSession>().core_hp,
            gate_hp - 100.0
        );
    }
    #[test]
    fn invulnerable_hero_cannot_be_stunned_by_undertow() {
        let (mut app, _, hazard) = app_with_danger();
        app.world_mut()
            .get_mut::<BossTelegraph>(hazard)
            .unwrap()
            .index = 1;
        app.world_mut()
            .resource_mut::<HeroVitals>()
            .invulnerable_remaining = 2.0;
        let hp = app.world().resource::<HeroVitals>().health;
        step(&mut app, 1.0);
        let vitals = app.world().resource::<HeroVitals>();
        assert_eq!(vitals.health, hp);
        assert_eq!(vitals.stunned_remaining, 0.0);
    }

    #[test]
    fn run_reset_removes_dangers_even_when_boss_entity_is_reused() {
        let (mut app, boss, hazard) = app_with_danger();
        let child = app.world_mut().spawn(ChildOf(hazard)).id();
        super::super::reset_run(app.world_mut());
        assert!(app.world().get_entity(hazard).is_err());
        assert!(app.world().get_entity(child).is_err());
        assert!(app.world().get_entity(boss).is_ok());
        step(&mut app, 10.0);
        assert_eq!(app.world().resource::<HeroVitals>().stunned_remaining, 0.0);
        let mut query = app
            .world_mut()
            .query_filtered::<Entity, With<BossTelegraph>>();
        assert!(query.iter(app.world()).next().is_none());
    }
    #[test]
    fn charge_and_shadow_use_armor_while_elemental_hazards_use_magic_resistance() {
        let mut vitals = HeroVitals {
            armor: 20.0,
            magic_resistance: 0.25,
            ..default()
        };
        let mut hazard = danger(BossDangerShape::Circle);
        assert_eq!(apply_danger_damage(&hazard, &mut vitals), 50.0);
        hazard.kind = 1;
        assert_eq!(apply_danger_damage(&hazard, &mut vitals), 75.0);
        hazard.index = 2;
        assert_eq!(apply_danger_damage(&hazard, &mut vitals), 50.0);
        for index in [1, 3, 4] {
            hazard.index = index;
            assert_eq!(apply_danger_damage(&hazard, &mut vitals), 75.0);
        }
    }
    #[test]
    fn zero_target_ray_defaults_left_instead_of_hitting_the_entire_map() {
        let mut ray = danger(BossDangerShape::Lane {
            half_width: 0.8,
            length: 20.0,
        });
        ray.target = ray.origin;
        assert!(contains(&ray, Vec3::NEG_X * 10.0));
        assert!(!contains(&ray, Vec3::X * 10.0));
        assert!(!contains(&ray, Vec3::Z * 10.0));
    }
}
