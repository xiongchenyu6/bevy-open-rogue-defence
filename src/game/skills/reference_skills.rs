//! Three things that stay on the field for a while: a ray of fire that sweeps along with the hero,
//! mines, and the ice that falls when a glacier opens.
use super::super::fx::{Chip, Film, Mote, Painter, Shape, Show, Solid, colour_of};
use super::*;
use std::f32::consts::TAU;

const RAY: usize = 30;
const MINE: usize = 31;
const MAX_MINES: usize = 6;
/// Who comes this close to a mine sets it off.
const TREAD: f32 = 1.2;
/// Half a body: a ray burns whom it touches, not only whose middle it crosses.
const BODY: f32 = 0.35;

pub(super) fn install(app: &mut App) {
    app.add_systems(
        Update,
        (cast, tick, falling_ice).chain().after(cast_learned_skills),
    )
    .add_systems(PostUpdate, (show_rays, show_mines).in_set(Show));
}

#[derive(Component)]
struct Ray {
    /// Under the hero, wherever he goes.
    origin: Vec3,
    direction: Vec3,
    remaining: f32,
    pulse: f32,
    width: f32,
    reach: f32,
    damage: f32,
}

impl Ray {
    const LASTS: f32 = 2.0;

    /// Where it points while it sweeps from one side to the other.
    fn course(&self) -> Vec3 {
        let sweep = (Self::LASTS - self.remaining) * 0.32 - 0.32;
        Quat::from_rotation_y(sweep) * self.direction
    }
}
#[derive(Component)]
struct Mine {
    remaining: f32,
    armed: f32,
    radius: f32,
    damage: f32,
}
// BeamAbility's layered core/sheath, phase-separated coil and travelling rings.
// Only visual children contract on release; the authoritative ray is untouched.
fn show_rays(
    mut painter: Painter,
    rays: Query<&Ray>,
    heroes: Query<(&Transform, Option<&Figure>), With<Hero>>,
) {
    let colour = colour_of(DamageElement::Flame);
    let clock = painter.clock();
    for ray in &rays {
        let age = Ray::LASTS - ray.remaining;
        // it burns from its first moment, so it is seen from its first moment
        let strength = (0.4 + age * 6.0).min(ray.remaining / 0.2).clamp(0.0, 1.0);
        let course = ray.course();
        let hand = heroes
            .single()
            .map_or(ray.origin + Vec3::Y, |(at, figure)| {
                muzzle(figure, at.translation, course)
            });
        let end = ray.origin + course * ray.reach + Vec3::Y * 0.5;
        painter.lamp(hand + course * 1.5, 5.0, colour * 1.4 * strength);
        painter.lamp(end - course, 4.5, colour * 1.4 * strength);
        painter.fx.sound(Cue::RayLoop, hand.midpoint(end));
        for (wide, tone, front) in [
            (2.0, colour * 0.8, 0.8),
            (1.0, Vec3::new(1.0, 0.62, 0.16) * 1.4, 0.9),
            (0.4, Vec3::new(1.0, 0.93, 0.75) * 1.8, 1.0),
        ] {
            let wide = (ray.width + BODY * 0.5) * wide * strength;
            painter.fx.show(
                Mote::band(Shape::Beam, hand, end, wide)
                    .colour(tone)
                    .cover(0.4)
                    .how([ray.reach, 9.0, clock * 0.7 + wide, 0.0])
                    .front(front),
            );
        }
        if painter.now_and_then(26.0) {
            let along = painter.fx.unit();
            let side = course.cross(Vec3::Y) * painter.fx.between(-0.4, 0.4);
            let at = hand.lerp(end, along).with_y(0.05) + side;
            painter.fx.flame(at, 0.9, colour, 0.4);
        }
        if painter.now_and_then(18.0) {
            painter.fx.add(
                Mote::film(Film::Fire, end.with_y(0.0), 1.3, 0.4)
                    .colour(colour)
                    .cover(0.4),
            );
        }
    }
}

