use bevy::ecs::system::RunSystemOnce;

use super::super::{figures::Corpse, roster::Roster};
use super::*;

include!("collision_order_tests.rs");
include!("picker_rng_order_tests.rs");
include!("decision_phase_tests.rs");
include!("storm_order_tests.rs");
include!("orbit_order_tests.rs");
include!("wave_order_tests.rs");
include!("gate_state_tests.rs");
include!("cinder_order_tests.rs");
include!("glacier_order_tests.rs");
include!("frost_splash_order_tests.rs");
include!("designated_strike_tests.rs");
include!("native_aim_tests.rs");

fn test_enemy(hp: f32) -> Enemy {
    Enemy {
        hp,
        max_hp: 100.0,
        speed: 2.0,
        damage: 10.0,
        xp: 4,
        wood: 0,
        gold: 3,
        kill_credit: 1,
        elite: true,
    }
}

fn wave_test_app(elapsed: f32, wave: u32) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<EnemyAttackCue>()
        .init_resource::<SpawnDirector>()
        .init_resource::<WaveSpawnRuntime>()
        .init_resource::<RunRng>()
        .init_resource::<EncounterState>()
        .init_resource::<Roster>()
        .init_resource::<Fx>()
        .insert_resource(GameSession {
            elapsed,
            wave,
            ..default()
        });
    app
}

#[test]
fn pressure_scales_actual_wave_spawns_once_but_not_campaign_bosses() {
    let mut baseline = wave_test_app(544.0, 10);
    let mut tuned = wave_test_app(544.0, 10);
    tuned.init_resource::<EnemyPressureSettings>();
    baseline
        .world_mut()
        .insert_resource(RunRng::from_seed(1234));
    tuned.world_mut().insert_resource(RunRng::from_seed(1234));
    baseline.world_mut().run_system_once(spawn_wave).unwrap();
    tuned.world_mut().run_system_once(spawn_wave).unwrap();
    let collect = |app: &mut App| {
        let mut entries = app
            .world_mut()
            .query::<(Option<&Name>, &Transform, &Enemy, Option<&BossEnemy>)>()
            .iter(app.world())
            .map(|(name, transform, enemy, boss)| {
                // Entity reservation numbers belong to each world. Pair the
                // same seeded spawn by its actual identity and position.
                (
                    (
                        name.map_or("boss", Name::as_str).to_owned(),
                        transform.translation.x.to_bits(),
                        transform.translation.z.to_bits(),
                        boss.map(|boss| boss.index),
                    ),
                    enemy.hp,
                    enemy.damage,
                )
            })
            .collect::<Vec<_>>();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries
    };
    let before = collect(&mut tuned);
    let original = collect(&mut baseline);
    assert_eq!(before.len(), original.len());
    assert!(before.iter().any(|entry| entry.0.3.is_some()));
    assert!(before.iter().any(|entry| entry.0.3.is_none()));
    for (actual, old) in before.iter().zip(&original) {
        assert_eq!(actual.0, old.0, "paired worlds must match seeded spawns");
        let multiplier = if actual.0.3.is_some() { 1.0 } else { 1.84 };
        assert!(
            (actual.1 - old.1 * multiplier).abs() < 0.01,
            "actual={actual:?}, baseline={old:?}; ordinary HP must scale once, bosses remain unchanged"
        );
        assert_eq!(actual.2, old.2);
    }
    tuned.world_mut().run_system_once(spawn_wave).unwrap();
    let after = collect(&mut tuned);
    assert_eq!(
        after, before,
        "existing HP must not multiply on subsequent frames"
    );
    for number in [4, 9, 25] {
        let old = WAVES[number - 1];
        let scaled = pressure_wave(old, number as u32, Some(&EnemyPressureSettings::default()));
        assert_eq!(scaled.count, old.count);
        assert_eq!(scaled.damage_multiplier, old.damage_multiplier);
        assert!(
            (scaled.hp_multiplier / old.hp_multiplier
                - EnemyPressureSettings::default()
                    .at_wave(number as u32)
                    .health)
                .abs()
                < 0.001
        );
    }
}

#[test]
fn disabled_director_blocks_ordinary_elites_and_due_bosses_without_advancing_state() {
    let mut app = wave_test_app(300.0, 6);
    app.world_mut().resource_mut::<SpawnDirector>().enabled = false;
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs(30));
    let system = app.world_mut().register_system(spawn_wave);
    for _ in 0..3 {
        app.world_mut().run_system(system).unwrap();
    }
    assert_eq!(
        app.world_mut().query::<&Enemy>().iter(app.world()).count(),
        0
    );
    let director = app.world().resource::<SpawnDirector>();
    assert_eq!(director.boss_spawned, [false; 5]);
    assert_eq!(director.next_elite_at, 120.0);
    app.world_mut().resource_mut::<SpawnDirector>().enabled = true;
    app.world_mut().run_system(system).unwrap();
    assert!(app.world().resource::<SpawnDirector>().boss_spawned[0]);
    assert!(app.world_mut().query::<&Enemy>().iter(app.world()).count() > 0);
}

fn projectile_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<EnemyAttackCue>()
        .init_resource::<GameSession>()
        .init_resource::<DamageMeter>()
        .init_resource::<ArchiveState>()
        .init_resource::<TrialState>()
        .init_resource::<GoldChallengeState>()
        .init_resource::<PlayerBuild>()
        .init_resource::<HeroVitals>()
        .init_resource::<RunRng>()
        .init_resource::<BondRuntime>()
        .init_resource::<SkillRuntime>()
        .init_resource::<MarketEffects>()
        .init_resource::<BondRuntime>()
        .init_resource::<RunRng>()
        .init_resource::<EncounterState>()
        .init_resource::<Roster>()
        .init_resource::<Fx>();
    app
}

fn enemy_movement_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<EnemyAttackCue>()
        .init_resource::<GameSession>()
        .init_resource::<HeroVitals>()
        .init_resource::<MarketEffects>()
        .init_resource::<BondRuntime>()
        .init_resource::<EncounterState>()
        .init_resource::<RunRng>()
        .init_resource::<DodgeState>()
        .init_resource::<ActiveSkill>()
        .init_resource::<MoveIntent>()
        .init_resource::<Roster>()
        .init_resource::<Fx>()
        .init_resource::<SkillRuntime>();
    app.world_mut().spawn((Core, Transform::default()));
    app.world_mut()
        .spawn((Hero, Transform::default(), Visibility::Visible));
    app
}

#[test]
fn heal_cues_require_actual_healing_and_keep_original_aura_rate() {
    let mut app = enemy_movement_test_app();
    app.world_mut().spawn((
        test_enemy(100.0),
        EnemyArchetype(8),
        Transform::from_xyz(1.0, 0.0, 0.0),
    ));
    let target = app
        .world_mut()
        .spawn((test_enemy(100.0), Transform::from_xyz(2.0, 0.0, 0.0)))
        .id();
    let system = app.world_mut().register_system(enemy_auras);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs_f32(0.25));
    app.world_mut().run_system(system).unwrap();
    assert_eq!(app.world().resource::<Messages<EnemyAttackCue>>().len(), 0);
    app.world_mut().get_mut::<Enemy>(target).unwrap().hp = 50.0;
    for _ in 0..6 {
        app.world_mut().run_system(system).unwrap();
    }
    assert_eq!(app.world().get::<Enemy>(target).unwrap().hp, 53.0);
    let messages = app.world().resource::<Messages<EnemyAttackCue>>();
    let mut cursor = messages.get_cursor();
    let cues: Vec<_> = cursor.read(messages).collect();
    assert_eq!(cues.len(), 2);
    assert!(
        cues.iter()
            .all(|cue| matches!(cue.kind, EnemyAttackKind::Heal))
    );
}

#[test]
fn move_towards_radius_clamps_at_threshold_and_reports_leftover_time() {
    let (position, remaining, arrived) =
        move_towards_radius(Vec3::new(3.0, 0.0, 0.0), Vec3::ZERO, 2.0, 1.0, 1.25);
    assert!(arrived);
    assert!((position.x - 1.25).abs() < 0.000_001);
    assert!((remaining - 0.125).abs() < 0.000_001);

    let (position, remaining, arrived) =
        move_towards_radius(Vec3::new(3.0, 0.0, 0.0), Vec3::ZERO, 2.0, 0.75, 1.25);
    assert!(!arrived);
    assert!((position.x - 1.5).abs() < 0.000_001);
    assert_eq!(remaining, 0.0);
}

#[test]
fn gate_rebuilds_repeatedly_without_losing_and_pause_preserves_timer() {
    let mut app = App::new();
    app.init_resource::<Time>().init_resource::<GameSession>();
    app.world_mut().spawn(Core);
    let system = app.world_mut().register_system(tick_gate_rebuild);
    for _ in 0..5 {
        app.world_mut().resource_mut::<GameSession>().core_hp = 0.0;
        app.world_mut().run_system(system).unwrap();
        assert_eq!(
            app.world().resource::<GameSession>().gate_revive_remaining,
            4.0
        );
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(4));
        app.world_mut().resource_mut::<GameSession>().paused = true;
        app.world_mut().run_system(system).unwrap();
        assert_eq!(
            app.world().resource::<GameSession>().gate_revive_remaining,
            4.0
        );
        app.world_mut().resource_mut::<GameSession>().paused = false;
        app.world_mut().run_system(system).unwrap();
        assert_eq!(app.world().resource::<GameSession>().core_hp, 1000.0);
        assert!(!app.world().resource::<GameSession>().finished);
    }
}
#[test]
fn boss_charge_cannot_tunnel_through_live_gate_but_can_pass_collapsed_gate() {
    let mut session = GameSession::default();
    let gate = Some(Vec3::ZERO);
    let origin = Vec3::new(5.0, 0.0, -4.3);
    let target = Vec3::new(-3.0, 0.0, -4.3);
    assert_eq!(
        stop_at_live_gate(&session, gate, origin, target),
        Vec3::new(1.9, 0.0, -4.3)
    );
    session.core_hp = 0.0;
    assert_eq!(stop_at_live_gate(&session, gate, origin, target), target);
    session.core_hp = 1000.0;
    session.gate_revive_remaining = 2.0;
    assert_eq!(stop_at_live_gate(&session, gate, origin, target), target);
}

fn native_pending_shots(app: &mut App) -> usize {
    app.world_mut()
        .query::<&ranged_release::PendingRangedShot>()
        .iter(app.world())
        .count()
}

fn native_active_shots(app: &mut App) -> usize {
    app.world_mut()
        .query::<&Projectile>()
        .iter(app.world())
        .count()
}

// Metadata/aim fixtures keep their actual selected kind. Commit once, then
// run the real release system across forward virtual time without another
// auto_attack, movement, target substitution or fabricated projectile.
fn release_native_for_metadata(app: &mut App, commits: u64, shots: usize) {
    assert_eq!(
        app.world().resource::<BasicAttackCounter>().count(),
        commits
    );
    assert_eq!(native_active_shots(app), 0);
    assert_eq!(native_pending_shots(app), shots);
    let rng = app.world().resource::<RunRng>().state();
    app.world_mut()
        .run_system_once(ranged_release::release_pending)
        .unwrap();
    // A large fixture frame may already contain the complete windup.
    // Every committed shot must remain either pending or actually emitted.
    assert_eq!(native_active_shots(app) + native_pending_shots(app), shots);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(200));
    app.world_mut()
        .run_system_once(ranged_release::release_pending)
        .unwrap();
    assert_eq!(native_pending_shots(app), 0);
    assert_eq!(native_active_shots(app), shots);
    assert_eq!(
        app.world().resource::<BasicAttackCounter>().count(),
        commits
    );
    assert_eq!(app.world().resource::<RunRng>().state(), rng);
}

