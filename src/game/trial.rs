use super::combat::{ARRIVALS, CombatSet};
use super::content::ENEMIES;
use super::encounters::EncounterState;
use super::figures::cast;
use super::roster::{Field, Rank};
use super::{
    ChallengeKind, CommandGrowth, Enemy, GameSession, GoldChallengeState, HeroVitals, PlayerBuild,
    TrialButton, TrialEnemy, TrialState,
};
use bevy::prelude::*;

pub struct TrialPlugin;

impl Plugin for TrialPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (challenge_input, update_challenges)
                .chain()
                .after(super::progression::ProgressionSet)
                .before(CombatSet),
        );
    }
}

pub(crate) const TOWER_FLOOR_COUNT: usize = 24;
const TOWER_HP: [f32; TOWER_FLOOR_COUNT] = [
    1_200.0,
    1_900.0,
    2_800.0,
    4_400.0,
    8_400.0,
    9_400.0,
    13_000.0,
    18_000.0,
    25_000.0,
    43_000.0,
    48_000.0,
    64_000.0,
    86_000.0,
    120_000.0,
    216_000.0,
    300_000.0,
    420_000.0,
    580_000.0,
    800_000.0,
    1_100_000.0,
    1_500_000.0,
    2_000_000.0,
    2_800_000.0,
    3_800_000.0,
];
/// Every floor shares one unlock time; floors gate each other through HP.
pub(crate) const TOWER_UNLOCK_AT: f32 = 18.0;
const TOWER_REWARD: [u32; TOWER_FLOOR_COUNT] = [
    50, 50, 55, 60, 65, 70, 75, 80, 85, 90, 100, 105, 110, 120, 125, 130, 135, 140, 145, 150, 150,
    150, 150, 150,
];
pub(crate) const GOLD_LEVEL_COUNT: usize = 15;
// A current N1 run visibly spawns ten gold targets and resets the button to
// 59 seconds. Start the cooldown with the challenge so the cadence is sixty
// seconds start-to-start, rather than 20 seconds plus another 60 seconds.
pub(crate) const GOLD_TARGET_COUNT: u8 = 10;
pub(crate) const GOLD_UNLOCK_AT: f32 = 60.0;
pub(crate) const TOWER_DURATION: f32 = 25.0;
pub(crate) const GOLD_DURATION: f32 = 20.0;
pub(crate) const TOWER_COOLDOWN: f32 = 8.0;
pub(crate) const GOLD_COOLDOWN: f32 = 60.0;

#[allow(clippy::too_many_arguments)]
fn challenge_input(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    session: Res<GameSession>,
    taps: Query<(&super::kit::Tap, &TrialButton)>,
    mut field: Field,
    mut tower: ResMut<TrialState>,
    mut gold: ResMut<GoldChallengeState>,
    encounters: Res<EncounterState>,
) {
    if session.finished || session.paused || session.save_active {
        return;
    }

    // One press starts a series: the next challenge follows as long as the last one was won.
    // Another press ends it with the challenge that is going on.
    let asked = |key: KeyCode, kind: ChallengeKind| {
        keyboard.just_pressed(key) || taps.iter().any(|(tap, button)| tap.0 && button.0 == kind)
    };
    if asked(KeyCode::KeyQ, ChallengeKind::Tower) && session.elapsed >= TOWER_UNLOCK_AT {
        tower.series = !tower.series;
    }
    if asked(KeyCode::KeyR, ChallengeKind::Gold) && session.elapsed >= GOLD_UNLOCK_AT {
        gold.series = !gold.series;
    }
    if tower.series {
        start_tower(&mut commands, &mut field, &session, &mut tower);
    }
    if gold.series {
        start_gold(&mut commands, &mut field, &session, &encounters, &mut gold);
    }
}

fn start_tower(
    commands: &mut Commands,
    field: &mut Field,
    session: &GameSession,
    state: &mut TrialState,
) {
    if !can_start_tower(session, state) {
        return;
    }
    let index = state.level as usize;
    let Some(entity) = spawn_challenge(
        commands,
        field,
        ChallengeKind::Tower,
        state.level + 1,
        TOWER_HP[index],
        TOWER_REWARD[index],
        Vec3::new(ARRIVALS.0, 0.0, -2.4),
    ) else {
        return;
    };
    state.entity = Some(entity);
    state.active = true;
    state.remaining = TOWER_DURATION;
}