fn show_mines(mut painter: Painter, mines: Query<(&Mine, &Transform)>) {
    let clock = painter.clock();
    for (mine, at) in &mines {
        let at = at.translation.with_y(0.0);
        let armed = mine.armed <= 0.0;
        let blink = (clock * if armed { 9.0 } else { 3.0 }).sin() * 0.5 + 0.5;
        let light = Vec3::new(1.0, 0.45, 0.08) * (0.3 + 0.7 * blink);
        painter.lamp(at + Vec3::Y * 0.5, 1.8, light);
        let fx = &mut painter.fx;
        for (size, high, colour) in [
            (0.95, 0.10, Vec3::new(0.16, 0.13, 0.12)),
            (0.60, 0.20, Vec3::new(0.42, 0.24, 0.10)),
        ] {
            let mut plate = Chip::new(Solid::Coin, at + Vec3::Y * high, size);
            plate.size.y *= 1.6;
            plate.colour = colour;
            fx.show_chip(plate);
        }
        for i in 0..6 {
            let turn = i as f32 / 6.0 * TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            let mut tooth = Chip::new(Solid::Shard, at + out * 0.50 + Vec3::Y * 0.14, 1.0)
                .flying(out + Vec3::Y * 0.5);
            tooth.size = Vec3::new(0.12, 0.12, 0.34);
            tooth.colour = Vec3::new(0.36, 0.30, 0.27);
            fx.show_chip(tooth);
        }
        let glow = Mote::new(Shape::Glow, at + Vec3::Y * 0.34, 0.28 + 0.12 * blink);
        fx.show(glow.colour(light * 2.0));
        if armed {
            fx.show(
                Mote::flat(Shape::Ring, at, TREAD)
                    .colour(Vec3::new(1.0, 0.62, 0.14))
                    .cover(0.3)
                    .alpha(0.45)
                    .how([0.90, 0.0, 0.0, 1.0]),
            );
        }
    }
}

fn in_beam(point: Vec3, origin: Vec3, direction: Vec3, length: f32, width: f32) -> bool {
    let offset = (point - origin).with_y(0.0);
    let along = offset.dot(direction);
    along >= 0.0
        && along <= length
        && (offset - direction * along).length_squared() <= width * width
}