#[test]
fn basic_attack_counter_advances_once_per_successful_volley() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<EnemyAttackCue>()
        .init_resource::<GameSession>()
        .init_resource::<HeroVitals>()
        .init_resource::<PlayerBuild>()
        .init_resource::<MarketEffects>()
        .init_resource::<BondRuntime>()
        .init_resource::<RunRng>()
        .init_resource::<Roster>()
        .init_resource::<Fx>()
        .init_resource::<AttackClock>()
        .init_resource::<AttackVolleyRuntime>()
        .init_resource::<BasicAttackCounter>();
    app.world_mut().resource_mut::<PlayerBuild>().multishot = 3;
    app.world_mut().spawn((Hero, Transform::default()));
    app.world_mut()
        .spawn((test_enemy(100.0), Transform::from_xyz(2.0, 0.0, 0.0)));
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs(1));

    app.world_mut()
        .run_system_once(auto_attack)
        .expect("auto attack should run");

    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 1);
    assert_eq!(native_active_shots(&mut app), 0);
    assert_eq!(native_pending_shots(&mut app), 3);
    assert_eq!(
        native_active_shots(&mut app) + native_pending_shots(&mut app),
        3,
        "three committed native shots still represent one basic-attack volley"
    );
}

#[test]
fn archer_native_volley_aims_distinct_targets_and_attaches_real_bounces() {
    let mut app = projectile_test_app();
    app.init_resource::<AttackClock>()
        .init_resource::<AttackVolleyRuntime>()
        .init_resource::<BasicAttackCounter>();
    app.world_mut().resource_mut::<HeroVitals>().kind = HeroKind::EmberRanger;
    app.world_mut().resource_mut::<HeroVitals>().level = 10;
    app.world_mut()
        .resource_mut::<PlayerBuild>()
        .attacks_per_second = 1.0;
    app.world_mut().spawn((Hero, Transform::default()));
    app.world_mut()
        .spawn((test_enemy(1000.0), Transform::from_xyz(3.0, 0.0, -1.0)));
    app.world_mut()
        .spawn((test_enemy(1000.0), Transform::from_xyz(3.0, 0.0, 1.0)));
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs(1));
    app.world_mut().run_system_once(auto_attack).unwrap();
    release_native_for_metadata(&mut app, 1, 2);
    let mut arrows = app
        .world_mut()
        .query::<(&Projectile, &basic_attacks::Ricochet)>();
    let arrows: Vec<_> = arrows.iter(app.world()).collect();
    assert_eq!(arrows.len(), 2);
    assert!(arrows.iter().all(|(_, bounce)| bounce.remaining == 1));
    assert!(arrows[0].0.velocity.z * arrows[1].0.velocity.z < 0.0);
    assert_eq!(arrows[0].0.damage, arrows[1].0.damage);
}

#[test]
fn archer_single_enemy_never_receives_duplicate_initial_arrows() {
    for level in [1, 9, 10, 20, 40] {
        let mut app = projectile_test_app();
        app.init_resource::<AttackClock>()
            .init_resource::<AttackVolleyRuntime>()
            .init_resource::<BasicAttackCounter>();
        {
            let mut vitals = app.world_mut().resource_mut::<HeroVitals>();
            vitals.kind = HeroKind::EmberRanger;
            vitals.level = level;
        }
        app.world_mut()
            .resource_mut::<PlayerBuild>()
            .attacks_per_second = 1.0;
        app.world_mut().spawn((Hero, Transform::default()));
        app.world_mut()
            .spawn((test_enemy(1000.0), Transform::from_xyz(3.0, 0.0, 0.0)));
        app.world_mut()
            .spawn((test_enemy(0.0), Transform::from_xyz(3.0, 0.0, 1.0)));
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(1));
        app.world_mut().run_system_once(auto_attack).unwrap();
        release_native_for_metadata(&mut app, 1, 1);
        let mut arrows = app
            .world_mut()
            .query::<(&Projectile, Option<&basic_attacks::Ricochet>)>();
        let arrows: Vec<_> = arrows.iter(app.world()).collect();
        assert_eq!(arrows.len(), 1, "level {level}");
        assert_eq!(arrows[0].1.is_some(), level >= 10);
        assert_eq!(arrows[0].0.radius, 0.48);
        assert_eq!(
            arrows[0].0.velocity,
            Vec3::X * app.world().resource::<PlayerBuild>().projectile_speed
        );
        assert_eq!(
            arrows[0].0.damage,
            app.world().resource::<PlayerBuild>().attack_damage
        );
    }
}

#[test]
fn ricochet_hits_alive_unvisited_targets_and_applies_falloff() {
    let mut app = projectile_test_app();
    app.world_mut()
        .insert_resource(RunRng::from_seed(123456789));
    let first = app
        .world_mut()
        .spawn((
            test_enemy(1000.0),
            EnemyArmor(20.0),
            Transform::from_xyz(2.0, 0.0, 0.0),
        ))
        .id();
    let second = app
        .world_mut()
        .spawn((
            test_enemy(1000.0),
            EnemyArmor(20.0),
            Transform::from_xyz(2.0, 0.0, 3.0),
        ))
        .id();
    let third = app
        .world_mut()
        .spawn((
            test_enemy(1000.0),
            EnemyArmor(20.0),
            Transform::from_xyz(2.0, 0.0, 6.0),
        ))
        .id();
    let dead = app
        .world_mut()
        .spawn((test_enemy(0.0), Transform::from_xyz(2.0, 0.0, 1.0)))
        .id();
    let projectile = app
        .world_mut()
        .run_system_once(|mut commands: Commands| {
            let entity = commands
                .spawn((
                    Transform::from_xyz(2.0, 0.0, 0.0),
                    Projectile {
                        velocity: Vec3::X * 20.0,
                        damage: 100.0,
                        radius: 0.1,
                        remaining_hits: 0,
                        lifetime: 1.0,
                    },
                ))
                .id();
            commands
                .entity(entity)
                .insert(basic_attacks::Ricochet::new(2));
            entity
        })
        .unwrap();
    app.world_mut().run_system_once(projectile_hits).unwrap();
    assert_eq!(app.world().get::<Enemy>(first).unwrap().hp, 950.0);
    assert_eq!(
        app.world()
            .get::<basic_attacks::Ricochet>(projectile)
            .unwrap()
            .target,
        Some(second)
    );
    assert_eq!(
        app.world().get::<Projectile>(projectile).unwrap().damage,
        75.0
    );
    app.world_mut()
        .get_mut::<Transform>(projectile)
        .unwrap()
        .translation = Vec3::new(2.0, 0.0, 3.0);
    app.world_mut().run_system_once(projectile_hits).unwrap();
    assert_eq!(app.world().get::<Enemy>(second).unwrap().hp, 962.5);
    assert_eq!(
        app.world()
            .get::<basic_attacks::Ricochet>(projectile)
            .unwrap()
            .target,
        Some(third)
    );
    assert_eq!(
        app.world().get::<Projectile>(projectile).unwrap().damage,
        56.25
    );
    app.world_mut()
        .get_mut::<Transform>(projectile)
        .unwrap()
        .translation = Vec3::new(2.0, 0.0, 6.0);
    app.world_mut().run_system_once(projectile_hits).unwrap();
    assert_eq!(app.world().get::<Enemy>(third).unwrap().hp, 971.875);
    assert_eq!(app.world().get::<Enemy>(dead).unwrap().hp, 0.0);
    assert_eq!(app.world().get::<Enemy>(first).unwrap().hp, 950.0);
    assert!(app.world().get::<Projectile>(projectile).is_none());
    assert!(
        app.world()
            .get::<basic_attacks::Ricochet>(projectile)
            .is_none()
    );
}

#[test]
fn pierce_keeps_full_damage_until_final_contact_then_redirects_a_real_arrow() {
    let mut app = projectile_test_app();
    app.world_mut()
        .insert_resource(RunRng::from_seed(123456789));
    let first = app
        .world_mut()
        .spawn((
            test_enemy(1000.0),
            EnemyArmor(20.0),
            Transform::from_xyz(2.0, 0.0, 0.0),
        ))
        .id();
    let second = app
        .world_mut()
        .spawn((
            test_enemy(1000.0),
            EnemyArmor(20.0),
            Transform::from_xyz(4.0, 0.0, 0.0),
        ))
        .id();
    let next = app
        .world_mut()
        .spawn((test_enemy(1000.0), Transform::from_xyz(4.0, 0.0, 3.0)))
        .id();
    let projectile = app
        .world_mut()
        .run_system_once(|mut commands: Commands| {
            let entity = commands
                .spawn((
                    Transform::from_xyz(6.0, 0.0, 0.0),
                    Projectile {
                        velocity: Vec3::X * 20.0,
                        damage: 100.0,
                        radius: 0.1,
                        remaining_hits: 1,
                        lifetime: 1.0,
                    },
                ))
                .id();
            commands
                .entity(entity)
                .insert(basic_attacks::Ricochet::new(1));
            entity
        })
        .unwrap();
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs_f32(0.3));
    app.world_mut().run_system_once(projectile_hits).unwrap();
    assert_eq!(app.world().get::<Enemy>(first).unwrap().hp, 950.0);
    assert_eq!(app.world().get::<Enemy>(second).unwrap().hp, 950.0);
    assert_eq!(app.world().get::<Enemy>(next).unwrap().hp, 1000.0);
    assert_eq!(
        app.world()
            .get::<basic_attacks::Ricochet>(projectile)
            .unwrap()
            .target,
        Some(next)
    );
    assert_eq!(
        app.world().get::<Projectile>(projectile).unwrap().damage,
        75.0
    );
}

#[test]
fn mage_inherits_genuine_archer_volley_bounces_and_warrior_cleave_after_absorption() {
    let mut app = projectile_test_app();
    app.init_resource::<AttackClock>()
        .init_resource::<AttackVolleyRuntime>()
        .init_resource::<BasicAttackCounter>()
        .add_plugins(super::super::hero_fusion::HeroFusionPlugin);
    app.world_mut().resource_mut::<HeroVitals>().kind = HeroKind::StormSavant;
    app.world_mut().resource_mut::<HeroVitals>().level = 40;
    app.world_mut()
        .resource_mut::<PlayerBuild>()
        .attacks_per_second = 1.0;
    {
        let mut fusion = app.world_mut().resource_mut::<super::super::HeroFusion>();
        fusion.record_absorbed(HeroKind::StoneWarden);
        fusion.record_absorbed(HeroKind::EmberRanger);
    }
    app.world_mut().spawn((Hero, Transform::default()));
    app.world_mut()
        .spawn((test_enemy(1000.0), Transform::from_xyz(2.0, 0.0, 0.0)));
    for _ in 0..8 {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(1));
        app.world_mut().run_system_once(auto_attack).unwrap();
    }
    app.update();
    let mut arrows=app.world_mut().query_filtered::<(&Projectile,&basic_attacks::Ricochet),With<super::super::hero_fusion::FusionAttack>>();
    let arrows: Vec<_> = arrows.iter(app.world()).collect();
    assert_eq!(arrows.len(), 1);
    assert!(arrows.iter().all(|(_, bounce)| bounce.remaining == 3));
    let base = app.world().resource::<PlayerBuild>().attack_damage;
    assert!(
        arrows
            .iter()
            .all(|(arrow, _)| (arrow.damage - base * 0.45).abs() < 0.001)
    );
    let mut swings = app
        .world_mut()
        .query_filtered::<&PendingSwing, With<super::super::hero_fusion::FusionAttack>>();
    let swing = swings.single(app.world()).unwrap();
    assert_eq!(swing.hit_limit, 3);
    assert!((swing.damage - base * 0.45).abs() < 0.001);
    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 8);
}