fn start_gold(
    commands: &mut Commands,
    field: &mut Field,
    session: &GameSession,
    encounters: &EncounterState,
    state: &mut GoldChallengeState,
) {
    if !can_start_gold(session, state) {
        return;
    }
    // Treasure Map: richer targets that take longer to break.
    let total_hp = gold_hp(state.level) * encounters.gold_challenge_health_multiplier();
    let hp_per_target = total_hp / f32::from(GOLD_TARGET_COUNT);
    let specs: Vec<_> = (0..GOLD_TARGET_COUNT)
        .map(|slot| {
            let row = slot / 4;
            let column = slot % 4;
            Vec3::new(
                ARRIVALS.0 + f32::from(row) * 1.1,
                0.0,
                1.0 + f32::from(column) * 0.95,
            )
        })
        .collect();
    let Some(entities) = spawn_challenge_group(
        commands,
        field,
        ChallengeKind::Gold,
        state.level + 1,
        hp_per_target,
        encounters.gold_challenge_reward(gold_total_reward(state.level)),
        &specs,
    ) else {
        return;
    };
    state.entity = entities.first().copied();
    state.active = true;
    state.remaining = GOLD_DURATION;
    state.cooldown = GOLD_COOLDOWN;
    state.remaining_targets = GOLD_TARGET_COUNT;
}

/// What the next floor of the tower would give: a lasting growth, and wood.
pub(crate) fn tower_prize(state: &TrialState) -> (CommandGrowth, u32) {
    let floor = usize::from(state.level).min(TOWER_FLOOR_COUNT - 1);
    (
        CommandGrowth::from_point(state.command_points),
        TOWER_REWARD[floor],
    )
}

/// The gold that the next level of the gold trial would give.
pub(crate) fn gold_prize(state: &GoldChallengeState, encounters: &EncounterState) -> u32 {
    encounters.gold_challenge_reward(gold_total_reward(state.level))
}

fn can_start_tower(session: &GameSession, state: &TrialState) -> bool {
    let index = state.level as usize;
    !state.active
        && state.cooldown <= 0.0
        && index < TOWER_FLOOR_COUNT
        && session.elapsed >= TOWER_UNLOCK_AT
}

fn can_start_gold(session: &GameSession, state: &GoldChallengeState) -> bool {
    !state.active
        && state.cooldown <= 0.0
        && (state.level as usize) < GOLD_LEVEL_COUNT
        && session.elapsed >= GOLD_UNLOCK_AT
}

fn gold_hp(level: u8) -> f32 {
    1_200.0 * 1.55_f32.powi(level as i32)
}

fn gold_reward(level: u8) -> u32 {
    // Interpolate the observed Lv1 baseline to the Lv15 sample (630 gold per
    // target) while keeping every intermediate level deterministic.
    100 + 530 * u32::from(level) / 14
}

fn gold_total_reward(level: u8) -> u32 {
    gold_reward(level).saturating_mul(u32::from(GOLD_TARGET_COUNT))
}

fn spawn_challenge(
    commands: &mut Commands,
    field: &mut Field,
    kind: ChallengeKind,
    level: u8,
    hp: f32,
    reward: u32,
    position: Vec3,
) -> Option<Entity> {
    spawn_challenge_group(commands, field, kind, level, hp, reward, &[position])
        .and_then(|entities| entities.into_iter().next())
}

#[allow(clippy::too_many_arguments)]
fn spawn_challenge_group(
    commands: &mut Commands,
    field: &mut Field,
    kind: ChallengeKind,
    level: u8,
    hp: f32,
    reward: u32,
    places: &[Vec3],
) -> Option<Vec<Entity>> {
    let (look, size, speed, damage) = match kind {
        ChallengeKind::Tower => ("dread_veil", 0.72, 2.65, 10.0 + f32::from(level) * 2.0),
        ChallengeKind::Gold => (ENEMIES[4].look, 0.8, 3.05, 3.0 + f32::from(level) * 0.65),
    };
    let look = cast::look(look);
    let bodies: Vec<_> = places.iter().map(|at| (look, size, *at)).collect();
    let entities = field.roster.admit(commands, Rank::Special, &bodies)?;
    for (slot, entity) in entities.iter().enumerate() {
        commands.entity(*entity).insert((
            Name::new(challenge_name(kind, level, slot as u8)),
            Enemy {
                hp,
                max_hp: hp,
                speed,
                damage,
                xp: 0,
                wood: 0,
                gold: 0,
                kill_credit: 0,
                elite: kind == ChallengeKind::Tower,
            },
            TrialEnemy {
                level,
                reward,
                kind,
            },
        ));
    }
    Some(entities)
}

