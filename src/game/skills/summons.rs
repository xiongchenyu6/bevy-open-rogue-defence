use super::*;
use crate::game::{
    road_collision::HALF_WIDTH,
    summon_movement::{FormationSlot, advance, follow},
};

/// How long before its blow lands an arm goes up.
const RAISES: f32 = 0.42;

// Count due contacts only after reaching the target; idle/travel cannot bank hits.
fn due_contacts(
    timer: &mut f32,
    delta: f32,
    travel_seconds: f32,
    multiplier: f32,
    interval: f32,
) -> usize {
    if travel_seconds > 0.0 {
        let travel = travel_seconds.min(delta);
        *timer = (*timer - summon_attack_delta(travel, multiplier)).max(0.0)
            - summon_attack_delta(delta - travel, multiplier);
    } else {
        *timer -= summon_attack_delta(delta, multiplier);
    }
    let mut count = 0;
    while *timer <= 0.0 {
        *timer += interval;
        count += 1;
    }
    count
}

/// Lifts the arm in time, so that the blow is seen to land when it counts.
fn raise(figure: Option<&mut Figure>, until: f32, way: Vec3, which: usize) {
    if let Some(figure) = figure
        && until <= RAISES
        && !figure.striking()
    {
        figure.strike(which, until.max(0.0), way.xz());
    }
}

/// How somebody who was called goes after the enemy.
struct Hunter {
    speed: f32,
    reach: f32,
    /// Seconds between two blows.
    interval: f32,
}

/// One frame of whoever hunts.
struct Hunt<'a> {
    at: &'a mut Transform,
    slot: u64,
    timer: &'a mut f32,
    figure: Option<&'a mut Figure>,
    target: Option<Vec3>,
    delta: f32,
    multiplier: f32,
}

impl Hunter {
    /// Goes on and returns how many blows land on the way.
    fn step(&self, hunt: Hunt) -> usize {
        let ready = |timer: f32| {
            // Idle time makes the weapon ready, but cannot bank attacks.
            (timer - summon_attack_delta(hunt.delta, hunt.multiplier)).max(0.0)
        };
        let Some(target) = hunt.target else {
            *hunt.timer = ready(*hunt.timer);
            follow(hunt.at, hunt.slot, self.speed, hunt.delta);
            return 0;
        };
        let way = (target - hunt.at.translation).with_y(0.0);
        let travel = (way.length() - self.reach).max(0.0) / self.speed;
        let blows = if advance(hunt.at, target, self.speed, self.reach, hunt.delta) {
            due_contacts(
                hunt.timer,
                hunt.delta,
                travel,
                hunt.multiplier,
                self.interval,
            )
        } else {
            *hunt.timer = ready(*hunt.timer);
            0
        };
        let until = (travel - hunt.delta).max(*hunt.timer / hunt.multiplier);
        let which = (hunt.at.translation.x.abs() * 7.0) as usize + hunt.slot as usize;
        raise(hunt.figure, until, way, which);
        blows
    }
}