#[test]
fn bounced_arrow_steers_toward_moving_target_without_teleporting_and_retires_if_it_dies() {
    let mut app = projectile_test_app();
    let target = app
        .world_mut()
        .spawn((test_enemy(1000.0), Transform::from_xyz(8.0, 0.0, 0.0)))
        .id();
    let projectile = app
        .world_mut()
        .run_system_once(move |mut commands: Commands| {
            let entity = commands
                .spawn((
                    Transform::default(),
                    Projectile {
                        velocity: Vec3::X * 10.0,
                        damage: 100.0,
                        radius: 0.1,
                        remaining_hits: 0,
                        lifetime: 1.0,
                    },
                ))
                .id();
            commands.entity(entity).insert(basic_attacks::Ricochet {
                remaining: 0,
                bounces_used: 1,
                target: Some(target),
            });
            entity
        })
        .unwrap();
    app.world_mut()
        .get_mut::<Transform>(target)
        .unwrap()
        .translation
        .z = 4.0;
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs_f32(0.1));
    app.world_mut().resource_mut::<GameSession>().paused = true;
    app.world_mut().run_system_once(move_projectiles).unwrap();
    assert_eq!(
        app.world()
            .get::<Transform>(projectile)
            .unwrap()
            .translation,
        Vec3::ZERO
    );
    app.world_mut().resource_mut::<GameSession>().paused = false;
    app.world_mut().run_system_once(move_projectiles).unwrap();
    let position = app
        .world()
        .get::<Transform>(projectile)
        .unwrap()
        .translation;
    assert!(position.x > 0.0 && position.z > 0.0);
    assert!((position.length() - 1.0).abs() < 0.001);
    assert_eq!(app.world().get::<Enemy>(target).unwrap().hp, 1000.0);
    app.world_mut().get_mut::<Enemy>(target).unwrap().hp = 0.0;
    app.world_mut().run_system_once(move_projectiles).unwrap();
    assert!(app.world().get::<Projectile>(projectile).is_none());
    assert!(
        app.world()
            .get::<basic_attacks::Ricochet>(projectile)
            .is_none()
    );
}

#[test]
fn melee_basics_require_weapon_reach_and_count_one_swing() {
    let mut app = projectile_test_app();
    app.init_resource::<AttackClock>()
        .init_resource::<AttackVolleyRuntime>()
        .init_resource::<BasicAttackCounter>();
    app.world_mut().resource_mut::<HeroVitals>().kind = HeroKind::StoneWarden;
    app.world_mut().resource_mut::<PlayerBuild>().multishot = 3;
    app.world_mut()
        .resource_mut::<PlayerBuild>()
        .attacks_per_second = 1.0;
    app.world_mut().spawn((Hero, Transform::default()));
    let enemy = app
        .world_mut()
        .spawn((test_enemy(100.0), Transform::from_xyz(7.0, 0.0, 0.0)))
        .id();
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs(1));
    app.world_mut().run_system_once(auto_attack).unwrap();
    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 0);
    assert_eq!(
        app.world_mut()
            .query::<&PendingSwing>()
            .iter(app.world())
            .count(),
        0
    );
    app.world_mut()
        .get_mut::<Transform>(enemy)
        .unwrap()
        .translation
        .x = 1.5;
    app.world_mut().run_system_once(auto_attack).unwrap();
    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 1);
    assert_eq!(
        app.world_mut()
            .query::<&PendingSwing>()
            .iter(app.world())
            .count(),
        1
    );
    assert_eq!(
        app.world_mut()
            .query::<&Projectile>()
            .iter(app.world())
            .count(),
        0,
        "starting a melee swing must not launch a projectile"
    );
}

mod melee_audio_tests {
    include!("melee_audio_tests.rs");
}

#[test]
fn weapon_contact_uses_shared_damage_resolution_and_cannot_hit_behind() {
    let mut app = projectile_test_app();
    app.world_mut().resource_mut::<HeroVitals>().kind = HeroKind::StoneWarden;
    app.world_mut()
        .insert_resource(RunRng::from_seed(123456789));
    let hero = app.world_mut().spawn((Hero, Transform::default())).id();
    let primary = app
        .world_mut()
        .spawn((test_enemy(100.0), Transform::from_xyz(1.5, 0.0, 0.0)))
        .id();
    let nearby = app
        .world_mut()
        .spawn((test_enemy(100.0), Transform::from_xyz(1.3, 0.0, 0.2)))
        .id();
    let behind = app
        .world_mut()
        .spawn((test_enemy(100.0), Transform::from_xyz(-1.0, 0.0, 0.0)))
        .id();
    app.world_mut().entity_mut(primary).insert(EnemyArmor(20.0));
    app.world_mut().entity_mut(nearby).insert(EnemyArmor(20.0));
    app.world_mut().spawn(PendingSwing {
        whoosh_consumed: false,
        hero,
        target: primary,
        kind: HeroKind::StoneWarden,
        direction: Vec3::X,
        damage: 10.0,
        hit_limit: 2,
        remaining: 0.05,
    });
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(100));
    app.world_mut()
        .run_system_once(basic_attacks::resolve_swings)
        .unwrap();
    let mut contacts = app
        .world_mut()
        .query::<(&Projectile, Has<missiles::Missile>)>();
    assert_eq!(contacts.iter(app.world()).count(), 2);
    for (contact, seen) in contacts.iter(app.world()) {
        assert_eq!(contact.velocity, Vec3::ZERO);
        assert!(!seen, "the blow of a weapon is not a bullet");
    }
    app.world_mut().run_system_once(move_projectiles).unwrap();
    app.world_mut().run_system_once(projectile_hits).unwrap();
    assert_eq!(app.world().get::<Enemy>(primary).unwrap().hp, 95.0);
    assert_eq!(app.world().get::<Enemy>(nearby).unwrap().hp, 97.0);
    assert_eq!(app.world().get::<Enemy>(behind).unwrap().hp, 100.0);
    assert_eq!(
        app.world_mut()
            .query::<&Projectile>()
            .iter(app.world())
            .count(),
        0,
        "it is over at once"
    );
}

#[test]
fn melee_target_can_leave_reach_during_windup() {
    let mut app = projectile_test_app();
    app.world_mut().resource_mut::<HeroVitals>().kind = HeroKind::IronBerserker;
    let hero = app.world_mut().spawn((Hero, Transform::default())).id();
    let target = app
        .world_mut()
        .spawn((test_enemy(100.0), Transform::from_xyz(1.0, 0.0, 0.0)))
        .id();
    app.world_mut().spawn(PendingSwing {
        whoosh_consumed: false,
        hero,
        target,
        kind: HeroKind::IronBerserker,
        direction: Vec3::X,
        damage: 10.0,
        hit_limit: 1,
        remaining: 0.12,
    });
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(50));
    app.world_mut()
        .run_system_once(basic_attacks::resolve_swings)
        .unwrap();
    assert_eq!(
        app.world_mut()
            .query::<&PendingSwing>()
            .iter(app.world())
            .count(),
        1
    );
    app.world_mut()
        .get_mut::<Transform>(target)
        .unwrap()
        .translation
        .x = 6.0;
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(100));
    app.world_mut()
        .run_system_once(basic_attacks::resolve_swings)
        .unwrap();
    assert_eq!(
        app.world_mut()
            .query::<&PendingSwing>()
            .iter(app.world())
            .count(),
        0
    );
    assert_eq!(
        app.world_mut()
            .query::<&Projectile>()
            .iter(app.world())
            .count(),
        0
    );
    assert_eq!(app.world().get::<Enemy>(target).unwrap().hp, 100.0);
}

#[test]
fn auto_attack_catches_up_every_elapsed_volley_and_preserves_timer_remainder() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<EnemyAttackCue>()
        .init_resource::<GameSession>()
        .init_resource::<HeroVitals>()
        .init_resource::<PlayerBuild>()
        .init_resource::<MarketEffects>()
        .init_resource::<BondRuntime>()
        .init_resource::<RunRng>()
        .init_resource::<Roster>()
        .init_resource::<Fx>()
        .init_resource::<AttackClock>()
        .init_resource::<AttackVolleyRuntime>()
        .init_resource::<BasicAttackCounter>();
    {
        let mut build = app.world_mut().resource_mut::<PlayerBuild>();
        build.attacks_per_second = 2.0;
        build.multishot = 2;
    }
    app.world_mut().spawn((Hero, Transform::default()));
    app.world_mut()
        .spawn((test_enemy(100.0), Transform::from_xyz(2.0, 0.0, 0.0)));
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(1_750));

    app.world_mut()
        .run_system_once(auto_attack)
        .expect("large-delta auto attack should run");

    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 3);
    assert_eq!(native_active_shots(&mut app), 0);
    assert_eq!(native_pending_shots(&mut app), 6);
    assert_eq!(
        native_active_shots(&mut app) + native_pending_shots(&mut app),
        6,
        "three elapsed volleys must retain all six native shot obligations"
    );
    assert!(
        (app.world().resource::<AttackClock>().0.elapsed_secs() - 0.25).abs() < 0.000_001,
        "the repeating timer must retain the quarter-second remainder"
    );
}

#[test]
fn absorbed_melee_strikes_at_ranged_target_without_counting_another_basic_attack() {
    let mut app = projectile_test_app();
    app.init_resource::<BasicAttackCounter>();
    app.world_mut().resource_mut::<HeroVitals>().kind = HeroKind::StormSavant;
    let hero = app.world_mut().spawn((Hero, Transform::default())).id();
    let target = app
        .world_mut()
        .spawn((test_enemy(1000.0), Transform::from_xyz(5.0, 0.0, 0.0)))
        .id();
    app.world_mut().spawn((
        super::super::hero_fusion::FusionAttack {
            kind: HeroKind::StoneWarden,
            origin: Vec3::new(4.4, 0.0, 0.0),
        },
        PendingSwing {
            whoosh_consumed: false,
            hero,
            target,
            kind: HeroKind::StoneWarden,
            direction: Vec3::X,
            damage: 45.0,
            hit_limit: 3,
            remaining: 0.0,
        },
    ));
    app.world_mut()
        .run_system_once(basic_attacks::resolve_swings)
        .unwrap();
    let contacts = app
        .world_mut()
        .query_filtered::<Entity, With<super::super::hero_fusion::FusionAttack>>()
        .iter(app.world())
        .count();
    assert_eq!(
        contacts, 1,
        "ranged host must emit the old sword's actual contact"
    );
    app.world_mut().run_system_once(projectile_hits).unwrap();
    assert!(app.world().get::<Enemy>(target).unwrap().hp < 1000.0);
    assert_eq!(
        app.world().resource::<BasicAttackCounter>().0,
        0,
        "a legacy cannot recursively advance the primary attack cadence"
    );
}