#[allow(clippy::too_many_arguments)]
fn cast(
    mut commands: Commands,
    session: Res<GameSession>,
    build: Res<PlayerBuild>,
    vitals: Res<HeroVitals>,
    hero: Query<&Transform, With<Hero>>,
    enemies: Query<(Entity, &Transform, &Enemy), Without<Hero>>,
    mines: Query<(), With<Mine>>,
    rays: Query<(), With<Ray>>,
    mut runtime: ResMut<SkillRuntime>,
    mut field: Field,
) {
    if session.paused || session.finished || !vitals.can_act() {
        return;
    }
    let Ok(hero) = hero.single() else { return };
    let origin = hero.translation.with_y(0.0);
    let Some((target, transform, _)) = enemies
        .iter()
        .filter(|(_, t, e)| {
            e.hp > 0.0
                && t.translation.x <= ENTRANCE
                && t.translation.distance_squared(origin) < 144.0
        })
        .min_by(|a, b| {
            a.1.translation
                .distance_squared(origin)
                .total_cmp(&b.1.translation.distance_squared(origin))
                .then_with(|| a.0.to_bits().cmp(&b.0.to_bits()))
        })
    else {
        return;
    };
    let direction = (transform.translation - origin)
        .with_y(0.0)
        .try_normalize()
        .unwrap_or(Vec3::X);
    for index in [RAY, MINE] {
        let rank = build.skills[index];
        if rank == 0
            || !runtime.cast_ready(index)
            || (index == MINE && mines.iter().count() >= MAX_MINES)
            || (index == RAY && !rays.is_empty())
        {
            continue;
        }
        runtime.begin_cast(index);
        let damage = scaled_skill_damage(index, rank, &build, &vitals, &runtime);
        if index == RAY {
            commands.spawn(Ray {
                origin,
                direction,
                remaining: Ray::LASTS,
                pulse: 0.0,
                width: 0.24 + rank as f32 * 0.06,
                reach: 12.0 * rank_size(rank),
                damage,
            });
        } else {
            // Place in the approach lane; enemies must actually enter the trigger radius.
            let distance = origin.distance(transform.translation).min(4.0);
            let position = origin + direction * distance;
            commands.spawn((
                Mine {
                    remaining: 15.0,
                    armed: 0.6,
                    radius: skill_effect_radius(MINE, rank).unwrap(),
                    damage,
                },
                Transform::from_translation(position),
            ));
            field.fx.dust(position, 0.8, 3);
        }
        record_spell_and_echo(
            &mut commands,
            &mut field,
            &mut runtime,
            &build,
            SpellRecord {
                skill_index: index,
                target,
                center: transform.translation,
                damage,
            },
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn tick(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    vitals: Res<HeroVitals>,
    build: Res<PlayerBuild>,
    heroes: Query<&Transform, With<Hero>>,
    enemies: Query<(Entity, &Transform, &Enemy)>,
    mut rays: Query<(Entity, &mut Ray)>,
    mut mines: Query<(Entity, &mut Mine, &Transform)>,
) {
    if session.finished {
        for (e, _) in &rays {
            commands.entity(e).despawn();
        }
        for (e, _, _) in &mines {
            commands.entity(e).despawn();
        }
        return;
    }
    if session.paused {
        return;
    }
    let dt = time.delta_secs();
    for (entity, mut ray) in &mut rays {
        if !vitals.can_act() || build.skills[RAY] == 0 {
            commands.entity(entity).despawn();
            continue;
        }
        let active = dt.min(ray.remaining);
        ray.remaining -= active;
        ray.pulse -= active;
        if let Ok(hero) = heroes.single() {
            ray.origin = hero.translation.with_y(0.0);
        }
        let direction = ray.course();
        while ray.pulse <= 0.0 {
            ray.pulse += 0.25;
            let mut targets: Vec<_> = enemies
                .iter()
                .filter(|(_, t, enemy)| {
                    enemy.hp > 0.0
                        && in_beam(
                            t.translation,
                            ray.origin,
                            direction,
                            ray.reach,
                            ray.width + BODY,
                        )
                })
                .map(|(target, t, _)| (target, t.translation))
                .collect();
            targets.sort_by(|a, b| {
                a.1.distance_squared(ray.origin)
                    .total_cmp(&b.1.distance_squared(ray.origin))
                    .then_with(|| a.1.z.total_cmp(&b.1.z))
                    .then_with(|| a.1.x.total_cmp(&b.1.x))
                    .then_with(|| a.1.y.total_cmp(&b.1.y))
                    .then_with(|| a.0.to_bits().cmp(&b.0.to_bits()))
            });
            for (target, _) in targets {
                commands.spawn(SkillStrike::on(
                    target,
                    ray.damage,
                    DamageProfile::for_skill(RAY).with_burn(),
                ));
            }
        }
        if ray.remaining <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut mine, transform) in &mut mines {
        if build.skills[MINE] == 0 {
            commands.entity(entity).despawn();
            continue;
        }
        mine.remaining -= dt;
        mine.armed -= dt;
        if mine.remaining <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let origin = transform.translation;
        if mine.armed <= 0.0
            && enemies.iter().any(|(_, t, e)| {
                e.hp > 0.0 && (t.translation - origin).with_y(0.0).length_squared() <= TREAD.powi(2)
            })
        {
            commands.spawn(SkillStrike::at(
                origin,
                mine.radius,
                mine.damage,
                DamageProfile::for_skill(MINE).with_burn(),
            ));
            commands.entity(entity).despawn();
        }
    }
}

fn falling_ice(
    mut commands: Commands,
    session: Res<GameSession>,
    build: Res<PlayerBuild>,
    zones: Query<(&SkillZone, &Transform), Added<SkillZone>>,
) {
    if session.paused || session.finished {
        return;
    }
    for (zone, transform) in &zones {
        if zone.kind != ZoneKind::GlacierCore {
            continue;
        }
        for i in 0..5 {
            let angle = i as f32 * TAU / 5.0;
            let place = transform.translation.with_y(0.0)
                + Vec3::new(angle.cos(), 0.0, angle.sin()) * (zone.radius * 0.46);
            commands.spawn(
                SkillStrike::at(
                    place,
                    1.3 * rank_size(build.skills[14]),
                    zone.damage_per_pulse * 0.2,
                    DamageProfile::for_skill(14),
                )
                .after(0.45 + i as f32 * 0.10)
                .seen(Seen::Ice),
            );
        }
    }
}

#[cfg(test)]
pub(crate) fn test_ray_order_pulse(world: &mut World) -> (usize, f32, f32) {
    use bevy::ecs::system::RunSystemOnce;
    let ray = world
        .spawn(Ray {
            origin: Vec3::ZERO,
            direction: Vec3::X,
            remaining: 2.0,
            pulse: 0.0,
            width: 1.0,
            reach: 12.0,
            damage: 100.0,
        })
        .id();
    world.run_system_once(tick).unwrap();
    let count = world.query::<&SkillStrike>().iter(world).count();
    let ray = world.get::<Ray>(ray).unwrap();
    (count, ray.remaining, ray.pulse)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ray_hits_only_the_actual_segment_and_width() {
        assert!(in_beam(
            Vec3::new(5.0, 0.0, 0.2),
            Vec3::ZERO,
            Vec3::X,
            12.0,
            0.4
        ));
        assert!(!in_beam(
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::ZERO,
            Vec3::X,
            12.0,
            0.4
        ));
        assert!(!in_beam(
            Vec3::new(13.0, 0.0, 0.0),
            Vec3::ZERO,
            Vec3::X,
            12.0,
            0.4
        ));
        assert!(!in_beam(
            Vec3::new(5.0, 0.0, 1.0),
            Vec3::ZERO,
            Vec3::X,
            12.0,
            0.4
        ));
    }
    #[test]
    fn the_ray_goes_with_the_hero_and_sweeps_across_the_target() {
        let mut app = test_app();
        app.add_systems(PostUpdate, |rays: Query<&Ray>| {
            for ray in &rays {
                assert!((ray.course().length() - 1.0).abs() < 1e-4);
            }
        });
        let at = |x: f32| Transform::from_xyz(x, 0.0, 0.0);
        let hero = app.world_mut().spawn((Hero, at(0.0))).id();
        let ray = Ray {
            origin: Vec3::ZERO,
            direction: Vec3::X,
            remaining: 2.0,
            pulse: 0.0,
            width: 0.3,
            reach: 12.0,
            damage: 1.0,
        };
        assert!(ray.course().z > 0.0, "it starts on one side");
        assert!(
            Ray {
                remaining: 0.0,
                ..ray
            }
            .course()
            .z < 0.0,
            "and ends on the other"
        );
        let ray = app.world_mut().spawn(ray).id();
        app.update();
        app.world_mut().entity_mut(hero).insert(at(3.0));
        app.update();
        assert_eq!(app.world().get::<Ray>(ray).unwrap().origin, Vec3::X * 3.0);
    }
    fn test_app() -> App {
        let mut app = App::new();
        let mut build = PlayerBuild::default();
        build.skills[RAY] = 1;
        build.skills[MINE] = 1;
        app.add_plugins(MinimalPlugins)
            .insert_resource(build)
            .insert_resource(GameSession::default())
            .insert_resource(HeroVitals::default())
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(0.25),
            ))
            .add_systems(Update, tick);
        app
    }
    fn enemy(app: &mut App, x: f32, hp: f32) -> Entity {
        app.world_mut()
            .spawn((
                Enemy {
                    hp,
                    max_hp: 1000.0,
                    speed: 0.0,
                    damage: 0.0,
                    xp: 0,
                    wood: 0,
                    gold: 0,
                    kill_credit: 1,
                    elite: false,
                },
                Transform::from_xyz(x, 0.0, 0.0),
            ))
            .id()
    }
    #[test]
    fn mine_waits_for_arming_and_a_living_nearby_target_then_explodes_once() {
        let mut app = test_app();
        let target = enemy(&mut app, 4.0, 100.0);
        let mine = app
            .world_mut()
            .spawn((
                Mine {
                    remaining: 15.0,
                    armed: 0.6,
                    radius: 3.0,
                    damage: 99.0,
                },
                Transform::default(),
            ))
            .id();
        for _ in 0..5 {
            app.update();
        }
        assert!(app.world().get::<Mine>(mine).is_some());
        app.world_mut()
            .get_mut::<Transform>(target)
            .unwrap()
            .translation
            .x = 0.5;
        app.world_mut().get_mut::<Enemy>(target).unwrap().hp = 0.0;
        app.update();
        assert!(app.world().get::<Mine>(mine).is_some());
        app.world_mut().get_mut::<Enemy>(target).unwrap().hp = 100.0;
        app.update();
        app.update();
        assert!(app.world().get::<Mine>(mine).is_none());
        let strikes: Vec<_> = app
            .world_mut()
            .query::<&SkillStrike>()
            .iter(app.world())
            .collect();
        assert_eq!(strikes.len(), 1);
        assert_eq!(strikes[0].profile.skill_index, Some(31));
        assert!(strikes[0].area);
        assert_eq!(strikes[0].damage, 99.0);
    }
    #[test]
    fn reference_effects_freeze_when_paused_and_finish_cleans_traps() {
        let mut app = test_app();
        let mine = app
            .world_mut()
            .spawn((
                Mine {
                    remaining: 15.0,
                    armed: 0.6,
                    radius: 3.0,
                    damage: 99.0,
                },
                Transform::default(),
            ))
            .id();
        app.update();
        let remaining = app.world().get::<Mine>(mine).unwrap().remaining;
        app.world_mut().resource_mut::<GameSession>().paused = true;
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(app.world().get::<Mine>(mine).unwrap().remaining, remaining);
        app.world_mut().resource_mut::<GameSession>().finished = true;
        app.update();
        assert!(app.world().get::<Mine>(mine).is_none());
    }
    #[test]
    fn replacing_ray_and_mine_retires_old_damage_sources() {
        let mut app = test_app();
        enemy(&mut app, 0.5, 100.0);
        let ray = app
            .world_mut()
            .spawn(Ray {
                origin: Vec3::ZERO,
                direction: Vec3::X,
                remaining: 2.0,
                pulse: 0.0,
                width: 3.0,
                reach: 12.0,
                damage: 17.0,
            })
            .id();
        let mine = app
            .world_mut()
            .spawn((
                Mine {
                    remaining: 15.0,
                    armed: 0.0,
                    radius: 3.0,
                    damage: 99.0,
                },
                Transform::default(),
            ))
            .id();
        app.world_mut().resource_mut::<PlayerBuild>().skills.fill(0);
        app.update();
        assert!(app.world().get_entity(ray).is_err());
        assert!(app.world().get_entity(mine).is_err());
        assert_eq!(
            app.world_mut()
                .query::<&SkillStrike>()
                .iter(app.world())
                .count(),
            0
        );
    }
    #[test]
    fn ray_damage_uses_real_targets_and_skill_profile() {
        let mut app = test_app();
        let hit = enemy(&mut app, 5.0, 100.0);
        let miss = enemy(&mut app, -5.0, 100.0);
        app.world_mut().spawn(Ray {
            origin: Vec3::ZERO,
            direction: Vec3::X,
            remaining: 2.0,
            pulse: 0.0,
            width: 3.0,
            reach: 12.0,
            damage: 17.0,
        });
        app.update();
        let strikes: Vec<_> = app
            .world_mut()
            .query::<&SkillStrike>()
            .iter(app.world())
            .collect();
        assert!(!strikes.is_empty());
        assert!(strikes.iter().all(|s| s.target == hit
            && s.target != miss
            && s.profile.skill_index == Some(30)
            && s.damage == 17.0));
    }
}