/// Enemies who have come far enough to be fought.
fn in_the_field<'a>(
    enemies: impl Iterator<Item = (Entity, &'a Transform, &'a Enemy)>,
) -> Vec<(Entity, Vec3)> {
    enemies
        .filter(|(_, at, enemy)| enemy.hp > 0.0 && at.translation.x <= ENTRANCE)
        .map(|(entity, at, _)| (entity, at.translation))
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update_skill_summons(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    build: Res<PlayerBuild>,
    mut sentries: Query<
        (
            &FormationSlot,
            &mut Transform,
            &mut BoneSentry,
            Option<&mut Figure>,
        ),
        (With<SkillSummon>, Without<SpiritHound>, Without<Enemy>),
    >,
    mut hounds: Query<
        (
            Entity,
            &FormationSlot,
            &mut Transform,
            &mut SpiritHound,
            Option<&mut Figure>,
        ),
        (With<SkillSummon>, Without<BoneSentry>, Without<Enemy>),
    >,
    enemies: Query<(Entity, &Transform, &Enemy), (Without<SkillSummon>, Without<OrbitBlade>)>,
    mut field: Field,
    market_effects: Res<MarketEffects>,
) {
    if session.paused || session.finished {
        return;
    }
    let delta = time.delta_secs();
    let multiplier = market_effects.summon_attack_speed_multiplier();
    let targets = in_the_field(enemies.iter());
    let sentry_hunter = Hunter {
        speed: 3.8,
        reach: 1.1 * rank_size(build.skills[4]),
        interval: 0.9,
    };
    for (slot, mut transform, mut sentry, mut figure) in &mut sentries {
        let target = nearest_position(transform.translation, &targets);
        let blows = sentry_hunter.step(Hunt {
            at: &mut transform,
            slot: slot.0,
            timer: &mut sentry.attack_remaining,
            figure: figure.as_deref_mut(),
            target: target.map(|(_, at)| at),
            delta,
            multiplier,
        });
        if let Some((target, _)) = target {
            for _ in 0..blows {
                field.fx.sound(Cue::BoneShot, transform.translation);
                commands.spawn(SkillStrike::on(
                    target,
                    sentry.damage,
                    DamageProfile::for_skill(4),
                ));
            }
        }
    }

    let hound_hunter = Hunter {
        speed: 5.2,
        reach: 1.1 * rank_size(build.skills[5]),
        interval: 0.7,
    };
    for (entity, slot, mut transform, mut hound, mut figure) in &mut hounds {
        let active_delta = delta.min(hound.remaining.max(0.0));
        hound.remaining -= delta;
        if active_delta > 0.0 {
            let target = nearest_position(transform.translation, &targets);
            let blows = hound_hunter.step(Hunt {
                at: &mut transform,
                slot: slot.0,
                timer: &mut hound.attack_remaining,
                figure: figure.as_deref_mut(),
                target: target.map(|(_, at)| at),
                delta: active_delta,
                multiplier,
            });
            if let Some((target, _)) = target {
                for _ in 0..blows {
                    field.fx.sound(Cue::Bite, transform.translation);
                    commands.spawn(SkillStrike::on(
                        target,
                        hound.damage,
                        DamageProfile::for_skill(5),
                    ));
                }
            }
        }
        if hound.remaining <= 0.0 {
            let at = transform.translation;
            leave(&mut commands, &mut field, entity, at, figure.as_deref());
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update_rare_summons(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    build: Res<PlayerBuild>,
    mut runtime: ResMut<SkillRuntime>,
    mut tide_elementals: Query<
        (
            Entity,
            &FormationSlot,
            &mut Transform,
            &mut TideElemental,
            Option<&mut Figure>,
        ),
        (With<SkillSummon>, Without<BoltTurret>, Without<Enemy>),
    >,
    mut bolt_turrets: Query<
        (
            Entity,
            &Transform,
            &mut BoltTurret,
            Option<&mut Figure>,
            Option<&mut Visibility>,
        ),
        (With<SkillSummon>, Without<TideElemental>, Without<Enemy>),
    >,
    enemies: Query<(Entity, &Transform, &Enemy), (Without<SkillSummon>, Without<Hero>)>,
    mut field: Field,
    market_effects: Res<MarketEffects>,
) {
    if session.paused || session.finished {
        return;
    }
    let delta = time.delta_secs();
    let multiplier = market_effects.summon_attack_speed_multiplier();
    let targets = in_the_field(enemies.iter());
    let elemental_hunter = Hunter {
        speed: 3.5,
        reach: 6.0 * rank_size(build.skills[16]),
        interval: 1.0,
    };
    for (entity, slot, mut transform, mut elemental, mut figure) in &mut tide_elementals {
        let active_delta = delta.min(elemental.remaining.max(0.0));
        elemental.remaining -= delta;
        if active_delta > 0.0 {
            let target = nearest_position(transform.translation, &targets);
            let shots = elemental_hunter.step(Hunt {
                at: &mut transform,
                slot: slot.0,
                timer: &mut elemental.attack_remaining,
                figure: figure.as_deref_mut(),
                target: target.map(|(_, at)| at),
                delta: active_delta,
                multiplier,
            });
            if let Some((target, there)) = target {
                let from = transform.translation;
                let way = (there - from).with_y(0.0).normalize_or(Vec3::X);
                for _ in 0..shots {
                    field.fx.sound(Cue::Wave, from);
                    shoot(
                        &mut commands,
                        from,
                        muzzle(figure.as_deref(), from, way),
                        Projectile {
                            velocity: way * 15.0,
                            damage: elemental.damage,
                            radius: 0.46,
                            remaining_hits: 0,
                            lifetime: 1.8,
                        },
                        DamageProfile::for_skill(16),
                        Missile::new(Kind::Orb, DamageElement::Tide, 1.0),
                    );
                    runtime.wet.insert(target, 3.0);
                }
            }
        }
        if elemental.remaining <= 0.0 {
            let at = transform.translation;
            leave(&mut commands, &mut field, entity, at, figure.as_deref());
        }
    }

    let gate_down = session.core_hp <= 0.0 || session.gate_revive_remaining > 0.0;
    let reach = turret_reach(build.skills[17]);
    for (entity, transform, mut turret, mut figure, visibility) in &mut bolt_turrets {
        let at = transform.translation;
        if let Some(mut visibility) = visibility {
            visibility.set_if_neq(if gate_down {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            });
        }
        let active_delta = delta.min(turret.remaining.max(0.0));
        turret.remaining -= delta;
        // Gate downtime consumes lifetime but freezes the weapon cooldown.
        if active_delta > 0.0 && !gate_down {
            let target = targets
                .iter()
                .filter(|(_, there)| (*there - at).with_y(0.0).length() <= reach)
                .min_by(|left, right| left.1.x.total_cmp(&right.1.x));
            if let Some((_, there)) = target {
                let shots = due_contacts(
                    &mut turret.attack_remaining,
                    active_delta,
                    0.0,
                    multiplier,
                    0.72,
                );
                // from the tower down to the road
                let from = at + Vec3::Y * 0.9;
                let way = *there + Vec3::Y * LANE_HEIGHT - from;
                raise(
                    figure.as_deref_mut(),
                    turret.attack_remaining / multiplier,
                    way,
                    0,
                );
                for _ in 0..shots {
                    field.fx.sound(Cue::Bolt, from);
                    commands.spawn((
                        Transform::from_translation(from).looking_to(way, Vec3::Y),
                        Projectile {
                            velocity: way.normalize_or(Vec3::X) * 21.0,
                            damage: turret.damage.max(1.0),
                            radius: 0.43,
                            remaining_hits: 1,
                            lifetime: way.length() / 21.0 + 0.05,
                        },
                        DamageProfile::for_skill(17),
                        Missile::new(Kind::Arrow, DamageElement::Storm, 1.4)
                            .leaving(muzzle(figure.as_deref(), at, way), from),
                    ));
                }
            } else {
                turret.attack_remaining = (turret.attack_remaining
                    - summon_attack_delta(active_delta, multiplier))
                .max(0.0);
            }
        }
        if turret.remaining <= 0.0 {
            leave(&mut commands, &mut field, entity, at, figure.as_deref());
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update_epic_summons(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    build: Res<PlayerBuild>,
    mut runtime: ResMut<SkillRuntime>,
    mut wyrms: Query<
        (
            Entity,
            &FormationSlot,
            &mut Transform,
            &mut FrostWyrm,
            Option<&mut Figure>,
        ),
        (With<SkillSummon>, Without<AncestorColossus>, Without<Enemy>),
    >,
    mut colossi: Query<
        (
            Entity,
            &FormationSlot,
            &mut Transform,
            &mut AncestorColossus,
            Option<&mut Figure>,
        ),
        (With<SkillSummon>, Without<FrostWyrm>, Without<Enemy>),
    >,
    mut enemies: Query<
        (
            Entity,
            &mut Transform,
            &Enemy,
            Option<&BossEnemy>,
            Option<&TrialEnemy>,
            Option<&ArchiveEcho>,
        ),
        (Without<SkillSummon>, Without<Hero>),
    >,
    mut field: Field,
    market_effects: Res<MarketEffects>,
) {
    if session.paused || session.finished {
        return;
    }
    let delta = time.delta_secs();
    let multiplier = market_effects.summon_attack_speed_multiplier();
    let snapshots: Vec<TargetInfo> = enemies
        .iter()
        .filter(|(_, at, enemy, _, _, _)| enemy.hp > 0.0 && at.translation.x <= ENTRANCE)
        .map(|(entity, transform, enemy, boss, trial, archive)| {
            target_info(entity, transform, enemy, boss, trial, archive)
        })
        .collect();
    let targets: Vec<_> = snapshots
        .iter()
        .map(|target| (target.entity, target.position))
        .collect();

    let wyrm_size = rank_size(build.skills[26]);
    let wyrm_hunter = Hunter {
        speed: 4.2,
        reach: 7.0 * wyrm_size,
        interval: 1.15,
    };
    for (entity, slot, mut transform, mut wyrm, mut figure) in &mut wyrms {
        let active_delta = delta.min(wyrm.remaining.max(0.0));
        wyrm.remaining -= delta;
        if active_delta > 0.0 {
            let target = nearest_position(transform.translation, &targets);
            let shots = wyrm_hunter.step(Hunt {
                at: &mut transform,
                slot: slot.0,
                timer: &mut wyrm.attack_remaining,
                figure: figure.as_deref_mut(),
                target: target.map(|(_, at)| at),
                delta: active_delta,
                multiplier,
            });
            if let Some((_, there)) = target {
                let from = transform.translation;
                let way = (there - from).with_y(0.0).normalize_or(Vec3::X);
                for _ in 0..shots {
                    field.fx.sound(Cue::WyrmBreath, from);
                    shoot(
                        &mut commands,
                        from,
                        muzzle(figure.as_deref(), from, way),
                        Projectile {
                            velocity: way * 17.0,
                            damage: wyrm.damage,
                            radius: 0.62,
                            remaining_hits: 3,
                            lifetime: 2.0,
                        },
                        DamageProfile::for_skill(26),
                        Missile::new(Kind::Shard, DamageElement::Frost, 1.9),
                    );
                    for hit in
                        line_targets(from, way, &snapshots, 14.0 * wyrm_size, 0.9 * wyrm_size, 4)
                    {
                        let count = wyrm.frost_hits.entry(hit.entity).or_default();
                        *count += 1;
                        if *count >= 3 {
                            *count = 0;
                            apply_control(&mut runtime, hit, 1.8, 1.2, 0.0);
                        }
                    }
                }
            }
            wyrm.frost_hits
                .retain(|target, _| enemies.contains(*target));
        }
        if wyrm.remaining <= 0.0 {
            let at = transform.translation;
            leave(&mut commands, &mut field, entity, at, figure.as_deref());
        }
    }

    let colossus_hunter = Hunter {
        speed: 3.0,
        reach: 2.6 * rank_size(build.skills[27]),
        interval: 3.0,
    };
    for (entity, slot, mut transform, mut colossus, mut figure) in &mut colossi {
        let active_delta = delta.min(colossus.remaining.max(0.0));
        colossus.remaining -= delta;
        if active_delta > 0.0 {
            let target = nearest_position(transform.translation, &targets);
            let slams = colossus_hunter.step(Hunt {
                at: &mut transform,
                slot: slot.0,
                timer: &mut colossus.slam_remaining,
                figure: figure.as_deref_mut(),
                target: target.map(|(_, at)| at),
                delta: active_delta,
                multiplier,
            });
            let center = transform.translation;
            for (enemy_entity, mut enemy_transform, enemy, boss, trial, archive) in &mut enemies {
                let distance = center.distance(enemy_transform.translation);
                if enemy.hp <= 0.0 || distance > skill_effect_radius(27, build.skills[27]).unwrap()
                {
                    continue;
                }
                if distance > 1.55 {
                    let pull_scale = forced_movement_scale(enemy.elite, boss.is_some());
                    let to_center = center - enemy_transform.translation;
                    enemy_transform.translation += to_center.normalize_or_zero()
                        * (2.4 * pull_scale * active_delta).min(distance - 1.55);
                } else {
                    let target =
                        target_info(enemy_entity, &enemy_transform, enemy, boss, trial, archive);
                    apply_control(&mut runtime, target, 0.0, 0.0, 0.16);
                }
            }
            for _ in 0..slams {
                field.fx.sound(Cue::Slam, center);
                commands.spawn(SkillStrike::at(
                    center,
                    COLOSSUS_SLAM,
                    colossus.damage,
                    DamageProfile::for_skill(27),
                ));
            }
        }
        if colossus.remaining <= 0.0 {
            let at = transform.translation;
            leave(&mut commands, &mut field, entity, at, figure.as_deref());
        }
    }
}

/// Everybody this close to the colossus feels its fists.
const COLOSSUS_SLAM: f32 = 3.1;

type Walks = Or<(
    With<SpiritHound>,
    With<TideElemental>,
    With<AncestorColossus>,
)>;

/// Two of them never stand in each other.
pub(crate) fn keep_apart(
    time: Res<Time>,
    session: Res<GameSession>,
    mut pack: Query<(&mut Transform, &Figure), Walks>,
) {
    if session.still() || time.delta_secs() <= 0.0 {
        return;
    }
    let mut pairs = pack.iter_combinations_mut();
    while let Some([(mut a, one), (mut b, other)]) = pairs.fetch_next() {
        let room = one.tall * one.look.broad + other.tall * other.look.broad;
        let apart = (a.translation - b.translation).with_y(0.0);
        let distance = apart.length();
        if distance >= room {
            continue;
        }
        let way = if distance > 1e-3 {
            apart / distance
        } else {
            Vec3::Z
        };
        let step = way * (room - distance) * 0.5 * (1.0 - (-10.0 * time.delta_secs()).exp());
        a.translation += step;
        b.translation -= step;
        for at in [&mut a.translation, &mut b.translation] {
            at.z = at.z.clamp(-HALF_WIDTH + 0.4, HALF_WIDTH - 0.4);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{fx::Fx, roster::Roster};
    use bevy::ecs::system::RunSystemOnce;
    pub(super) fn app() -> App {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<GameSession>()
            .init_resource::<Roster>()
            .init_resource::<Fx>()
            .init_resource::<MarketEffects>()
            .init_resource::<SkillRuntime>()
            .init_resource::<PlayerBuild>();
        app.world_mut().spawn((Hero, Transform::default()));
        app
    }
    pub(super) fn enemy(app: &mut App, x: f32) -> Entity {
        app.world_mut()
            .spawn((
                Enemy {
                    hp: 1000.0,
                    max_hp: 1000.0,
                    speed: 0.0,
                    damage: 0.0,
                    xp: 0,
                    wood: 0,
                    gold: 0,
                    kill_credit: 0,
                    elite: false,
                },
                Transform::from_xyz(x, 0.0, 0.0),
            ))
            .id()
    }
    fn tick(app: &mut App, delta: f32) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(delta));
    }
    #[test]
    fn two_who_stand_in_the_same_place_step_apart_and_stay_on_the_road() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<GameSession>()
            .add_systems(Update, keep_apart);
        let at = Vec3::new(3.0, 0.0, HALF_WIDTH - 0.5);
        let two = [0, 1].map(|_| {
            let hound = SpiritHound {
                source_skill: 5,
                remaining: 9.0,
                attack_remaining: 0.0,
                damage: 1.0,
            };
            let body = Figure::new(cast::look("spirit_hound"));
            app.world_mut()
                .spawn((Transform::from_translation(at), body, hound))
                .id()
        });
        for _ in 0..60 {
            let mut time = app.world_mut().resource_mut::<Time>();
            time.advance_by(std::time::Duration::from_millis(33));
            app.update();
        }
        let [a, b] = two.map(|who| app.world().get::<Transform>(who).unwrap().translation);
        let look = cast::look("spirit_hound");
        assert!(a.distance(b) > look.tall * look.broad * 1.9, "{a} {b}");
        assert!(a.z.max(b.z) <= HALF_WIDTH - 0.4);
    }

    #[test]
    fn visual_entity_allocation_does_not_change_real_idle_formation() {
        fn formation(dummy_count: usize) -> (Vec<Entity>, Vec<(u64, Vec3, Quat)>) {
            let mut app = app();
            let entities = app
                .world_mut()
                .run_system_once(move |mut commands: Commands, mut field: Field| {
                    let mut entities = Vec::new();
                    for _ in 0..3 {
                        for _ in 0..dummy_count {
                            commands.spawn_empty();
                        }
                        let at = Vec3::new(-12.0, 0.5, 0.0);
                        let entity = call(&mut commands, &mut field, 4, 1, at).unwrap();
                        commands.entity(entity).insert((
                            SkillSummon,
                            BoneSentry {
                                attack_remaining: 0.0,
                                damage: 20.0,
                            },
                        ));
                        entities.push(entity);
                    }
                    entities
                })
                .unwrap();
            tick(&mut app, 30.0);
            app.world_mut()
                .run_system_once(update_skill_summons)
                .unwrap();
            let mut positions: Vec<_> = app
                .world_mut()
                .query_filtered::<(&FormationSlot, &Transform), With<BoneSentry>>()
                .iter(app.world())
                .map(|(slot, transform)| (slot.0, transform.translation, transform.rotation))
                .collect();
            positions.sort_by_key(|(slot, _, _)| *slot);
            (entities, positions)
        }
        let (plain_entities, plain) = formation(0);
        let (visual_entities, with_visuals) = formation(79);
        assert_ne!(plain_entities, visual_entities);
        assert_eq!(plain, with_visuals);
        assert_eq!(
            plain.iter().map(|(slot, _, _)| *slot).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert!(plain.iter().all(|(_, position, rotation)| position.x
            > crate::game::resources::GATE_POSITION.x
            && (*rotation * Vec3::NEG_Z).dot(Vec3::X) > 0.99));
    }

    #[test]
    fn wall_turret_stops_firing_while_gate_is_down_and_resumes_after_rebuild() {
        let mut app = app();
        enemy(&mut app, 3.0);
        let tower = app
            .world_mut()
            .spawn((
                SkillSummon,
                FormationSlot(0),
                Visibility::Visible,
                BoltTurret {
                    remaining: 20.0,
                    attack_remaining: 0.0,
                    damage: 20.0,
                },
                Transform::default(),
            ))
            .id();
        app.world_mut().resource_mut::<GameSession>().core_hp = 0.0;
        app.world_mut()
            .resource_mut::<GameSession>()
            .gate_revive_remaining = 4.0;
        tick(&mut app, 1.0);
        app.world_mut()
            .run_system_once(update_rare_summons)
            .unwrap();
        assert_eq!(
            app.world_mut()
                .query::<&Projectile>()
                .iter(app.world())
                .count(),
            0
        );
        assert_eq!(
            app.world()
                .get::<BoltTurret>(tower)
                .unwrap()
                .attack_remaining,
            0.0
        );
        assert_eq!(
            app.world().get::<Visibility>(tower),
            Some(&Visibility::Hidden)
        );
        {
            let mut session = app.world_mut().resource_mut::<GameSession>();
            session.core_hp = session.core_max_hp;
            session.gate_revive_remaining = 0.0;
        }
        tick(&mut app, 0.1);
        app.world_mut()
            .run_system_once(update_rare_summons)
            .unwrap();
        assert_eq!(
            app.world_mut()
                .query::<&Projectile>()
                .iter(app.world())
                .count(),
            1
        );
        assert_eq!(
            app.world().get::<Visibility>(tower),
            Some(&Visibility::Inherited)
        );
    }
    #[test]
    fn skeleton_chases_before_emitting_real_contact_and_pause_freezes_it() {
        let mut app = app();
        let target = enemy(&mut app, 8.0);
        let skeleton = app
            .world_mut()
            .spawn((
                SkillSummon,
                FormationSlot(0),
                BoneSentry {
                    attack_remaining: 0.0,
                    damage: 50.0,
                },
                Transform::default(),
            ))
            .id();
        tick(&mut app, 0.25);
        app.world_mut()
            .run_system_once(update_skill_summons)
            .unwrap();
        let position = app.world().get::<Transform>(skeleton).unwrap().translation;
        assert!(position.x > 0.9 && position.x < 1.0);
        assert_eq!(
            app.world_mut()
                .query::<&SkillStrike>()
                .iter(app.world())
                .count(),
            0
        );
        app.world_mut().resource_mut::<GameSession>().paused = true;
        tick(&mut app, 1.0);
        app.world_mut()
            .run_system_once(update_skill_summons)
            .unwrap();
        assert_eq!(
            app.world().get::<Transform>(skeleton).unwrap().translation,
            position
        );
        app.world_mut().resource_mut::<GameSession>().paused = false;
        tick(&mut app, 32.0);
        app.world_mut()
            .run_system_once(update_skill_summons)
            .unwrap();
        assert!(
            (app.world()
                .get::<Transform>(skeleton)
                .unwrap()
                .translation
                .x
                - 6.9)
                .abs()
                < 0.001
        );
        let strikes: Vec<_> = app
            .world_mut()
            .query::<&SkillStrike>()
            .iter(app.world())
            .collect();
        // After reaching range, the rest of the32s step contains34 due contacts.
        assert_eq!(strikes.len(), 34);
        assert_eq!(strikes[0].target, target);
        assert_eq!(strikes[0].damage, 50.0);
        assert_eq!(strikes[0].profile.skill_index, Some(4));
    }
    #[test]
    fn hound_never_overshoots_at_high_speed_and_returns_when_enemy_dies() {
        let mut app = app();
        let target = enemy(&mut app, 6.0);
        let hound = app
            .world_mut()
            .spawn((
                SkillSummon,
                FormationSlot(0),
                SpiritHound {
                    source_skill: 5,
                    remaining: 100.0,
                    attack_remaining: 0.0,
                    damage: 20.0,
                },
                Transform::default(),
            ))
            .id();
        tick(&mut app, 10.0);
        app.world_mut()
            .run_system_once(update_skill_summons)
            .unwrap();
        let before = app.world().get::<Transform>(hound).unwrap().translation;
        assert!((before.x - 4.9).abs() < 0.001);
        app.world_mut().get_mut::<Enemy>(target).unwrap().hp = 0.0;
        tick(&mut app, 1.0);
        app.world_mut()
            .run_system_once(update_skill_summons)
            .unwrap();
        assert!(
            app.world()
                .get::<Transform>(hound)
                .unwrap()
                .translation
                .length()
                < before.length()
        );
    }
    #[test]
    fn water_elemental_approaches_range_while_stationary_turret_cannot_shoot_across_arena() {
        let mut app = app();
        enemy(&mut app, 15.0);
        let water = app
            .world_mut()
            .spawn((
                SkillSummon,
                FormationSlot(0),
                TideElemental {
                    remaining: 50.0,
                    attack_remaining: 0.0,
                    damage: 20.0,
                },
                Transform::default(),
            ))
            .id();
        let turret = app
            .world_mut()
            .spawn((
                SkillSummon,
                FormationSlot(0),
                BoltTurret {
                    remaining: 50.0,
                    attack_remaining: 0.0,
                    damage: 20.0,
                },
                Transform::default(),
            ))
            .id();
        tick(&mut app, 1.0);
        app.world_mut()
            .run_system_once(update_rare_summons)
            .unwrap();
        assert_eq!(
            app.world().get::<Transform>(water).unwrap().translation.x,
            3.5
        );
        assert_eq!(
            app.world().get::<Transform>(turret).unwrap().translation,
            Vec3::ZERO
        );
        assert_eq!(
            app.world_mut()
                .query::<&Projectile>()
                .iter(app.world())
                .count(),
            0
        );
        tick(&mut app, 2.0);
        app.world_mut()
            .run_system_once(update_rare_summons)
            .unwrap();
        assert!((app.world().get::<Transform>(water).unwrap().translation.x - 9.0).abs() < 0.001);
        assert_eq!(
            app.world_mut()
                .query::<&Projectile>()
                .iter(app.world())
                .count(),
            1
        );
    }
}

#[cfg(test)]
#[path = "summons_cadence_tests.rs"]
mod cadence_tests;

#[cfg(test)]
#[path = "rare_summons_cadence_tests.rs"]
mod rare_cadence_tests;