#[test]
fn bamboo_bonus_is_a_real_weapon_volley_without_advancing_clock_or_recursing() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<GameSession>()
        .init_resource::<HeroVitals>()
        .init_resource::<SkillRuntime>()
        .init_resource::<PlayerBuild>()
        .init_resource::<MarketEffects>()
        .init_resource::<RunRng>()
        .init_resource::<Roster>()
        .init_resource::<Fx>()
        .init_resource::<AttackClock>()
        .init_resource::<AttackVolleyRuntime>()
        .init_resource::<BasicAttackCounter>()
        .add_plugins(crate::game::bonds::BondsPlugin);
    app.world_mut()
        .resource_mut::<PlayerBuild>()
        .owned_bond_cards[crate::game::bond_catalog::BondCardId::BambooCloudSword.index()] = true;
    app.update();
    app.world_mut().resource_mut::<HeroVitals>().kind = HeroKind::EmberRanger;
    app.world_mut()
        .resource_mut::<PlayerBuild>()
        .attacks_per_second = 2.0;
    let seed = (0..10000)
        .find(|seed| RunRng::from_seed(*seed).unit() < 0.15)
        .unwrap();
    app.insert_resource(RunRng::from_seed(seed));
    app.world_mut().spawn((Hero, Transform::default()));
    app.world_mut()
        .spawn((test_enemy(1000.0), Transform::from_xyz(2.0, 0.0, 0.0)));
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(500));
    app.world_mut().run_system_once(auto_attack).unwrap();
    assert_eq!(
        app.world()
            .resource::<AttackVolleyRuntime>()
            .resolved_this_frame,
        2
    );
    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 2);
    assert_eq!(app.world().resource::<AttackVolleyRuntime>().pending, 0);
    assert!(app.world().resource::<AttackClock>().0.elapsed_secs() < 0.001);
    release_native_for_metadata(&mut app, 2, 2);
    let flights: Vec<_> = app
        .world_mut()
        .query::<(&Projectile, &missiles::Missile)>()
        .iter(app.world())
        .collect();
    assert_eq!(
        flights.len(),
        2,
        "one native arrow plus one arrow in exactly one nonrecursive bonus volley"
    );
    assert!(
        flights
            .iter()
            .all(|(p, _)| p.damage == app.world().resource::<PlayerBuild>().attack_damage)
    );
}

#[test]
fn attack_catch_up_backlog_carries_every_volley_without_dropping_over_cap_work() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<EnemyAttackCue>()
        .init_resource::<GameSession>()
        .init_resource::<HeroVitals>()
        .init_resource::<PlayerBuild>()
        .init_resource::<MarketEffects>()
        .init_resource::<BondRuntime>()
        .init_resource::<RunRng>()
        .init_resource::<Roster>()
        .init_resource::<Fx>()
        .init_resource::<AttackClock>()
        .init_resource::<AttackVolleyRuntime>()
        .init_resource::<BasicAttackCounter>();
    app.world_mut()
        .resource_mut::<PlayerBuild>()
        .attacks_per_second = 20.0;
    app.world_mut()
        .resource_mut::<AttackClock>()
        .0
        .set_elapsed(std::time::Duration::from_millis(49));
    app.world_mut().spawn((Hero, Transform::default()));
    app.world_mut()
        .spawn((test_enemy(100.0), Transform::from_xyz(2.0, 0.0, 0.0)));
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs(1));

    app.world_mut()
        .run_system_once(auto_attack)
        .expect("first capped attack frame should run");
    {
        let runtime = app.world().resource::<AttackVolleyRuntime>();
        assert_eq!(runtime.resolved_this_frame, MAX_ATTACK_CATCH_UP_VOLLEYS);
        assert_eq!(runtime.pending, 12);
    }

    app.world_mut()
        .resource_mut::<PlayerBuild>()
        .attacks_per_second = 0.2;
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(10));
    app.world_mut()
        .run_system_once(auto_attack)
        .expect("second backlog frame should run");
    {
        let runtime = app.world().resource::<AttackVolleyRuntime>();
        assert_eq!(runtime.resolved_this_frame, MAX_ATTACK_CATCH_UP_VOLLEYS);
        assert_eq!(runtime.pending, 4);
    }

    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(10));
    app.world_mut()
        .run_system_once(auto_attack)
        .expect("final backlog frame should run");
    let runtime = app.world().resource::<AttackVolleyRuntime>();
    assert_eq!(runtime.resolved_this_frame, 4);
    assert_eq!(runtime.pending, 0);
    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 20);
    assert_eq!(native_active_shots(&mut app), 0);
    assert_eq!(native_pending_shots(&mut app), 20);
    assert_eq!(
        native_active_shots(&mut app) + native_pending_shots(&mut app),
        20
    );
}

#[test]
fn attack_backlog_is_discarded_when_no_valid_target_exists() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<EnemyAttackCue>()
        .init_resource::<GameSession>()
        .init_resource::<HeroVitals>()
        .init_resource::<PlayerBuild>()
        .init_resource::<MarketEffects>()
        .init_resource::<BondRuntime>()
        .init_resource::<RunRng>()
        .init_resource::<Roster>()
        .init_resource::<Fx>()
        .init_resource::<AttackClock>()
        .insert_resource(AttackVolleyRuntime {
            pending: 7,
            resolved_this_frame: 3,
        })
        .init_resource::<BasicAttackCounter>();
    app.world_mut().spawn((Hero, Transform::default()));
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(10));

    app.world_mut()
        .run_system_once(auto_attack)
        .expect("targetless attack frame should run");

    let runtime = app.world().resource::<AttackVolleyRuntime>();
    assert_eq!(runtime.resolved_this_frame, 0);
    assert_eq!(runtime.pending, 0);
    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 0);
}

#[test]
fn swept_segment_reports_entry_progress_and_handles_stationary_projectiles() {
    let start = Vec3::ZERO;
    let end = Vec3::new(10.0, 0.0, 0.0);
    let entry = segment_sphere_hit_progress(start, end, Vec3::new(5.0, 0.0, 0.0), 0.5)
        .expect("centered segment should cross the sphere");
    assert!((entry - 0.45).abs() < 0.000_001);
    assert_eq!(
        segment_sphere_hit_progress(start, end, Vec3::new(5.0, 1.0, 0.0), 0.5,),
        None
    );
    assert_eq!(
        segment_sphere_hit_progress(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, 0.1),
        Some(0.0)
    );
    assert_eq!(
        segment_sphere_hit_progress(Vec3::ZERO, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 0.1,),
        None
    );
}

#[test]
fn expired_projectile_resolves_its_final_sweep_before_it_is_gone() {
    let mut app = projectile_test_app();
    let mut enemy_data = test_enemy(100.0);
    enemy_data.elite = false;
    let enemy = app
        .world_mut()
        .spawn((enemy_data, Transform::from_xyz(4.0, 0.0, 0.0)))
        .id();
    let projectile = app
        .world_mut()
        .run_system_once(|mut commands: Commands| {
            commands
                .spawn((
                    Transform::default(),
                    Projectile {
                        velocity: Vec3::X * 20.0,
                        damage: 37.0,
                        radius: 0.1,
                        remaining_hits: 0,
                        lifetime: 0.4,
                    },
                ))
                .id()
        })
        .expect("projectile fixture should run");
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(500));

    app.world_mut()
        .run_system_once(move_projectiles)
        .expect("large projectile step should run");
    assert_eq!(
        app.world()
            .get::<Transform>(projectile)
            .unwrap()
            .translation
            .x,
        8.0,
        "travel is clamped to the remaining 0.4-second lifetime"
    );
    assert!(app.world().get::<Projectile>(projectile).is_some());

    app.world_mut()
        .run_system_once(projectile_hits)
        .expect("expired projectile final sweep should resolve");
    assert_eq!(app.world().get::<Enemy>(enemy).unwrap().hp, 63.0);
    assert!(app.world().get::<Projectile>(projectile).is_none());
}

#[test]
fn swept_projectile_hits_nearest_enemy_first_even_when_spawned_last() {
    let mut app = projectile_test_app();
    let mut far_data = test_enemy(100.0);
    far_data.elite = false;
    let far = app
        .world_mut()
        .spawn((far_data, Transform::from_xyz(7.0, 0.0, 0.0)))
        .id();
    let mut near_data = test_enemy(100.0);
    near_data.elite = false;
    let near = app
        .world_mut()
        .spawn((near_data, Transform::from_xyz(3.0, 0.0, 0.0)))
        .id();
    app.world_mut()
        .run_system_once(|mut commands: Commands| {
            commands.spawn((
                Transform::default(),
                Projectile {
                    velocity: Vec3::X * 20.0,
                    damage: 25.0,
                    radius: 0.1,
                    remaining_hits: 0,
                    lifetime: 2.0,
                },
            ));
        })
        .expect("projectile fixture should run");
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(500));

    app.world_mut()
        .run_system_once(move_projectiles)
        .expect("projectile movement should run");
    app.world_mut()
        .run_system_once(projectile_hits)
        .expect("ordered swept collision should run");

    assert_eq!(app.world().get::<Enemy>(near).unwrap().hp, 75.0);
    assert_eq!(app.world().get::<Enemy>(far).unwrap().hp, 100.0);
}

#[test]
fn opening_assaults_spawn_real_groups_at_every_supported_speed() {
    for speed in [1.0_f32, 2.0, 4.0, 8.0, 16.0, 32.0] {
        let mut app = wave_test_app(0.0, 1);
        app.init_resource::<RaidWarning>();
        app.world_mut().insert_resource(RunRng::from_seed(42));
        let mut elapsed = 0.0_f32;
        let mut previous = 0;
        let mut groups = Vec::new();
        while elapsed < 60.0 {
            app.world_mut().resource_mut::<GameSession>().elapsed = elapsed;
            app.world_mut().run_system_once(spawn_wave).unwrap();
            let count = app.world_mut().query::<&Enemy>().iter(app.world()).count();
            if count > previous {
                groups.push(count - previous);
            }
            previous = count;
            elapsed += speed / 60.0;
        }
        assert_eq!(groups, vec![4, 8, 6], "speed {speed}");
        assert!(
            app.world()
                .resource::<WaveSpawnRuntime>()
                .backlog
                .is_empty()
        );
    }
}

#[test]
fn announced_rush_enters_as_one_real_group_and_never_repeats_on_the_same_frame() {
    let mut app = wave_test_app(199.999, 4);
    app.init_resource::<RaidWarning>();
    app.world_mut().run_system_once(spawn_wave).unwrap();
    let mut living = app
        .world_mut()
        .query_filtered::<Entity, (With<Enemy>, Without<BossEnemy>)>();
    assert_eq!(living.iter(app.world()).count(), 8);
    assert!(app.world().resource::<RaidWarning>().remaining_secs > 0.0);
    assert_eq!(app.world().resource::<RaidWarning>().count, 14);
    app.world_mut().resource_mut::<GameSession>().elapsed = 200.0;
    app.world_mut().run_system_once(spawn_wave).unwrap();
    assert_eq!(living.iter(app.world()).count(), 22);
    assert_eq!(app.world().resource::<RaidWarning>().remaining_secs, 0.0);
    app.world_mut().run_system_once(spawn_wave).unwrap();
    assert_eq!(living.iter(app.world()).count(), 22);
    app.world_mut().resource_mut::<GameSession>().elapsed = 221.0;
    app.world_mut().run_system_once(spawn_wave).unwrap();
    assert_eq!(app.world().resource::<RaidWarning>().remaining_secs, 3.0);
    app.world_mut().resource_mut::<GameSession>().paused = true;
    let count = living.iter(app.world()).count();
    app.world_mut().run_system_once(spawn_wave).unwrap();
    assert_eq!(living.iter(app.world()).count(), count);
    assert_eq!(app.world().resource::<RaidWarning>().remaining_secs, 3.0);
}