fn challenge_name(kind: ChallengeKind, level: u8, slot: u8) -> String {
    match kind {
        ChallengeKind::Tower => format!("TOWER CHALLENGER · FLOOR {level}"),
        ChallengeKind::Gold => format!("GOLDEN ECHO · {}/{}", slot + 1, GOLD_TARGET_COUNT),
    }
}

fn update_challenges(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    challenges: Query<(Entity, &TrialEnemy)>,
    mut tower: ResMut<TrialState>,
    mut gold: ResMut<GoldChallengeState>,
    mut field: Field,
) {
    if session.finished {
        if tower.active || gold.active {
            for (entity, _) in &challenges {
                field.roster.dismiss(&mut commands, entity);
            }
            (tower.active, tower.series, tower.entity) = (false, false, None);
            (gold.active, gold.series, gold.entity) = (false, false, None);
        }
        return;
    }
    if session.paused {
        return;
    }
    tower.cooldown = (tower.cooldown - time.delta_secs()).max(0.0);
    gold.cooldown = (gold.cooldown - time.delta_secs()).max(0.0);

    if tower.active {
        tower.remaining -= time.delta_secs();
        if tower.remaining <= 0.0 {
            retire_challenge_kind(&mut commands, &mut field, &challenges, ChallengeKind::Tower);
            tower.active = false;
            tower.series = false;
            tower.remaining = 0.0;
            tower.cooldown = TOWER_COOLDOWN;
            tower.entity = None;
        }
    }
    if gold.active {
        gold.remaining -= time.delta_secs();
        if gold.remaining <= 0.0 {
            retire_challenge_kind(&mut commands, &mut field, &challenges, ChallengeKind::Gold);
            gold.active = false;
            gold.series = false;
            gold.remaining = 0.0;
            gold.entity = None;
            gold.remaining_targets = 0;
        }
    }
}

fn retire_challenge_kind(
    commands: &mut Commands,
    field: &mut Field,
    challenges: &Query<(Entity, &TrialEnemy)>,
    kind: ChallengeKind,
) {
    for (entity, challenge) in challenges {
        if challenge.kind == kind {
            field.roster.dismiss(commands, entity);
        }
    }
}

pub(crate) fn complete_tower_challenge(
    level: u8,
    reward: u32,
    session: &mut GameSession,
    state: &mut TrialState,
    build: &mut PlayerBuild,
    vitals: &mut HeroVitals,
) -> bool {
    if !state.active || level != state.level.saturating_add(1) {
        return false;
    }
    session.wood = session.wood.saturating_add(reward);
    let growth = CommandGrowth::from_point(state.command_points);
    state.command_points = state.command_points.saturating_add(1);
    state.growth_ranks[growth.index()] = state.growth_ranks[growth.index()].saturating_add(1);
    state.last_growth = Some(growth);
    match growth {
        CommandGrowth::Attack => build.attack_damage *= 1.0 + growth.share(),
        CommandGrowth::Vitality => {
            let previous = vitals.max_health;
            vitals.command_health_multiplier *= 1.0 + growth.share();
            vitals.max_health *= 1.0 + growth.share();
            if vitals.alive {
                vitals.health =
                    (vitals.health + vitals.max_health - previous).min(vitals.max_health);
            }
        }
        CommandGrowth::Insight => session.xp_multiplier += growth.share(),
    }
    state.level = level;
    state.active = false;
    state.remaining = 0.0;
    state.cooldown = TOWER_COOLDOWN;
    state.entity = None;
    true
}

pub(crate) fn complete_gold_target(
    level: u8,
    reward: u32,
    session: &mut GameSession,
    state: &mut GoldChallengeState,
) -> bool {
    if !state.active || level != state.level.saturating_add(1) || state.remaining_targets == 0 {
        return false;
    }
    state.remaining_targets -= 1;
    if state.remaining_targets > 0 {
        return false;
    }
    session.gold = session.gold.saturating_add(reward);
    state.level = level;
    state.active = false;
    state.remaining = 0.0;
    state.entity = None;
    true
}