#[test]
fn shortened_chapter_spawns_each_real_boss_on_its_scaled_checkpoint() {
    for index in 0..5 {
        let checkpoint = 600. * (index + 1) as f32 / 5.;
        let mut app = wave_test_app(checkpoint - 0.01, ((index + 1) * 5) as u32);
        app.world_mut().resource_mut::<GameSession>().duration = 600.;
        app.world_mut().run_system_once(spawn_wave).unwrap();
        assert!(!app.world().resource::<SpawnDirector>().boss_spawned[index]);
        app.world_mut().resource_mut::<GameSession>().elapsed = checkpoint;
        app.world_mut().run_system_once(spawn_wave).unwrap();
        assert!(app.world().resource::<SpawnDirector>().boss_spawned[index]);
        let count = app
            .world_mut()
            .query::<&BossEnemy>()
            .iter(app.world())
            .count();
        assert_eq!(count, index + 1);
    }
}

/// Somebody who only takes up room.
fn fill(app: &mut App, rank: Rank, count: usize) -> Vec<Entity> {
    app.world_mut()
        .run_system_once(move |mut commands: Commands, mut field: Field| {
            let bodies = vec![(cast::look("gnawling"), 1.0, Vec3::ZERO); count];
            field.roster.admit(&mut commands, rank, &bodies).unwrap()
        })
        .unwrap()
}

#[test]
fn a_boss_comes_on_time_even_when_the_horde_has_no_more_room() {
    let mut app = wave_test_app(BOSSES[0].spawn_seconds - 0.001, 5);
    fill(&mut app, Rank::Horde, MAX_REGULAR_ENEMIES);
    {
        let mut runtime = app.world_mut().resource_mut::<WaveSpawnRuntime>();
        runtime.wave = 5;
        runtime.spawned = WAVES[4].count;
        runtime.accumulator = 0.0;
    }
    app.world_mut().run_system_once(spawn_wave).unwrap();
    assert!(!app.world().resource::<SpawnDirector>().boss_spawned[0]);
    app.world_mut().resource_mut::<GameSession>().elapsed = BOSSES[0].spawn_seconds;
    app.world_mut().run_system_once(spawn_wave).unwrap();
    assert!(app.world().resource::<SpawnDirector>().boss_spawned[0]);
    let mut bosses = app.world_mut().query::<&BossEnemy>();
    assert_eq!(bosses.iter(app.world()).count(), 1);
    let roster = app.world().resource::<Roster>();
    assert_eq!(
        (roster.horde(), roster.foes()),
        (MAX_REGULAR_ENEMIES, MAX_REGULAR_ENEMIES + 1)
    );
}

#[test]
fn a_full_field_keeps_the_next_arrivals_waiting() {
    let mut app = wave_test_app(1.0, 1);
    let room = app.world().resource::<Roster>().room();
    fill(&mut app, Rank::Special, room);
    {
        let mut runtime = app.world_mut().resource_mut::<WaveSpawnRuntime>();
        runtime.wave = 1;
        runtime.spawned = WAVES[0].count;
        runtime.accumulator = 0.0;
        runtime.backlog.push_back(SpawnBudget {
            spawn_x: 15.75,
            ..test_budget(0, false)
        });
    }
    app.world_mut().run_system_once(spawn_wave).unwrap();
    let runtime = app.world().resource::<WaveSpawnRuntime>();
    assert_eq!(runtime.backlog.len(), 1);
    assert_eq!(runtime.backlog[0].spawn_x, 15.75);
}

#[test]
fn a_brood_waits_for_room_and_then_shares_the_only_body() {
    let mut app = wave_test_app(1.0, 1);
    let room = app.world().resource::<Roster>().room();
    let filled = fill(&mut app, Rank::Special, room);
    app.world_mut()
        .run_system_once(|mut commands: Commands, mut field: Field| {
            enqueue_or_spawn_splitlings(&mut commands, &mut field, Vec3::new(3.0, 0.0, -2.0), 3);
        })
        .unwrap();
    let mut kinds = app.world_mut().query::<&EnemyArchetype>();
    assert_eq!(kinds.iter(app.world()).count(), 0, "all or nobody");
    app.world_mut()
        .run_system_once(move |mut commands: Commands, mut field: Field| {
            assert!(field.roster.dismiss(&mut commands, filled[0]));
        })
        .unwrap();
    app.world_mut()
        .run_system_once(|mut commands: Commands, mut field: Field| {
            drain_splitling_backlog(&mut commands, &mut field);
        })
        .unwrap();
    assert_eq!(app.world().resource::<Roster>().room(), 0);
    let mut young = app
        .world_mut()
        .query::<(&Enemy, &EnemyArchetype, &EnemyBreachDamage, &Name)>();
    let (enemy, kind, breach, name) = young.single(app.world()).unwrap();
    assert_eq!(kind.0, 1);
    assert_eq!((enemy.hp, enemy.max_hp, enemy.damage), (66.0, 66.0, 9.0));
    assert_eq!(breach.0, 12.0);
    assert_eq!(name.as_str(), "SPLITLING · MERGED x3");
}

#[test]
fn forged_bloodreaver_really_increases_armor_damage_and_inherited_lifesteal() {
    let mut app = projectile_test_app();
    let (build, mut vitals, effects) =
        super::super::market::purchased_attribute_equipment_for_test();
    vitals.health = vitals.max_health - 100.0;
    let before = vitals.health;
    app.insert_resource(build)
        .insert_resource(vitals)
        .insert_resource(effects)
        .init_resource::<super::super::crafting::CraftingState>()
        .add_plugins(super::super::bonds::BondsPlugin);
    assert!(super::super::crafting::craft_recipe(
        app.world_mut(),
        super::super::crafting::RecipeId::Bloodreaver
    ));
    app.update();
    let enemy = app
        .world_mut()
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
            EnemyArmor(8.0),
            Transform::default(),
        ))
        .id();
    app.world_mut().spawn((
        Projectile {
            velocity: Vec3::ZERO,
            damage: 100.0,
            radius: 0.3,
            remaining_hits: 0,
            lifetime: 1.0,
        },
        Transform::default(),
        DamageProfile::PHYSICAL_ATTACK,
    ));
    let mut rng = *app.world().resource::<RunRng>();
    let raw = 100.0
        * critical_multiplier(
            app.world().resource::<BondRuntime>(),
            false,
            DamageProfile::PHYSICAL_ATTACK,
            rng.unit(),
        );
    app.world_mut().run_system_once(projectile_hits).unwrap();
    let actual = 1000.0 - app.world().get::<Enemy>(enemy).unwrap().hp;
    assert!((actual - physical_damage_after_armor(raw, 2.0, false)).abs() < 0.001);
    assert!(actual > physical_damage_after_armor(raw, 5.0, false));
    assert!((app.world().resource::<HeroVitals>().health - before - actual * 0.10).abs() < 0.001);
}

#[test]
fn purchased_penetration_and_leech_change_real_armored_and_resistant_target_health() {
    for profile in [DamageProfile::PHYSICAL_ATTACK, DamageProfile::for_skill(3)] {
        let mut app = projectile_test_app();
        let (build, mut vitals, effects) =
            super::super::market::purchased_attribute_equipment_for_test();
        vitals.health = vitals.max_health - 100.0;
        let health_before = vitals.health;
        app.insert_resource(build)
            .insert_resource(vitals)
            .insert_resource(effects)
            .add_plugins(super::super::bonds::BondsPlugin);
        app.update();
        let enemy = app
            .world_mut()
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
                EnemyArmor(8.0),
                BossEnemy { index: 2 },
                Transform::default(),
            ))
            .id();
        app.world_mut().spawn((
            Projectile {
                velocity: Vec3::ZERO,
                damage: 100.0,
                radius: 0.3,
                remaining_hits: 0,
                lifetime: 1.0,
            },
            Transform::default(),
            profile,
        ));
        let mut rng = *app.world().resource::<RunRng>();
        let crit = critical_multiplier(
            app.world().resource::<BondRuntime>(),
            false,
            profile,
            rng.unit(),
        );
        let raw = 100.0 * crit;
        let resistance = super::super::bonds::boss_damage_multiplier_with_penetration(
            profile,
            BOSSES[2].modifiers,
            0.10,
        );
        let expected = if profile.element == DamageElement::Physical {
            physical_damage_after_armor(raw * resistance, 5.0, false)
        } else {
            raw * resistance
        };
        app.world_mut().run_system_once(projectile_hits).unwrap();
        let actual = 1000.0 - app.world().get::<Enemy>(enemy).unwrap().hp;
        assert!((actual - expected).abs() < 0.001, "{actual} != {expected}");
        assert!(
            (app.world().resource::<HeroVitals>().health - health_before - actual * 0.05).abs()
                < 0.001
        );
        let without_penetration = if profile.element == DamageElement::Physical {
            physical_damage_after_armor(raw * resistance, 8.0, false)
        } else {
            raw * super::super::bonds::boss_damage_multiplier(profile, BOSSES[2].modifiers)
        };
        assert!(
            actual > without_penetration,
            "equipped penetration must increase real health loss"
        );
    }
}

#[test]
fn expanded_bond_damage_distance_and_lifesteal_reach_actual_hp() {
    let mut app = projectile_test_app();
    app.add_plugins(super::super::bonds::BondsPlugin);
    for card in [
        super::super::BondCardId::JungleKnife,
        super::super::BondCardId::BloodFeast,
        super::super::BondCardId::ArcherTalent,
        super::super::BondCardId::WindFootwork,
        super::super::BondCardId::WindQuiver,
        super::super::BondCardId::WindAim,
    ] {
        app.world_mut()
            .resource_mut::<PlayerBuild>()
            .owned_bond_cards[card.index()] = true;
    }
    app.update();
    app.world_mut().resource_mut::<HeroVitals>().health = 100.;
    app.world_mut()
        .spawn((Hero, Transform::from_xyz(-12., 0., 0.)));
    let enemy = app
        .world_mut()
        .spawn((
            Enemy {
                hp: 1000.,
                max_hp: 1000.,
                speed: 0.,
                damage: 0.,
                xp: 0,
                wood: 0,
                gold: 0,
                kill_credit: 0,
                elite: false,
            },
            Transform::default(),
        ))
        .id();
    app.world_mut().spawn((
        Projectile {
            velocity: Vec3::ZERO,
            damage: 100.,
            radius: 0.3,
            remaining_hits: 0,
            lifetime: 1.,
        },
        Transform::default(),
        DamageProfile::PHYSICAL_ATTACK,
    ));
    let mut rng = *app.world().resource::<RunRng>();
    let crit = critical_multiplier(
        app.world().resource::<BondRuntime>(),
        false,
        DamageProfile::PHYSICAL_ATTACK,
        rng.unit(),
    );
    let expected = 100. * 1.1 * 1.3 * crit;
    app.world_mut().run_system_once(projectile_hits).unwrap();
    let actual = 1000. - app.world().get::<Enemy>(enemy).unwrap().hp;
    assert!(
        (actual - expected).abs() < 0.01,
        "actual {actual}, expected {expected}"
    );
    assert!((app.world().resource::<HeroVitals>().health - (100. + actual * 0.03)).abs() < 0.01);
}

#[test]
fn a_projectile_nobody_sees_hits_like_any_other() {
    let mut app = projectile_test_app();
    let enemy = app
        .world_mut()
        .spawn((
            Enemy {
                hp: 1_000.0,
                max_hp: 1_000.0,
                damage: 0.0,
                elite: false,
                ..test_enemy(1_000.0)
            },
            Transform::from_xyz(2.0, 0.0, 1.0),
        ))
        .id();
    let projectile = app
        .world_mut()
        .spawn((
            Transform::from_xyz(2.0, 0.0, 1.0),
            Projectile {
                velocity: Vec3::ZERO,
                damage: 37.0,
                radius: 0.3,
                remaining_hits: 0,
                lifetime: 1.0,
            },
            DamageProfile::new(DamageElement::Storm, DamageClass::Spell),
        ))
        .id();
    app.world_mut().run_system_once(projectile_hits).unwrap();
    assert_eq!(app.world().get::<Enemy>(enemy).unwrap().hp, 963.0);
    assert!(app.world().get::<Projectile>(projectile).is_none());
}

#[test]
fn landed_hits_report_kill_weight_and_survivors_to_hit_feedback() {
    let mut app = projectile_test_app();
    app.init_resource::<HitFeedback>();
    let spawn_enemy = |app: &mut App, hp: f32, elite: bool, x: f32| {
        app.world_mut()
            .spawn((
                Enemy {
                    hp,
                    max_hp: hp,
                    speed: 0.0,
                    damage: 0.0,
                    xp: 0,
                    wood: 0,
                    gold: 0,
                    kill_credit: 0,
                    elite,
                },
                Transform::from_xyz(x, 0.0, 0.0),
            ))
            .id()
    };
    let doomed_elite = spawn_enemy(&mut app, 10.0, true, 0.0);
    let survivor = spawn_enemy(&mut app, 1_000.0, false, 20.0);
    app.world_mut()
        .run_system_once(|mut commands: Commands| {
            for x in [0.0, 20.0] {
                commands.spawn((
                    Transform::from_xyz(x, 0.0, 0.0),
                    Projectile {
                        velocity: Vec3::ZERO,
                        damage: 50.0,
                        radius: 0.3,
                        remaining_hits: 0,
                        lifetime: 1.0,
                    },
                ));
            }
        })
        .expect("projectile fixture should run");
    app.world_mut()
        .run_system_once(projectile_hits)
        .expect("projectiles should resolve");

    let feedback = app.world().resource::<HitFeedback>();
    let find = |target| {
        *feedback
            .events()
            .iter()
            .find(|event| event.target == target)
            .expect("every landed hit is reported")
    };
    let kill = find(doomed_elite);
    assert!(kill.killed);
    assert_eq!(kill.weight, HitWeight::Elite);
    let hit = find(survivor);
    assert!(!hit.killed);
    assert_eq!(hit.weight, HitWeight::Normal);
}

#[test]
fn when_the_fight_is_over_nothing_flies_and_a_victory_fells_everybody() {
    for victory in [false, true] {
        let mut app = App::new();
        app.init_resource::<Roster>()
            .init_resource::<Fx>()
            .insert_resource(GameSession {
                finished: true,
                paused: true,
                victory,
                ..default()
            });
        let enemy = fill(&mut app, Rank::Special, 1)[0];
        app.world_mut()
            .entity_mut(enemy)
            .insert((test_enemy(10.0), BossEnemy { index: 4 }));
        let projectile = app
            .world_mut()
            .spawn(Projectile {
                velocity: Vec3::ZERO,
                damage: 1.0,
                radius: 0.1,
                remaining_hits: 0,
                lifetime: 5.0,
            })
            .id();
        app.world_mut()
            .run_system_once(clear_finished_field)
            .unwrap();
        assert!(app.world().get::<Projectile>(projectile).is_none());
        assert_eq!(app.world().get::<Enemy>(enemy).is_none(), victory);
        assert_eq!(app.world().get::<Corpse>(enemy).is_some(), victory);
    }
}

fn test_budget(archetype: usize, elite: bool) -> SpawnBudget {
    SpawnBudget {
        wave: WAVES[0],
        archetype,
        elite,
        hunted: false,
        affix: elite.then_some(EliteAffixKind::Frenzy),
        spawn_x: 16.0,
        spawn_z: 0.0,
        scale_jitter: 1.0,
        speed_jitter: 1.0,
    }
}

#[test]
fn storm_coil_selects_primary_then_two_nearest_targets_stably() {
    let primary = Entity::from_bits(10);
    let low_tie = Entity::from_bits(2);
    let high_tie = Entity::from_bits(3);
    let candidates = [
        (high_tie, Vec3::new(1.0, 0.0, 0.0)),
        (primary, Vec3::ZERO),
        (Entity::from_bits(4), Vec3::new(6.0, 0.0, 0.0)),
        (low_tie, Vec3::new(-1.0, 0.0, 0.0)),
    ];
    let targets = storm_coil_targets(primary, Vec3::ZERO, &candidates);
    assert_eq!(targets.len(), 3);
    assert_eq!(targets[0].0, primary);
    assert_eq!(targets[1].0, low_tie);
    assert_eq!(targets[2].0, high_tie);
}

#[test]
fn serrated_splash_uses_three_meter_radius_and_caps_at_six_neighbors() {
    let source = Entity::from_bits(20);
    let mut candidates = vec![(source, Vec3::ZERO)];
    for index in 1..=7 {
        candidates.push((
            Entity::from_bits(index),
            Vec3::new(index as f32 * 0.4, 0.0, 0.0),
        ));
    }
    candidates.push((Entity::from_bits(30), Vec3::new(3.01, 0.0, 0.0)));
    let targets = splash_targets(source, Vec3::ZERO, &candidates);
    assert_eq!(targets.len(), 6);
    assert_eq!(
        targets
            .iter()
            .map(|(entity, _)| entity.to_bits())
            .collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5, 6]
    );
}

#[test]
fn damage_resolution_reports_only_actual_hp_loss_for_blood_leech() {
    let mut enemy = test_enemy(100.0);
    let mut affix = EliteAffix::new(EliteAffixKind::Bulwark);
    affix.shield = 25.0;
    let resolution = apply_enemy_damage(&mut enemy, Some(&mut affix), 40.0, None);
    assert_eq!(resolution.outcome, DamageOutcome::Alive);
    assert!((resolution.hp_damage - 15.0).abs() < 0.001);

    enemy.hp = 10.0;
    let lethal = apply_enemy_damage(&mut enemy, None, 999.0, None);
    assert_eq!(lethal.outcome, DamageOutcome::Defeated);
    assert!((lethal.hp_damage - 10.0).abs() < 0.001);
}

#[test]
fn frost_mirror_uses_eighty_plus_half_effective_spell_power() {
    assert!((frost_mirror_damage(100.0) - 130.0).abs() < 0.001);
}

#[test]
fn elite_affix_rolls_are_deterministic_and_cover_all_eight_kinds() {
    for (index, expected) in [
        EliteAffixKind::Frenzy,
        EliteAffixKind::Bulwark,
        EliteAffixKind::Volatile,
        EliteAffixKind::Regeneration,
        EliteAffixKind::Commander,
        EliteAffixKind::YellowSign,
        EliteAffixKind::Brood,
        EliteAffixKind::Siege,
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(elite_affix_from_roll((index as u32) * (1 << 29)), expected);
    }

    let mut first = RunRng::default();
    let mut second = RunRng::default();
    let first_sequence: Vec<_> = (0..24)
        .map(|_| elite_affix_from_roll(first.next_u32()))
        .collect();
    let second_sequence: Vec<_> = (0..24)
        .map(|_| elite_affix_from_roll(second.next_u32()))
        .collect();
    assert_eq!(first_sequence, second_sequence);
}

#[cfg(any(debug_assertions, feature = "dev-tools"))]
#[test]
fn debug_dispatch_spawns_every_runtime_enemy_affix_and_boss_component_set() {
    use super::debug_tools::{
        DEBUG_BOSS_COUNT, DEBUG_ELITE_AFFIX_COUNT, DEBUG_ENEMY_COUNT, DebugSpawnRequest,
        spawn_debug_request,
    };

    let mut app = wave_test_app(0.0, 1);
    app.world_mut()
        .run_system_once(|mut commands: Commands, mut field: Field| {
            for archetype in 0..DEBUG_ENEMY_COUNT {
                spawn_debug_request(
                    &mut commands,
                    &mut field,
                    DebugSpawnRequest::Enemy {
                        archetype,
                        elite_affix: None,
                    },
                    1,
                );
            }
            for elite_affix in 0..DEBUG_ELITE_AFFIX_COUNT {
                spawn_debug_request(
                    &mut commands,
                    &mut field,
                    DebugSpawnRequest::Enemy {
                        archetype: 7,
                        elite_affix: Some(elite_affix),
                    },
                    1,
                );
            }
            for index in 0..DEBUG_BOSS_COUNT {
                spawn_debug_request(
                    &mut commands,
                    &mut field,
                    DebugSpawnRequest::Boss { index },
                    1,
                );
            }
        })
        .unwrap();
    let world = app.world_mut();

    let mut regular_query = world.query_filtered::<(
        Entity,
        &Enemy,
        &EnemyArchetype,
        &EnemyArmor,
        &EnemyBreachDamage,
        Option<&EliteAffix>,
        &Figure,
    ), Without<BossEnemy>>();
    let regular: Vec<_> = regular_query.iter(world).collect();
    assert_eq!(regular.len(), DEBUG_ENEMY_COUNT + DEBUG_ELITE_AFFIX_COUNT);
    for (archetype, definition) in ENEMIES.iter().enumerate() {
        let (entity, _, _, armor, breach, _, _) = regular
            .iter()
            .copied()
            .find(|(_, enemy, kind, _, _, affix, _)| {
                !enemy.elite && affix.is_none() && usize::from(kind.0) == archetype
            })
            .expect("every normal archetype should use the runtime bundle");
        assert_eq!(armor.0, definition.armor);
        assert!(breach.0 > 0.0);
        assert_eq!(
            world.get::<Burrowed>(entity).is_some(),
            definition.behavior == EnemyBehavior::BurrowAmbush
        );
    }

    let expected_affixes = [
        EliteAffixKind::Frenzy,
        EliteAffixKind::Bulwark,
        EliteAffixKind::Volatile,
        EliteAffixKind::Regeneration,
        EliteAffixKind::Commander,
        EliteAffixKind::YellowSign,
        EliteAffixKind::Brood,
        EliteAffixKind::Siege,
    ];
    for expected in expected_affixes {
        assert!(regular.iter().any(|(_, enemy, kind, _, _, affix, _)| {
            enemy.elite
                && kind.0
                    == if expected == EliteAffixKind::Brood {
                        9
                    } else {
                        7
                    }
                && affix.is_some_and(|affix| affix.kind == expected)
        }));
    }
    drop(regular);

    let mut boss_query =
        world.query::<(&BossEnemy, &Enemy, &EnemyArmor, &EnemyBreachDamage, &Figure)>();
    let bosses: Vec<_> = boss_query.iter(world).collect();
    assert_eq!(bosses.len(), DEBUG_BOSS_COUNT);
    let expected = [
        (8_000.0, 0.85, 14.0),
        (28_000.0, 0.62, 20.0),
        (70_000.0, 0.92, 28.0),
        (160_000.0, 1.18, 38.0),
        (420_000.0, 0.78, 55.0),
    ];
    for (index, (hp, speed, damage)) in expected.into_iter().enumerate() {
        assert!(bosses.iter().any(|(boss, enemy, armor, breach, _)| {
            usize::from(boss.index) == index
                && enemy.elite
                && (enemy.hp, enemy.max_hp, enemy.speed, enemy.damage) == (hp, hp, speed, damage)
                && armor.0 == 0.0
                && breach.0 == damage
        }));
    }
}