#[cfg(test)]
mod tests {
    use super::super::{fx::Fx, roster::Roster};
    use super::*;
    fn auto_app(elapsed: f32) -> App {
        let mut app = App::new();
        app.insert_resource(GameSession {
            elapsed,
            ..default()
        })
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Time>()
        .init_resource::<Roster>()
        .init_resource::<Fx>()
        .init_resource::<TrialState>()
        .init_resource::<GoldChallengeState>()
        .init_resource::<EncounterState>()
        .add_systems(Update, (challenge_input, update_challenges).chain());
        app
    }

    fn ask(app: &mut App, keys: &[KeyCode]) {
        for key in keys {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(*key);
        }
        app.update();
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.reset_all();
    }

    fn pass(app: &mut App, seconds: u64) {
        let mut time = app.world_mut().resource_mut::<Time>();
        time.advance_by(std::time::Duration::from_secs(seconds));
        app.update();
        let mut time = app.world_mut().resource_mut::<Time>();
        time.advance_by(std::time::Duration::ZERO);
    }

    fn running(app: &App) -> (bool, bool) {
        let world = app.world();
        (
            world.resource::<TrialState>().active,
            world.resource::<GoldChallengeState>().active,
        )
    }

    #[test]
    fn challenges_open_in_time_and_start_once() {
        let mut app = auto_app(17.0);
        ask(&mut app, &[KeyCode::KeyQ, KeyCode::KeyR]);
        assert_eq!(running(&app), (false, false));
        app.world_mut().resource_mut::<GameSession>().elapsed = 60.0;
        app.update();
        assert_eq!(running(&app), (false, false), "too early is not kept");
        ask(&mut app, &[KeyCode::KeyQ, KeyCode::KeyR]);
        assert_eq!(running(&app), (true, true));
        app.update();
        assert_eq!(app.world().resource::<Roster>().foes(), 11);
    }

    #[test]
    fn a_won_challenge_calls_the_next_and_a_lost_one_ends_the_series() {
        let mut app = auto_app(60.0);
        ask(&mut app, &[KeyCode::KeyQ]);
        {
            let (mut session, mut build, mut vitals) = default();
            let mut tower = app.world_mut().resource_mut::<TrialState>();
            assert!(complete_tower_challenge(
                1,
                50,
                &mut session,
                &mut tower,
                &mut build,
                &mut vitals
            ));
        }
        pass(&mut app, 9);
        app.update();
        assert!(running(&app).0, "the second floor follows by itself");
        pass(&mut app, 26);
        assert!(!running(&app).0);
        assert_eq!(app.world().resource::<Roster>().foes(), 0);
        pass(&mut app, 9);
        app.update();
        assert!(!running(&app).0, "after a defeat nothing follows");
        assert_eq!(app.world().resource::<TrialState>().level, 1);
    }

    #[test]
    fn a_second_press_ends_the_series_but_not_the_fight() {
        let mut app = auto_app(60.0);
        ask(&mut app, &[KeyCode::KeyR]);
        ask(&mut app, &[KeyCode::KeyR]);
        let gold = app.world().resource::<GoldChallengeState>();
        assert!(gold.active && !gold.series);
    }

    #[test]
    fn nothing_starts_while_the_battle_stands_still_or_when_all_is_won() {
        let mut app = auto_app(1510.0);
        app.world_mut().resource_mut::<TrialState>().series = true;
        app.world_mut().resource_mut::<GoldChallengeState>().series = true;
        app.world_mut().resource_mut::<GameSession>().paused = true;
        app.update();
        assert_eq!(running(&app), (false, false));
        app.world_mut().resource_mut::<TrialState>().level = TOWER_FLOOR_COUNT as u8;
        app.world_mut().resource_mut::<GoldChallengeState>().level = GOLD_LEVEL_COUNT as u8;
        app.world_mut().resource_mut::<GameSession>().paused = false;
        app.update();
        assert_eq!(running(&app), (false, false));
    }