#[test]
fn frenzy_and_commander_multipliers_do_not_stack_accidentally() {
    assert_eq!(
        elite_action_speed_multiplier(Some(EliteAffixKind::Frenzy)),
        1.35
    );
    assert_eq!(elite_action_speed_multiplier(None), 1.0);
    let state = CommanderAuraState {
        base_max_hp: 100.0,
        active: true,
    };
    assert_eq!(commander_aura_multiplier(Some(&state)), 1.2);
    assert!(within_commander_aura(
        Vec3::ZERO,
        Vec3::new(COMMANDER_AURA_RADIUS, 12.0, 0.0)
    ));
    assert!(!within_commander_aura(
        Vec3::ZERO,
        Vec3::new(COMMANDER_AURA_RADIUS + 0.01, 0.0, 0.0)
    ));
}

#[test]
fn bulwark_refreshes_at_eight_seconds_and_absorbs_damage_first() {
    let mut enemy = test_enemy(100.0);
    let mut affix = EliteAffix::new(EliteAffixKind::Bulwark);
    assert!(!refresh_bulwark_shield(&enemy, &mut affix, 7.999));
    assert!(refresh_bulwark_shield(&enemy, &mut affix, 0.002));
    assert!((affix.shield - 25.0).abs() < 0.001);

    assert_eq!(
        apply_enemy_damage(&mut enemy, Some(&mut affix), 20.0, None).outcome,
        DamageOutcome::Alive
    );
    assert_eq!(enemy.hp, 100.0);
    assert!((affix.shield - 5.0).abs() < 0.001);
    assert_eq!(
        apply_enemy_damage(&mut enemy, Some(&mut affix), 12.0, None).outcome,
        DamageOutcome::Alive
    );
    assert_eq!(enemy.hp, 93.0);
    assert_eq!(affix.shield, 0.0);
}

#[test]
fn regeneration_prevents_only_the_first_lethal_hit() {
    let mut enemy = test_enemy(10.0);
    let mut affix = EliteAffix::new(EliteAffixKind::Regeneration);
    assert_eq!(
        apply_enemy_damage(&mut enemy, Some(&mut affix), 20.0, None).outcome,
        DamageOutcome::Regenerated
    );
    assert!((enemy.hp - 35.0).abs() < 0.001);
    assert!(affix.regenerated);
    assert_eq!(
        apply_enemy_damage(&mut enemy, Some(&mut affix), 40.0, None).outcome,
        DamageOutcome::Defeated
    );
}

#[test]
fn volatile_enters_one_warning_state_before_settlement() {
    let mut enemy = test_enemy(10.0);
    let mut affix = EliteAffix::new(EliteAffixKind::Volatile);
    assert_eq!(
        apply_enemy_damage(&mut enemy, Some(&mut affix), 20.0, None).outcome,
        DamageOutcome::VolatileStarted
    );
    assert_eq!(affix.volatile_remaining, VOLATILE_WARNING_SECONDS);
    assert!(enemy.hp > 0.0);
    assert_eq!(
        apply_enemy_damage(&mut enemy, Some(&mut affix), 999.0, None).outcome,
        DamageOutcome::Pending
    );
    assert_eq!(affix.volatile_remaining, VOLATILE_WARNING_SECONDS);
}

#[test]
fn damage_meter_records_mitigated_non_overkill_damage_at_the_entry_point() {
    let mut enemy = test_enemy(10.0);
    let mut meter = DamageMeter::default();
    assert_eq!(
        apply_enemy_damage(&mut enemy, None, 999.0, Some(&mut meter)).outcome,
        DamageOutcome::Defeated
    );
    assert!((meter.recent_dps() - 1.0).abs() < 0.001);

    let mut shielded = test_enemy(100.0);
    let mut affix = EliteAffix::new(EliteAffixKind::Bulwark);
    affix.shield = 25.0;
    assert_eq!(
        apply_enemy_damage(&mut shielded, Some(&mut affix), 20.0, Some(&mut meter),).outcome,
        DamageOutcome::Alive
    );
    assert!((meter.recent_dps() - 3.0).abs() < 0.001);
}

#[test]
fn command_insight_multiplier_is_consumed_by_enemy_xp_rewards() {
    assert_eq!(xp_with_efficiency(10, 1.0), 10);
    assert_eq!(xp_with_efficiency(10, 1.1), 11);
    assert_eq!(xp_with_efficiency(15, 1.1), 17);
}

#[test]
fn backlog_wait_and_next_slot_boundaries_are_exact() {
    assert!(!backlog_merge_ready(7.999));
    assert!(backlog_merge_ready(8.0));
    assert_eq!(
        backlog_spawn_decision(1, MAX_REGULAR_ENEMIES - 1, false),
        BacklogSpawnDecision::Individuals(1)
    );
    assert_eq!(
        backlog_spawn_decision(3, MAX_REGULAR_ENEMIES, false),
        BacklogSpawnDecision::Hold
    );
    assert_eq!(
        backlog_spawn_decision(3, MAX_REGULAR_ENEMIES, true),
        BacklogSpawnDecision::Hold
    );
    assert_eq!(
        backlog_spawn_decision(3, MAX_REGULAR_ENEMIES - 1, true),
        BacklogSpawnDecision::Merged
    );
}

#[test]
fn merged_spawn_preserves_total_health_breach_and_rewards() {
    let budgets = [test_budget(0, false), test_budget(1, true)];
    let total = spawn_budget_totals(&budgets);
    let first = ENEMIES[0];
    let second = ENEMIES[1];
    let expected_hp = first.hp * WAVES[0].hp_multiplier + second.hp * WAVES[0].hp_multiplier * 6.0;
    let expected_breach = first.breach_damage as f32 * WAVES[0].damage_multiplier
        + second.breach_damage as f32 * WAVES[0].damage_multiplier * 1.8;
    assert!((total.hp - expected_hp).abs() < 0.001);
    assert!((total.breach_damage - expected_breach).abs() < 0.001);
    assert_eq!(total.xp, u32::from(first.xp) + u32::from(second.xp) * 8);
    assert_eq!(
        total.gold,
        u32::from(first.gold_bounty) + u32::from(second.gold_bounty) * 8
    );
    assert_eq!(total.wood, 16);
}

#[test]
fn every_enemy_has_a_figure_of_its_own_and_can_reach_the_hero_and_the_wall() {
    let mut names: Vec<_> = ENEMIES.iter().map(|enemy| enemy.look).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), ENEMIES.len());
    for enemy in &ENEMIES {
        let look = cast::look(enemy.look);
        let body = look.tall * look.broad;
        assert!(
            enemy.reach > body + 0.45,
            "{} stops {body} m before the hero and reaches {} m",
            enemy.id,
            enemy.reach
        );
        assert!(enemy.period >= 0.5, "{} is not a blur", enemy.id);
    }
}

#[test]
fn armor_and_shell_guard_reduction_follow_the_spec() {
    assert!((physical_damage_after_armor(100.0, 0.0, false) - 100.0).abs() < 0.0001);
    assert!((physical_damage_after_armor(100.0, 8.0, false) - 71.42857).abs() < 0.001);
    assert!((physical_damage_after_armor(100.0, 8.0, true) - 42.85714).abs() < 0.001);
    assert!((physical_damage_after_armor(100.0, -5.0, false) - 100.0).abs() < 0.0001);
}

#[test]
fn targeting_keeps_archive_boss_rusher_gate_order() {
    assert_eq!(target_priority(true, false, false, None), 0);
    assert_eq!(target_priority(false, true, false, None), 1);
    assert_eq!(target_priority(false, false, true, None), 2);
    assert_eq!(target_priority(false, false, false, Some(4)), 3);
    assert_eq!(target_priority(false, false, false, Some(0)), 4);
}

#[test]
fn null_eye_reduces_ultimate_recovery_by_fifteen_percent() {
    assert_eq!(ultimate_recovery_rate(false), 1.0);
    assert_eq!(ultimate_recovery_rate(true), 0.85);
    assert_eq!(chanter_speed_multiplier(false), 1.0);
    assert_eq!(chanter_speed_multiplier(true), 1.2);
}

#[test]
fn deaths_consume_only_lives_and_escalate_revive_time() {
    let mut session = GameSession::default();
    let mut vitals = HeroVitals::default();
    let mut market_effects = MarketEffects::default();
    let mut bond_runtime = BondRuntime::default();
    let mut dodge = DodgeState::default();
    let mut intent = MoveIntent(Vec2::ONE);

    vitals.health = 0.0;
    begin_hero_death(
        &mut session,
        &mut vitals,
        &mut market_effects,
        &mut bond_runtime,
        &mut dodge,
        &mut intent,
    );
    assert_eq!(session.core_hp, 1000.0);
    assert!(!vitals.alive);
    assert_eq!(vitals.deaths, 1);
    assert_eq!(vitals.revive_remaining, 8.0);

    begin_hero_death(
        &mut session,
        &mut vitals,
        &mut market_effects,
        &mut bond_runtime,
        &mut dodge,
        &mut intent,
    );
    assert_eq!(session.core_hp, 1000.0);

    vitals.alive = true;
    vitals.health = 0.0;
    begin_hero_death(
        &mut session,
        &mut vitals,
        &mut market_effects,
        &mut bond_runtime,
        &mut dodge,
        &mut intent,
    );
    assert_eq!(session.core_hp, 1000.0);
    assert_eq!(vitals.revive_remaining, 11.0);
    assert_eq!(vitals.lives_remaining(), 1);
    assert!(!session.finished);
    vitals.alive = true;
    vitals.health = 0.0;
    begin_hero_death(
        &mut session,
        &mut vitals,
        &mut market_effects,
        &mut bond_runtime,
        &mut dodge,
        &mut intent,
    );
    assert_eq!(vitals.lives_remaining(), 0);
    assert_eq!(vitals.revive_remaining, 0.0);
    assert_eq!(session.core_hp, 1000.0);
    assert!(session.finished && session.paused && !session.victory);
}