    #[test]
    fn gold_group_commits_zero_or_all_ten_targets() {
        use bevy::ecs::system::RunSystemOnce;
        for (crowd, starts) in [(155, false), (150, true)] {
            let mut world = World::new();
            world.init_resource::<Roster>();
            world.init_resource::<Fx>();
            let state = world
                .run_system_once(move |mut commands: Commands, mut field: Field| {
                    let bodies = vec![(cast::look("rift_sapper"), 1.0, Vec3::ZERO); crowd];
                    field
                        .roster
                        .admit(&mut commands, Rank::Horde, &bodies)
                        .expect("room for the crowd");
                    let mut state = GoldChallengeState::default();
                    let session = GameSession {
                        elapsed: GOLD_UNLOCK_AT,
                        ..default()
                    };
                    start_gold(
                        &mut commands,
                        &mut field,
                        &session,
                        &EncounterState::default(),
                        &mut state,
                    );
                    state
                })
                .unwrap();
            assert_eq!(state.active, starts);
            let targets = usize::from(state.remaining_targets);
            assert_eq!(targets, if starts { 10 } else { 0 });
            assert_eq!(world.resource::<Roster>().foes(), crowd + targets);
            let marked = world
                .query_filtered::<Entity, With<TrialEnemy>>()
                .iter(&world)
                .count();
            assert_eq!(marked, targets);
        }
    }

    #[test]
    fn chapter_six_scales_regular_enemies_but_not_tower_or_gold_challengers() {
        use super::super::campaign::{CampaignRun, ChapterCatalog, scale_enemies};

        let mut app = auto_app(GOLD_UNLOCK_AT);
        let catalog = ChapterCatalog::read_native().unwrap();
        app.insert_resource(catalog.clone());
        app.insert_resource(CampaignRun {
            stage: 5,
            run_id: 0,
        })
        .add_systems(Update, scale_enemies.after(update_challenges));
        app.world_mut().resource_mut::<TrialState>().series = true;
        app.world_mut().resource_mut::<GoldChallengeState>().series = true;
        let regular = app
            .world_mut()
            .spawn(Enemy {
                hp: 100.0,
                max_hp: 100.0,
                speed: 1.0,
                damage: 10.0,
                xp: 0,
                wood: 0,
                gold: 0,
                kill_credit: 0,
                elite: false,
            })
            .id();
        app.update();
        app.update();

        let scaled = app.world().get::<Enemy>(regular).unwrap();
        assert_eq!(scaled.max_hp, 100.0 * catalog.chapter(5).health_scale);
        let might = super::super::waves::wave(app.world().resource::<GameSession>().wave).might;
        assert_eq!(
            scaled.damage,
            10.0 * might * catalog.chapter(5).damage_scale
        );
        let challengers: Vec<_> = app
            .world_mut()
            .query::<(&Enemy, &TrialEnemy)>()
            .iter(app.world())
            .map(|(enemy, trial)| (trial.kind, enemy.hp, enemy.max_hp, enemy.damage))
            .collect();
        assert_eq!(challengers.len(), 1 + usize::from(GOLD_TARGET_COUNT));
        for (kind, hp, max_hp, damage) in challengers {
            let (expected_hp, expected_damage) = match kind {
                ChallengeKind::Tower => (1_200.0, 12.0),
                ChallengeKind::Gold => (120.0, 3.65),
            };
            assert_eq!(
                (hp, max_hp, damage),
                (expected_hp, expected_hp, expected_damage * might)
            );
        }
    }

    #[test]
    fn tower_table_matches_specification() {
        assert_eq!(TOWER_UNLOCK_AT, 18.0);
        assert_eq!(
            TOWER_HP,
            [
                1_200.0,
                1_900.0,
                2_800.0,
                4_400.0,
                8_400.0,
                9_400.0,
                13_000.0,
                18_000.0,
                25_000.0,
                43_000.0,
                48_000.0,
                64_000.0,
                86_000.0,
                120_000.0,
                216_000.0,
                300_000.0,
                420_000.0,
                580_000.0,
                800_000.0,
                1_100_000.0,
                1_500_000.0,
                2_000_000.0,
                2_800_000.0,
                3_800_000.0,
            ]
        );
        assert_eq!(
            TOWER_REWARD,
            [
                50, 50, 55, 60, 65, 70, 75, 80, 85, 90, 100, 105, 110, 120, 125, 130, 135, 140,
                145, 150, 150, 150, 150, 150,
            ]
        );
        assert_eq!(TOWER_DURATION, 25.0);
        assert_eq!(TOWER_COOLDOWN, 8.0);
        assert_eq!(TOWER_REWARD[22], 150);
    }

    #[test]
    fn every_tower_floor_obeys_the_shared_unlock_time() {
        let mut session = GameSession::default();
        let mut tower = TrialState::default();
        for index in 0..TOWER_FLOOR_COUNT {
            tower.level = index as u8;
            session.elapsed = TOWER_UNLOCK_AT - 0.01;
            assert!(!can_start_tower(&session, &tower));
            session.elapsed = TOWER_UNLOCK_AT;
            assert!(can_start_tower(&session, &tower));
        }
        tower.level = TOWER_FLOOR_COUNT as u8;
        assert!(!can_start_tower(&session, &tower));
    }

    #[test]
    fn gold_challenge_uses_ten_targets_and_rewards_only_the_last() {
        let mut session = GameSession::default();
        let starting_gold = session.gold;
        let mut gold = GoldChallengeState {
            active: true,
            remaining_targets: GOLD_TARGET_COUNT,
            cooldown: 42.0,
            ..default()
        };
        for remaining_after in (1..GOLD_TARGET_COUNT).rev() {
            assert!(!complete_gold_target(
                1,
                gold_total_reward(0),
                &mut session,
                &mut gold
            ));
            assert_eq!(gold.remaining_targets, remaining_after);
            assert_eq!(session.gold, starting_gold);
        }
        assert!(complete_gold_target(
            1,
            gold_total_reward(0),
            &mut session,
            &mut gold
        ));
        assert_eq!(gold.remaining_targets, 0);
        assert_eq!(gold.level, 1);
        assert_eq!(gold.cooldown, 42.0);
        assert_eq!(session.gold, starting_gold + 1_000);
        assert!(!complete_gold_target(1, 100, &mut session, &mut gold));
        assert_eq!(session.gold, starting_gold + 1_000);
    }

    #[test]
    fn challengers_leave_when_the_expedition_ends() {
        let mut app = auto_app(60.0);
        ask(&mut app, &[KeyCode::KeyQ, KeyCode::KeyR]);
        app.world_mut().resource_mut::<GameSession>().finished = true;
        app.update();
        assert_eq!(running(&app), (false, false));
        assert_eq!(app.world().resource::<Roster>().foes(), 0);
        assert!(!app.world().resource::<TrialState>().series);
    }

    #[test]
    fn tower_points_rotate_through_three_consumed_growths() {
        let mut session = GameSession::default();
        let starting_wood = session.wood;
        let mut tower = TrialState::default();
        let mut build = PlayerBuild::default();
        let mut vitals = HeroVitals::default();
        let attack = build.attack_damage;
        let max_health = vitals.max_health;

        for level in 1..=3 {
            tower.active = true;
            assert!(complete_tower_challenge(
                level,
                8,
                &mut session,
                &mut tower,
                &mut build,
                &mut vitals,
            ));
        }
        assert_eq!(tower.command_points, 3);
        assert_eq!(tower.growth_ranks, [1, 1, 1]);
        assert!(build.attack_damage > attack);
        assert!(vitals.max_health > max_health);
        let command_health = vitals.max_health;
        vitals.synchronize_level(vitals.kind, 2);
        assert!(vitals.max_health > command_health);
        assert!(vitals.command_health_multiplier > 1.0);
        assert_eq!(session.xp_multiplier, 1.10);
        assert_eq!(session.wood, starting_wood + 24);
    }

    #[test]
    fn gold_formula_and_timeout_values_match_specification() {
        for level in 0..GOLD_LEVEL_COUNT as u8 {
            let expected_hp = 1_200.0 * 1.55_f32.powi(level as i32);
            assert!((gold_hp(level) - expected_hp).abs() < 0.01);
            assert_eq!(gold_reward(level), 100 + 530 * u32::from(level) / 14);
        }
        assert_eq!(GOLD_TARGET_COUNT, 10);
        assert_eq!(GOLD_DURATION, 20.0);
        assert_eq!(GOLD_COOLDOWN, 60.0);
        assert_eq!(GOLD_COOLDOWN - GOLD_DURATION, 40.0);
        assert_eq!(
            challenge_name(ChallengeKind::Gold, 15, GOLD_TARGET_COUNT - 1),
            "GOLDEN ECHO · 10/10"
        );
        assert_eq!(gold_reward(14), 630);
        assert_eq!(gold_total_reward(14), 6_300);
    }
}