#[test]
fn revival_seed_prevents_death_without_charging_the_gate() {
    let mut session = GameSession::default();
    let original_gate = session.core_hp;
    let mut vitals = HeroVitals {
        health: 0.0,
        ..default()
    };
    let expected_health = vitals.max_health * 0.35;
    let mut market_effects = MarketEffects::with_revival_seed_for_test();
    let mut bond_runtime = BondRuntime::default();
    let mut dodge = DodgeState::default();
    let mut intent = MoveIntent(Vec2::ONE);

    begin_hero_death(
        &mut session,
        &mut vitals,
        &mut market_effects,
        &mut bond_runtime,
        &mut dodge,
        &mut intent,
    );

    assert_eq!(session.core_hp, original_gate);
    assert!(vitals.alive);
    assert_eq!(vitals.deaths, 0);
    assert!((vitals.health - expected_health).abs() < 0.001);
}

#[test]
fn stone_warden_guard_only_applies_near_the_gate() {
    let stone = HeroVitals::for_hero(HeroKind::StoneWarden, 1);
    assert_eq!(
        hero_guard_damage_multiplier(&stone, Vec3::ZERO, Vec3::new(7.9, 0.0, 0.0), None),
        0.85
    );
    assert_eq!(
        hero_guard_damage_multiplier(&stone, Vec3::ZERO, Vec3::new(8.1, 0.0, 0.0), None),
        1.0
    );
    let storm = HeroVitals::default();
    assert_eq!(
        hero_guard_damage_multiplier(&storm, Vec3::ZERO, Vec3::ZERO, None),
        1.0
    );
}
#[test]
fn absorbed_stone_guard_survives_recruitment_without_double_stacking() {
    let mut fusion = super::super::HeroFusion::default();
    fusion.record_absorbed(HeroKind::StoneWarden);
    let storm = HeroVitals::for_hero(HeroKind::StormSavant, 1);
    assert_eq!(
        hero_guard_damage_multiplier(&storm, Vec3::ZERO, Vec3::new(7.9, 0.0, 0.0), Some(&fusion)),
        0.85
    );
    assert_eq!(
        hero_guard_damage_multiplier(&storm, Vec3::ZERO, Vec3::new(8.1, 0.0, 0.0), Some(&fusion)),
        1.0
    );
    let stone = HeroVitals::for_hero(HeroKind::StoneWarden, 1);
    assert_eq!(
        hero_guard_damage_multiplier(&stone, Vec3::ZERO, Vec3::ZERO, Some(&fusion)),
        0.85
    );
}
fn fusion_reach_app(kind: HeroKind, distance: f32) -> App {
    let mut app = projectile_test_app();
    app.init_resource::<AttackClock>()
        .init_resource::<AttackVolleyRuntime>()
        .init_resource::<BasicAttackCounter>()
        .add_plugins(super::super::hero_fusion::HeroFusionPlugin);
    app.world_mut().resource_mut::<HeroVitals>().kind = HeroKind::StoneWarden;
    let mut build = app.world_mut().resource_mut::<PlayerBuild>();
    build.attacks_per_second = 2.0;
    build.attack_range = 8.0;
    build.multishot = 1;
    app.world_mut()
        .resource_mut::<super::super::hero_fusion::HeroFusion>()
        .record_absorbed(kind);
    app.world_mut().spawn((Hero, Transform::default()));
    app.world_mut()
        .spawn((test_enemy(10000.0), Transform::from_xyz(distance, 0.0, 0.0)));
    app
}

fn fusion_reach_step(app: &mut App, seconds: f32) {
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs_f32(seconds));
    app.world_mut().run_system_once(auto_attack).unwrap();
    // Execute the production fusion emitter; auto_attack is not installed
    // in this fixture, so this does not create another clock opportunity.
    app.update();
}

#[test]
fn inherited_ranged_weapon_reaches_beyond_melee_host_without_native_hits() {
    for kind in [HeroKind::EmberRanger, HeroKind::StormSavant] {
        let mut app = fusion_reach_app(kind, 5.0);
        for _ in 0..16 {
            fusion_reach_step(&mut app, 0.5);
        }
        assert_eq!(
            app.world()
                .resource::<super::super::hero_fusion::HeroFusion>()
                .echoes_emitted,
            4,
            "{kind:?}"
        );
        assert_eq!(app.world().resource::<BasicAttackCounter>().0, 0);
        assert_eq!(
            app.world()
                .resource::<AttackVolleyRuntime>()
                .resolved_this_frame,
            0
        );
        assert_eq!(
            app.world_mut()
                .query::<&PendingSwing>()
                .iter(app.world())
                .count(),
            0
        );
        assert_eq!(
            app.world_mut()
                .query::<&super::super::hero_fusion::FusionAttack>()
                .iter(app.world())
                .count(),
            4
        );
        let projectile = app
            .world_mut()
            .query_filtered::<Entity, With<super::super::hero_fusion::FusionAttack>>()
            .iter(app.world())
            .next()
            .unwrap();
        let target = app
            .world_mut()
            .query_filtered::<Entity, With<Enemy>>()
            .single(app.world())
            .unwrap();
        app.world_mut()
            .get_mut::<Transform>(projectile)
            .unwrap()
            .translation = Vec3::new(5.0, 0.0, 0.0);
        app.world_mut().run_system_once(projectile_hits).unwrap();
        assert!(
            app.world().get::<Enemy>(target).unwrap().hp < 10000.0,
            "legacy contact must deal resolved damage"
        );
        assert_eq!(app.world().resource::<BasicAttackCounter>().0, 0);
    }
}

#[test]
fn inherited_fallback_preserves_four_slot_cadence_at_normal_and_32x_deltas() {
    for (delta, frames) in [(1.0 / 60.0, 480), (32.0 / 60.0, 15)] {
        let mut app = fusion_reach_app(HeroKind::EmberRanger, 5.0);
        for _ in 0..frames {
            fusion_reach_step(&mut app, delta);
        }
        assert_eq!(
            app.world()
                .resource::<super::super::hero_fusion::HeroFusion>()
                .echoes_emitted,
            4
        );
        assert_eq!(app.world().resource::<BasicAttackCounter>().0, 0);
    }
}

#[test]
fn unreachable_legacy_slots_do_not_bank_or_fire_outside_reach() {
    let mut app = fusion_reach_app(HeroKind::StormSavant, 9.0);
    for _ in 0..16 {
        fusion_reach_step(&mut app, 0.5);
    }
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        0
    );
    let target = app
        .world_mut()
        .query_filtered::<Entity, With<Enemy>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .get_mut::<Transform>(target)
        .unwrap()
        .translation
        .x = 5.0;
    for _ in 0..3 {
        fusion_reach_step(&mut app, 0.5);
    }
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        0
    );
    fusion_reach_step(&mut app, 0.5);
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        1
    );
}

#[test]
fn native_reach_keeps_single_legacy_per_four_hits_without_extra_fallback() {
    let mut app = fusion_reach_app(HeroKind::EmberRanger, 1.0);
    for _ in 0..16 {
        fusion_reach_step(&mut app, 0.5);
    }
    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 16);
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        4
    );
}

#[test]
fn inherited_fallback_defers_large_step_without_native_backlog_or_double_slots() {
    let mut app = fusion_reach_app(HeroKind::EmberRanger, 5.0);
    fusion_reach_step(&mut app, 10.0); // 20 eligible slots, eight-slot work budget.
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        2
    );
    assert_eq!(app.world().resource::<AttackVolleyRuntime>().pending, 0);
    // Return into native reach while draining old fallback opportunities.
    let target = app
        .world_mut()
        .query_filtered::<Entity, With<Enemy>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .get_mut::<Transform>(target)
        .unwrap()
        .translation
        .x = 1.0;
    fusion_reach_step(&mut app, 0.0);
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        4
    );
    fusion_reach_step(&mut app, 0.0);
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        5
    );
    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 0);
    fusion_reach_step(&mut app, 0.0);
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        5
    );
    for _ in 0..4 {
        fusion_reach_step(&mut app, 0.5);
    }
    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 4);
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        6
    );
}

#[test]
fn inherited_deferred_slots_clear_when_no_legacy_target_is_reachable() {
    let mut app = fusion_reach_app(HeroKind::EmberRanger, 5.0);
    fusion_reach_step(&mut app, 10.0);
    let target = app
        .world_mut()
        .query_filtered::<Entity, With<Enemy>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .get_mut::<Transform>(target)
        .unwrap()
        .translation
        .x = 9.0;
    fusion_reach_step(&mut app, 0.0);
    app.world_mut()
        .get_mut::<Transform>(target)
        .unwrap()
        .translation
        .x = 5.0;
    fusion_reach_step(&mut app, 0.0);
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        2
    );
    for _ in 0..4 {
        fusion_reach_step(&mut app, 0.5);
    }
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        3
    );
}

#[test]
fn inherited_deferred_slots_clear_on_death_and_finish_but_pause_preserves_them() {
    for finish in [false, true] {
        let mut app = fusion_reach_app(HeroKind::EmberRanger, 5.0);
        fusion_reach_step(&mut app, 10.0);
        if finish {
            app.world_mut().resource_mut::<GameSession>().finished = true;
        } else {
            app.world_mut().resource_mut::<HeroVitals>().alive = false;
        }
        fusion_reach_step(&mut app, 0.0);
        app.world_mut().resource_mut::<GameSession>().finished = false;
        app.world_mut().resource_mut::<HeroVitals>().alive = true;
        fusion_reach_step(&mut app, 0.0);
        assert_eq!(
            app.world()
                .resource::<super::super::hero_fusion::HeroFusion>()
                .echoes_emitted,
            2
        );
    }
    let mut app = fusion_reach_app(HeroKind::EmberRanger, 5.0);
    fusion_reach_step(&mut app, 10.0);
    app.world_mut().resource_mut::<GameSession>().paused = true;
    fusion_reach_step(&mut app, 0.0);
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        2
    );
    app.world_mut().resource_mut::<GameSession>().paused = false;
    fusion_reach_step(&mut app, 0.0);
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        4
    );
}
#[test]
fn inherited_backlog_waits_for_native_budget_and_drains_exactly_once() {
    let mut app = fusion_reach_app(HeroKind::EmberRanger, 5.0);
    fusion_reach_step(&mut app, 10.0); // 20 slots: eight resolved, twelve deferred.
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        2
    );
    let target = app
        .world_mut()
        .query_filtered::<Entity, With<Enemy>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .get_mut::<Transform>(target)
        .unwrap()
        .translation
        .x = 1.0;
    fusion_reach_step(&mut app, 8.0); // 16 native slots: eight resolved, eight deferred.
    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 8);
    assert_eq!(app.world().resource::<AttackVolleyRuntime>().pending, 8);
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        4
    );
    fusion_reach_step(&mut app, 0.0); // Native backlog consumes the entire shared budget.
    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 16);
    assert_eq!(app.world().resource::<AttackVolleyRuntime>().pending, 0);
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        6
    );
    fusion_reach_step(&mut app, 0.0); // Eight legacy-only opportunities now have room.
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        8
    );
    fusion_reach_step(&mut app, 0.0); // Last four old opportunities; no new native hit.
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        9
    );
    fusion_reach_step(&mut app, 0.0);
    assert_eq!(
        app.world()
            .resource::<super::super::hero_fusion::HeroFusion>()
            .echoes_emitted,
        9
    );
    assert_eq!(app.world().resource::<BasicAttackCounter>().0, 16);
    assert_eq!(
        app.world_mut()
            .query::<&super::super::hero_fusion::FusionAttack>()
            .iter(app.world())
            .count(),
        9
    );
}
include!("ranged_release_tests.rs");
include!("arrow_classification_tests.rs");
