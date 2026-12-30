use std::collections::{HashMap, HashSet, VecDeque};

use bevy::{ecs::system::SystemParam, prelude::*};

use super::archive::{ArchiveEcho, ArchiveOutcome, ArchiveState};
use super::basic_attacks::{self, BasicAttackAim, PendingSwing};
use super::bonds::{BondRuntime, DamageClass, DamageElement, DamageProfile, critical_multiplier};
use super::bosses::{BossSummon, Stand};
use super::content::{BOSSES, ENEMIES, EnemyBehavior};
use super::encounters::EncounterState;
use super::figures::{Figure, cast};
use super::fx::Fx;
use super::hero_abilities::{BasicAttackCounter, HeroAttackSpeedModifier, TimedSpeedEffect};
use super::hit_feedback::{HitEvent, HitFeedback, HitWeight};
use super::market::MarketEffects;
use super::missiles;
use super::roster::{Field, Rank};
use super::skills::SkillRuntime;
use super::trial::{complete_gold_target, complete_tower_challenge};
use super::waves::{
    WaveDef, choose_archetype, rush_champion, rush_warning, scheduled_spawn_count,
    wave as minute_of,
};
mod assault;
pub(crate) use assault::{Assault, ENTRANCE, HostileShot};
mod enemy_pressure;
pub use enemy_pressure::{EnemyPressure, EnemyPressureSettings};
mod elite_pressure;
pub use elite_pressure::{ElitePressure, YELLOW_SIGN_RADIUS};
#[derive(Resource, Default)]
pub struct RaidWarning {
    pub wave: u32,
    pub remaining_secs: f32,
    pub count: u16,
    pub origin: Vec3,
}
use super::{
    ActiveSkill, AttackClock, BossEnemy, Burrowed, ChallengeKind, Core, DamageLedger, DodgeState,
    Enemy, EnemyArchetype, EnemyAttackCue, EnemyAttackKind, GameSession, GoldChallengeState,
    HERO_RESPAWN_INVULNERABILITY, HERO_RESPAWN_POSITION, Hero, HeroKind, HeroVitals, MoveIntent,
    PlayerBuild, Projectile, RunRng, SpawnDirector, TrialEnemy, TrialState, revive_delay_for_death,
};

pub(crate) const MAX_REGULAR_ENEMIES: usize = 130;
const ELITE_ACTION_SPEED_MULTIPLIER: f32 = 1.35;
const BULWARK_SHIELD_INTERVAL: f32 = 8.0;
const BULWARK_SHIELD_FRACTION: f32 = 0.25;
const VOLATILE_WARNING_SECONDS: f32 = 1.0;
const VOLATILE_BLAST_RADIUS: f32 = 3.75;
const VOLATILE_DAMAGE_MULTIPLIER: f32 = 2.5;
const REGENERATION_HEALTH_FRACTION: f32 = 0.35;
const COMMANDER_AURA_RADIUS: f32 = 5.5;
const COMMANDER_AURA_MULTIPLIER: f32 = 1.2;
const BACKLOG_MERGE_WAIT_SECONDS: f32 = 8.0;
const CHANTER: u8 = 5;
const HEALER: u8 = 8;
const SHELL_GUARD: u8 = 2;

#[cfg(any(debug_assertions, feature = "dev-tools"))]
pub(crate) mod debug_tools;

#[derive(Resource, Default)]
struct WaveSpawnRuntime {
    wave: u32,
    spawned: u16,
    accumulator: f32,
    backlog: VecDeque<SpawnBudget>,
    capped_for: f32,
    merge_next_slot: bool,
    /// So long the road has been nearly empty.
    lull: f32,
}

/// With fewer than this many on the road the next ones do not wait for their time...
const LULL: usize = 8;
/// ...but come after this much of a breather. The first two minutes stay as calm as they are.
const BREATHER: f32 = 2.5;
/// Whoever beats all that a minute has to send meets veterans until the next one begins: several
/// times as strong, more so every minute, a head taller, and with a small purse. They keep the road
/// full for a strong commander, neither harder for a weak one nor a gold mine for the strong.
const VETERAN_SIZE: f32 = 1.12;
const VETERAN_PURSE: u32 = 4;

/// How many times the life and the blows of their kind veterans of this minute have.
fn veterans(minute: u32) -> (f32, f32) {
    let minute = minute as f32;
    (1.5 + minute / 4.0, 1.5 + minute / 10.0)
}

#[derive(Debug, Clone, Copy)]
struct SpawnBudget {
    wave: WaveDef,
    archetype: usize,
    elite: bool,
    /// Elite Hunt encounter: tougher, pays extra wood.
    hunted: bool,
    /// Of which minute, if he is a veteran.
    veteran: Option<u32>,
    affix: Option<EliteAffixKind>,
    spawn_x: f32,
    spawn_z: f32,
    scale_jitter: f32,
    speed_jitter: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BacklogSpawnDecision {
    Idle,
    Hold,
    Individuals(usize),
    Merged,
}

#[derive(Component, Clone, Copy)]
pub(crate) struct EnemyArmor(pub(crate) f32);

#[derive(Component, Clone, Copy)]
pub(crate) struct EnemyBreachDamage(pub(crate) f32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EliteAffixKind {
    Frenzy,
    Bulwark,
    Volatile,
    Regeneration,
    Commander,
    YellowSign,
    Brood,
    Siege,
}

impl EliteAffixKind {
    const fn label(self) -> &'static str {
        match self {
            Self::Frenzy => "FRENZY",
            Self::Bulwark => "BULWARK",
            Self::Volatile => "VOLATILE",
            Self::Regeneration => "REGENERATION",
            Self::Commander => "COMMANDER",
            Self::YellowSign => "YELLOW SIGN",
            Self::Brood => "BROOD",
            Self::Siege => "SIEGE",
        }
    }
}

#[derive(Component, Debug, Clone, Copy)]
pub struct EliteAffix {
    kind: EliteAffixKind,
    shield: f32,
    shield_remaining: f32,
    regenerated: bool,
    volatile_remaining: f32,
}

impl EliteAffix {
    pub(crate) const fn new(kind: EliteAffixKind) -> Self {
        Self {
            kind,
            shield: 0.0,
            shield_remaining: BULWARK_SHIELD_INTERVAL,
            regenerated: false,
            volatile_remaining: 0.0,
        }
    }

    pub const fn kind(&self) -> EliteAffixKind {
        self.kind
    }
    pub const fn shield_active(&self) -> bool {
        self.shield > 0.0
    }
    pub const fn is_volatile_pending(self) -> bool {
        self.volatile_remaining > 0.0
    }
}

#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct CommanderAuraState {
    base_max_hp: f32,
    active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DamageOutcome {
    Alive,
    Regenerated,
    VolatileStarted,
    Defeated,
    Pending,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct DamageResolution {
    outcome: DamageOutcome,
    hp_damage: f32,
    /// what a shield took of it
    absorbed: f32,
}

impl DamageResolution {
    const fn new(outcome: DamageOutcome, hp_damage: f32, absorbed: f32) -> Self {
        Self {
            outcome,
            hp_damage,
            absorbed,
        }
    }
}

#[derive(Component, Default)]
pub(crate) struct ProjectileHitMemory {
    enemies: HashSet<Entity>,
}

/// A designated contact must never fall through to another overlapping actor.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct ProjectileTarget(pub(crate) Entity);

/// Per-frame work budget. Excess completions are retained by
/// [`AttackVolleyRuntime`] and resolved on later active frames.
pub(crate) const MAX_ATTACK_CATCH_UP_VOLLEYS: u32 = 8;

#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct ProjectileFirstFrameTravel(pub(crate) f32);

#[derive(Resource, Default, Debug, Clone, Copy)]
pub(crate) struct AttackVolleyRuntime {
    pub(crate) pending: u64,
    pub(crate) resolved_this_frame: u32,
}

#[derive(SystemParam)]
struct ProjectileHitFrame<'w, 's> {
    heroes: Query<'w, 's, &'static Transform, With<Hero>>,
    hit_feedback: Option<ResMut<'w, HitFeedback>>,
    time: Res<'w, Time>,
    session: ResMut<'w, GameSession>,
    encounters: ResMut<'w, EncounterState>,
}

fn catch_up_volley_travel_seconds(
    clock: &AttackClock,
    raw_volley_count: u32,
    volley_index: u32,
    delta: f32,
) -> f32 {
    let older_completions = raw_volley_count
        .saturating_sub(1)
        .saturating_sub(volley_index);
    (clock.0.elapsed_secs() + clock.0.duration().as_secs_f32() * older_completions as f32)
        .clamp(0.0, delta.max(0.0))
}

mod ranged_release;
pub(crate) use ranged_release::{LANE_HEIGHT, PendingRangedShot};

pub struct CombatPlugin;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct CombatSet;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SurvivalSet;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EnemyPressureSettings>()
            .init_resource::<WaveSpawnRuntime>()
            .init_resource::<RaidWarning>()
            .init_resource::<ElitePressure>()
            .init_resource::<DamageLedger>()
            .init_resource::<AttackVolleyRuntime>()
            .init_resource::<BasicAttackAim>()
            .add_systems(Update, tick_hero_survival.in_set(SurvivalSet))
            .add_systems(
                Update,
                (
                    tick_gate_rebuild,
                    advance_run,
                    spawn_wave,
                    enemy_auras,
                    elite_pressure::tick_pressure,
                    commander_aura,
                    tick_elite_affixes,
                    assault::advance,
                    assault::fly,
                    auto_attack,
                    ranged_release::release_pending,
                    basic_attacks::resolve_swings,
                    move_projectiles,
                    projectile_hits,
                    cast_active_skill,
                    clear_finished_field,
                )
                    .chain()
                    .after(SurvivalSet)
                    .in_set(CombatSet),
            );
        #[cfg(any(debug_assertions, feature = "dev-tools"))]
        app.add_systems(
            Update,
            debug_tools::debug_shortcuts
                .after(cast_active_skill)
                .before(clear_finished_field)
                .in_set(CombatSet),
        );
    }
}

fn tick_hero_survival(
    time: Res<Time>,
    mut session: ResMut<GameSession>,
    mut vitals: ResMut<HeroVitals>,
    mut market_effects: ResMut<MarketEffects>,
    mut bond_runtime: ResMut<BondRuntime>,
    mut dodge: ResMut<DodgeState>,
    mut intent: ResMut<MoveIntent>,
    mut hero: Query<&mut Transform, With<Hero>>,
) {
    if session.paused || session.finished {
        return;
    }
    let delta = time.delta_secs();
    vitals.invulnerable_remaining = (vitals.invulnerable_remaining - delta).max(0.0);
    vitals.stunned_remaining = (vitals.stunned_remaining - delta).max(0.0);

    let Ok(mut transform) = hero.single_mut() else {
        return;
    };
    if vitals.alive && vitals.health <= 0.0 {
        begin_hero_death(
            &mut session,
            &mut vitals,
            &mut market_effects,
            &mut bond_runtime,
            &mut dodge,
            &mut intent,
        );
        return;
    }
    if vitals.alive {
        return;
    }

    vitals.revive_remaining = (vitals.revive_remaining - delta).max(0.0);
    if vitals.revive_remaining > 0.0 {
        return;
    }
    vitals.alive = true;
    vitals.health = vitals.max_health;
    vitals.invulnerable_remaining = HERO_RESPAWN_INVULNERABILITY;
    vitals.stunned_remaining = 0.0;
    transform.translation = HERO_RESPAWN_POSITION;
}

/// He stays where he fell; `drama` shows the way of his light back to the gate.
fn begin_hero_death(
    session: &mut GameSession,
    vitals: &mut HeroVitals,
    market_effects: &mut MarketEffects,
    bond_runtime: &mut BondRuntime,
    dodge: &mut DodgeState,
    intent: &mut MoveIntent,
) {
    if !vitals.alive {
        return;
    }
    if vitals.health <= 0.0
        && (bond_runtime.intercept_fatal(vitals) || market_effects.intercept_hero_fatal(vitals))
    {
        return;
    }
    vitals.alive = false;
    vitals.health = 0.0;
    vitals.deaths = vitals.deaths.saturating_add(1);
    vitals.revive_remaining = if vitals.lives_remaining() > 0 {
        revive_delay_for_death(vitals.deaths)
    } else {
        0.0
    };
    if vitals.lives_remaining() == 0 {
        session.finished = true;
        session.victory = false;
        session.paused = true;
    }
    vitals.invulnerable_remaining = 0.0;
    vitals.stunned_remaining = 0.0;
    dodge.requested = false;
    intent.0 = Vec2::ZERO;
}

fn tick_gate_rebuild(time: Res<Time>, mut session: ResMut<GameSession>) {
    if session.paused || session.finished {
        return;
    }
    if session.gate_revive_remaining > 0.0 {
        session.gate_revive_remaining =
            (session.gate_revive_remaining - time.delta_secs()).max(0.0);
        session.core_hp = 0.0;
        if session.gate_revive_remaining == 0.0 {
            session.core_max_hp = (session.core_max_hp * super::resources::MASONRY).round();
            session.core_hp = session.core_max_hp;
        }
    } else if session.core_hp <= 0.0 {
        session.gate_revive_remaining = super::resources::GATE_REBUILD_SECONDS;
        session.plundered = (session.gold as f32 * super::resources::PLUNDER) as u32;
        session.gold -= session.plundered;
    }
}

fn advance_run(time: Res<Time>, mut session: ResMut<GameSession>) {
    if session.paused || session.finished {
        return;
    }
    if session.save_active {
        return;
    }
    session.elapsed += time.delta_secs();
    session.gold_income_accum += time.delta_secs() * 2.0;
    let income = session.gold_income_accum.floor() as u32;
    if income > 0 {
        session.gold += income;
        session.gold_income_accum -= income as f32;
    }
    session.wave = ((super::campaign::timeline_seconds(session.elapsed, session.duration) / 60.0)
        .floor() as u32
        + 1)
    .min(25);
}

/// The fight is over: nothing flies any more, and after a victory nobody of them stands.
fn clear_finished_field(
    mut commands: Commands,
    session: Res<GameSession>,
    projectiles: Query<Entity, With<Projectile>>,
) {
    if !session.finished {
        return;
    }
    for projectile in &projectiles {
        commands.entity(projectile).try_despawn();
    }
}

fn spawn_wave(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    run: Option<Res<super::campaign::CampaignRun>>,
    mut director: ResMut<SpawnDirector>,
    mut wave_runtime: ResMut<WaveSpawnRuntime>,
    mut raid: Option<ResMut<RaidWarning>>,
    mut rng: ResMut<RunRng>,
    mut encounters: ResMut<EncounterState>,
    mut field: Field,
    living_enemies: Query<
        (),
        (
            With<Enemy>,
            Without<BossEnemy>,
            Without<BossSummon>,
            Without<super::encounter_bosses::EncounterGuard>,
            Without<TrialEnemy>,
            Without<ArchiveEcho>,
        ),
    >,
) {
    if !director.enabled || session.paused || session.finished || session.save_active {
        return;
    }
    director.gate = run.map_or(0, |run| run.stage);

    for (index, boss) in BOSSES.iter().enumerate() {
        if super::campaign::timeline_seconds(
            session.elapsed + encounters.boss_lead_seconds(),
            session.duration,
        ) >= boss.spawn_seconds
            && !director.boss_spawned[index]
            && spawn_boss(&mut commands, &mut field, index).is_some()
        {
            director.boss_spawned[index] = true;
            encounters.note_boss_spawned(index as u8);
        }
    }
    drain_splitling_backlog(&mut commands, &mut field);
    let occupied = living_enemies.iter().count().max(field.roster.horde());

    let delta = time.delta_secs();
    let wave = *minute_of(session.wave);
    let minute =
        super::campaign::timeline_seconds(session.elapsed, session.duration).rem_euclid(60.0);
    if let Some(raid) = raid.as_deref_mut() {
        let warning = rush_warning(wave, minute, wave_runtime.spawned);
        raid.wave = session.wave;
        raid.remaining_secs = warning.map_or(0.0, |value| value.0 * session.duration / 1500.0);
        raid.count = warning.map_or(0, |value| value.1);
        raid.origin = Vec3::new(ENTRANCE, 0.0, 0.0);
    }
    if wave_runtime.wave != session.wave {
        if wave_runtime.wave > 0 {
            let previous = *minute_of(wave_runtime.wave);
            while wave_runtime.spawned < previous.count {
                let mut budget = next_spawn_budget(
                    wave_runtime.wave,
                    session.elapsed,
                    &mut director,
                    &mut encounters,
                    &mut rng,
                );
                promote_pressure_elite(
                    &mut budget,
                    wave_runtime.wave,
                    wave_runtime.spawned,
                    &mut rng,
                );
                wave_runtime.backlog.push_back(budget);
                wave_runtime.spawned += 1;
            }
            for skipped_wave in wave_runtime.wave + 1..session.wave {
                let skipped = *minute_of(skipped_wave);
                for spawned in 0..skipped.count {
                    let mut budget = next_spawn_budget(
                        skipped_wave,
                        session.elapsed,
                        &mut director,
                        &mut encounters,
                        &mut rng,
                    );
                    promote_pressure_elite(&mut budget, skipped_wave, spawned, &mut rng);
                    wave_runtime.backlog.push_back(budget);
                }
            }
        }
        wave_runtime.wave = session.wave;
        wave_runtime.spawned = 0;
    }
    wave_runtime.accumulator = minute;
    let due = scheduled_spawn_count(session.wave, wave, wave_runtime.accumulator);
    while wave_runtime.spawned < due {
        let mut budget = next_spawn_budget(
            session.wave,
            session.elapsed,
            &mut director,
            &mut encounters,
            &mut rng,
        );
        promote_pressure_elite(&mut budget, session.wave, wave_runtime.spawned, &mut rng);
        wave_runtime.backlog.push_back(budget);
        wave_runtime.spawned += 1;
    }
    let quiet = session.wave >= 3 && occupied < LULL && wave_runtime.backlog.is_empty();
    wave_runtime.lull = if quiet {
        wave_runtime.lull + delta
    } else {
        0.0
    };
    if wave_runtime.lull >= BREATHER {
        wave_runtime.lull = 0.0;
        for _ in 0..6 + session.wave / 2 {
            let mut budget = next_spawn_budget(
                session.wave,
                session.elapsed,
                &mut director,
                &mut encounters,
                &mut rng,
            );
            budget.veteran = (wave_runtime.spawned >= wave.count).then_some(session.wave);
            promote_pressure_elite(&mut budget, session.wave, wave_runtime.spawned, &mut rng);
            wave_runtime.backlog.push_back(budget);
            wave_runtime.spawned = wave.count.min(wave_runtime.spawned + 1);
        }
    }

    match backlog_spawn_decision(
        wave_runtime.backlog.len(),
        occupied,
        wave_runtime.merge_next_slot,
    ) {
        BacklogSpawnDecision::Idle => {
            wave_runtime.capped_for = 0.0;
            wave_runtime.merge_next_slot = false;
        }
        BacklogSpawnDecision::Hold => {
            wave_runtime.capped_for += delta;
            if backlog_merge_ready(wave_runtime.capped_for) {
                wave_runtime.merge_next_slot = true;
            }
        }
        BacklogSpawnDecision::Merged => {
            let merged: Vec<_> = wave_runtime.backlog.drain(..).collect();
            if spawn_merged_enemy(&mut commands, &mut field, &merged).is_some() {
                wave_runtime.capped_for = 0.0;
                wave_runtime.merge_next_slot = false;
            } else {
                for budget in merged.into_iter().rev() {
                    wave_runtime.backlog.push_front(budget);
                }
                wave_runtime.capped_for += delta;
            }
        }
        BacklogSpawnDecision::Individuals(slots) => {
            let mut pool_blocked = false;
            for _ in 0..slots {
                let Some(budget) = wave_runtime.backlog.front().copied() else {
                    break;
                };
                if spawn_enemy(&mut commands, &mut field, budget).is_none() {
                    pool_blocked = true;
                    break;
                }
                wave_runtime.backlog.pop_front();
            }
            if wave_runtime.backlog.is_empty() {
                wave_runtime.capped_for = 0.0;
                wave_runtime.merge_next_slot = false;
            } else if pool_blocked {
                wave_runtime.capped_for += delta;
                if backlog_merge_ready(wave_runtime.capped_for) {
                    wave_runtime.merge_next_slot = true;
                }
            }
        }
    }
}

fn backlog_merge_ready(capped_for: f32) -> bool {
    capped_for >= BACKLOG_MERGE_WAIT_SECONDS
}

fn backlog_spawn_decision(
    pending: usize,
    occupied: usize,
    merge_next_slot: bool,
) -> BacklogSpawnDecision {
    if pending == 0 {
        BacklogSpawnDecision::Idle
    } else if occupied >= MAX_REGULAR_ENEMIES {
        BacklogSpawnDecision::Hold
    } else if merge_next_slot {
        BacklogSpawnDecision::Merged
    } else {
        BacklogSpawnDecision::Individuals(pending.min(MAX_REGULAR_ENEMIES - occupied))
    }
}

fn promote_pressure_elite(
    budget: &mut SpawnBudget,
    wave_number: u32,
    spawned: u16,
    rng: &mut RunRng,
) {
    if budget.elite || wave_number < 4 {
        return;
    }
    let champion = rush_champion(wave_number, budget.wave, spawned);
    let chance = (0.025 + 0.003 * wave_number.saturating_sub(4) as f32).min(0.09);
    if champion || rng.unit() < chance {
        budget.elite = true;
        budget.affix = Some(elite_affix_from_roll(rng.next_u32()));
    }
}

fn next_spawn_budget(
    number: u32,
    elapsed: f32,
    director: &mut SpawnDirector,
    encounters: &mut EncounterState,
    rng: &mut RunRng,
) -> SpawnBudget {
    let elite = elapsed >= director.next_elite_at;
    if elite {
        director.next_elite_at += 120.0;
    }
    let hunted = elite && encounters.take_hunted_elite();
    let archetype = choose_archetype(number, director.gate, rng.next_u32(), rng.next_u32());
    let affix = elite.then(|| elite_affix_from_roll(rng.next_u32()));
    SpawnBudget {
        wave: *minute_of(number),
        archetype,
        elite,
        hunted,
        veteran: None,
        affix,
        spawn_x: rng.range(ARRIVALS.0, ARRIVALS.1),
        spawn_z: rng.range(-4.25, 4.25),
        scale_jitter: rng.range(0.88, 1.12),
        speed_jitter: rng.range(0.94, 1.08),
    }
}

fn spawn_enemy(commands: &mut Commands, field: &mut Field, budget: SpawnBudget) -> Option<Entity> {
    spawn_enemy_group(commands, field, std::slice::from_ref(&budget))
}

fn spawn_merged_enemy(
    commands: &mut Commands,
    field: &mut Field,
    budgets: &[SpawnBudget],
) -> Option<Entity> {
    (!budgets.is_empty())
        .then(|| spawn_enemy_group(commands, field, budgets))
        .flatten()
}

#[derive(Debug, Clone, Copy, Default)]
struct SpawnBudgetTotals {
    hp: f32,
    breach_damage: f32,
    xp: u32,
    wood: u32,
    gold: u32,
    kill_credit: u32,
}

fn spawn_budget_totals(budgets: &[SpawnBudget]) -> SpawnBudgetTotals {
    budgets
        .iter()
        .fold(SpawnBudgetTotals::default(), |mut total, budget| {
            let def = ENEMIES[budget.archetype.min(ENEMIES.len() - 1)];
            let elite_health = if budget.elite { 6.0 } else { 1.0 };
            let hunted_health = if budget.hunted {
                super::encounters::ELITE_HUNT_HEALTH_MULTIPLIER
            } else {
                1.0
            };
            let veteran_life = budget.veteran.map_or(1.0, |minute| veterans(minute).0);
            let elite_damage = if budget.elite { 1.8 } else { 1.0 };
            let elite_reward = if budget.elite { 8 } else { 1 };
            let shared = budget.veteran.map_or(1, |_| VETERAN_PURSE);
            let reward = |whole: u32| whole.saturating_mul(elite_reward).div_ceil(shared);
            total.hp += def.hp * budget.wave.health * elite_health * hunted_health * veteran_life;
            total.breach_damage += def.breach_damage * elite_damage;
            total.xp = total.xp.saturating_add(reward(def.xp.into()));
            total.wood = total.wood.saturating_add(if budget.elite { 16 } else { 0 });
            if budget.hunted {
                total.wood = total
                    .wood
                    .saturating_add(super::encounters::ELITE_HUNT_WOOD);
            }
            total.gold = total.gold.saturating_add(reward(def.gold_bounty.into()));
            total.kill_credit = total
                .kill_credit
                .saturating_add(u32::from(def.kill_credit) * elite_reward / shared);
            total
        })
}

fn spawn_enemy_group(
    commands: &mut Commands,
    field: &mut Field,
    budgets: &[SpawnBudget],
) -> Option<Entity> {
    let representative = budgets
        .iter()
        .find(|budget| budget.elite)
        .or_else(|| budgets.first())
        .copied()?;
    let archetype = representative.archetype.min(ENEMIES.len() - 1);
    let def = ENEMIES[archetype];
    let totals = spawn_budget_totals(budgets);
    let elite = representative.elite;
    let affix = representative.affix;
    let base_scale = if elite {
        1.25
    } else {
        representative.scale_jitter
    };
    let merge_scale = if budgets.len() > 1 {
        1.0 + (budgets.len() as f32).log2().min(6.0) * 0.08
    } else {
        1.0
    };
    let (blows, size) = representative
        .veteran
        .map_or((1.0, 1.0), |minute| (veterans(minute).1, VETERAN_SIZE));
    let scale = base_scale * merge_scale * size;
    let display_name = match (budgets.len(), affix) {
        (1, Some(kind)) => format!("{} · {}", def.name, kind.label()),
        (1, None) => def.name.to_owned(),
        (count, Some(kind)) => format!("MERGED x{count} · {}", kind.label()),
        (count, None) => format!("MERGED x{count}"),
    };
    let at = Vec3::new(representative.spawn_x, 0.0, representative.spawn_z);
    let entity = *field
        .roster
        .admit(commands, Rank::Horde, &[(cast::look(def.look), scale, at)])?
        .first()?;
    commands.entity(entity).insert((
        Name::new(display_name),
        Enemy {
            hp: totals.hp,
            max_hp: totals.hp,
            speed: def.speed
                * if elite {
                    1.0
                } else {
                    representative.speed_jitter
                },
            damage: def.damage * blows * if elite { 1.8 } else { 1.0 },
            xp: totals.xp,
            wood: totals.wood,
            gold: totals.gold,
            kill_credit: totals.kill_credit,
            elite,
        },
        EnemyArchetype(archetype as u8),
        EnemyArmor(def.armor),
        EnemyBreachDamage(totals.breach_damage),
    ));
    if let Some(kind) = affix {
        commands.entity(entity).insert(EliteAffix::new(kind));
        if kind == EliteAffixKind::Brood {
            commands.entity(entity).insert(EnemyArchetype(9));
        }
        if kind == EliteAffixKind::Bulwark {
            commands.entity(entity).insert(EnemyArmor(def.armor + 6.0));
        }
    }
    if def.behavior == EnemyBehavior::BurrowAmbush {
        commands.entity(entity).insert(Burrowed { hp: totals.hp });
    }
    Some(entity)
}

/// Where they come up the road, out of sight.
pub(crate) const ARRIVALS: (f32, f32) = (19.5, 23.0);

const fn elite_affix_from_roll(roll: u32) -> EliteAffixKind {
    let bucket = ((roll as u64 * 8) >> 32) as u8;
    match bucket {
        0 => EliteAffixKind::Frenzy,
        1 => EliteAffixKind::Bulwark,
        2 => EliteAffixKind::Volatile,
        3 => EliteAffixKind::Regeneration,
        4 => EliteAffixKind::Commander,
        5 => EliteAffixKind::YellowSign,
        6 => EliteAffixKind::Brood,
        _ => EliteAffixKind::Siege,
    }
}

fn spawn_boss(commands: &mut Commands, field: &mut Field, index: usize) -> Option<Entity> {
    let boss = &BOSSES[index];
    let at = Vec3::new(ARRIVALS.0, 0.0, 0.0);
    let entity = *field
        .roster
        .admit(commands, Rank::Special, &[(cast::look(boss.id), 1.0, at)])?
        .first()?;
    commands.entity(entity).insert((
        Enemy {
            hp: boss.hp,
            max_hp: boss.hp,
            speed: boss.speed,
            damage: boss.damage_per_second,
            xp: 240 + index as u32 * 160,
            wood: 30 + index as u32 * 18,
            gold: 250 + index as u32 * 180,
            kill_credit: 120 + index as u32 * 80,
            elite: true,
        },
        BossEnemy { index: index as u8 },
        Stand::default(),
        EnemyArmor(0.0),
        EnemyBreachDamage(boss.damage_per_second),
    ));
    Some(entity)
}

/// The life that a blow gives back. However hard it is, it is never more than 0.4 % of the full
/// life: whoever stands in the middle of a crowd must not become immortal by hitting all of it.
fn leech(damage: f32, share: f32, max_health: f32) -> f32 {
    (damage * share).min(max_health * 0.004)
}

/// Boss lunges and teleports cannot tunnel through a standing road barrier.
pub(crate) fn stop_at_live_gate(
    session: &GameSession,
    gate: Option<Vec3>,
    origin: Vec3,
    mut destination: Vec3,
) -> Vec3 {
    if session.core_hp > 0.0
        && session.gate_revive_remaining <= 0.0
        && let Some(gate) = gate
        && origin.x >= gate.x
        && origin.z.abs() <= super::road_collision::PARAPET
    {
        destination.x = destination.x.max(gate.x + 1.9);
    }
    destination
}

pub(crate) fn move_towards_radius(
    position: Vec3,
    target: Vec3,
    speed: f32,
    delta: f32,
    radius: f32,
) -> (Vec3, f32, bool) {
    let offset = Vec3::new(target.x - position.x, 0.0, target.z - position.z);
    let distance = offset.length();
    let radius = radius.max(0.0);
    let delta = delta.max(0.0);
    if distance <= radius {
        return (position, delta, true);
    }
    let speed = speed.max(0.0);
    if speed <= f32::EPSILON || delta <= 0.0 {
        return (position, 0.0, false);
    }
    let distance_to_radius = distance - radius;
    let max_travel = speed * delta;
    if max_travel + f32::EPSILON >= distance_to_radius {
        let travel_seconds = (distance_to_radius / speed).min(delta);
        (
            position + offset / distance * distance_to_radius,
            (delta - travel_seconds).max(0.0),
            true,
        )
    } else {
        (position + offset / distance * max_travel, 0.0, false)
    }
}

/// Healing goes on all the time; it is shown now and then.
fn heal_cue_due(clocks: &mut HashMap<Entity, f32>, source: Entity) -> bool {
    if clocks
        .get(&source)
        .is_some_and(|remaining| *remaining > 0.0)
    {
        return false;
    }
    clocks.insert(source, 1.1);
    true
}

fn hero_guard_damage_multiplier(
    vitals: &HeroVitals,
    hero_position: Vec3,
    core_position: Vec3,
    fusion: Option<&super::hero_fusion::HeroFusion>,
) -> f32 {
    if (vitals.kind == HeroKind::StoneWarden
        || fusion.is_some_and(|fusion| fusion.has(HeroKind::StoneWarden)))
        && hero_position.distance(core_position) <= 8.0
    {
        0.85
    } else {
        1.0
    }
}

const fn chanter_speed_multiplier(hastened: bool) -> f32 {
    if hastened { 1.2 } else { 1.0 }
}

const fn elite_action_speed_multiplier(affix: Option<EliteAffixKind>) -> f32 {
    if matches!(affix, Some(EliteAffixKind::Frenzy)) {
        ELITE_ACTION_SPEED_MULTIPLIER
    } else {
        1.0
    }
}

fn commander_aura_multiplier(state: Option<&CommanderAuraState>) -> f32 {
    if state.is_some_and(|state| state.active) {
        COMMANDER_AURA_MULTIPLIER
    } else {
        1.0
    }
}

fn enemy_auras(
    time: Res<Time>,
    controls: Res<SkillRuntime>,
    mut attack_cues: MessageWriter<EnemyAttackCue>,
    mut cue_clocks: Local<HashMap<Entity, f32>>,
    session: Res<GameSession>,
    mut enemies: ParamSet<(
        Query<(Entity, &Transform, &EnemyArchetype), With<Enemy>>,
        Query<(&mut Enemy, &Transform, Option<&EnemyArchetype>)>,
    )>,
) {
    if session.finished {
        cue_clocks.clear();
        return;
    }
    if session.paused {
        return;
    }
    cue_clocks.retain(|entity, remaining| {
        *remaining -= controls.action_delta(*entity, time.delta_secs());
        enemies.p0().contains(*entity)
    });
    let healers: Vec<(Entity, Vec3, f32)> = enemies
        .p0()
        .iter()
        .filter_map(|(entity, transform, kind)| {
            let delta = controls.action_delta(entity, time.delta_secs());
            (kind.0 == HEALER
                && !controls.actions_blocked(entity)
                && (delta > 0.0 || time.delta_secs() <= 0.0))
                .then_some((entity, transform.translation, delta))
        })
        .collect();
    if healers.is_empty() {
        return;
    }
    for (mut enemy, transform, kind) in &mut enemies.p1() {
        if kind.is_some_and(|kind| kind.0 == HEALER) {
            continue;
        }
        if let Some((source, origin, delta)) = healers
            .iter()
            .find(|(_, position, _)| position.distance_squared(transform.translation) <= 12.25)
        {
            let before = enemy.hp;
            enemy.hp = (enemy.hp + enemy.max_hp * 0.02 * delta).min(enemy.max_hp);
            if enemy.hp > before && heal_cue_due(&mut cue_clocks, *source) {
                attack_cues.write(EnemyAttackCue {
                    source: *source,
                    origin: *origin,
                    target: transform.translation,
                    kind: EnemyAttackKind::Heal,
                    contact: 0.0,
                });
            }
        }
    }
}

fn commander_aura(
    mut commands: Commands,
    session: Res<GameSession>,
    mut enemies: ParamSet<(
        Query<
            (Entity, &Enemy, &Transform, &EliteAffix),
            (
                Without<BossEnemy>,
                Without<TrialEnemy>,
                Without<ArchiveEcho>,
            ),
        >,
        Query<
            (
                Entity,
                &mut Enemy,
                &Transform,
                Option<&mut CommanderAuraState>,
            ),
            (
                Without<BossEnemy>,
                Without<TrialEnemy>,
                Without<ArchiveEcho>,
            ),
        >,
    )>,
) {
    if session.paused || session.finished {
        return;
    }
    let commanders: Vec<(Entity, Vec3)> = enemies
        .p0()
        .iter()
        .filter(|(_, enemy, _, affix)| {
            enemy.hp > 0.0
                && affix.kind == EliteAffixKind::Commander
                && !affix.is_volatile_pending()
        })
        .map(|(entity, _, transform, _)| (entity, transform.translation))
        .collect();

    for (entity, mut enemy, transform, state) in &mut enemies.p1() {
        let active = commanders.iter().any(|(commander, position)| {
            *commander != entity && within_commander_aura(*position, transform.translation)
        });
        match state {
            Some(mut state) if state.active != active => {
                let health_fraction = (enemy.hp / enemy.max_hp.max(f32::EPSILON)).clamp(0.0, 1.0);
                enemy.max_hp = state.base_max_hp
                    * if active {
                        COMMANDER_AURA_MULTIPLIER
                    } else {
                        1.0
                    };
                enemy.hp = enemy.max_hp * health_fraction;
                state.active = active;
            }
            Some(_) => {}
            None => {
                let base_max_hp = enemy.max_hp;
                if active {
                    enemy.max_hp *= COMMANDER_AURA_MULTIPLIER;
                    enemy.hp *= COMMANDER_AURA_MULTIPLIER;
                }
                commands.entity(entity).insert(CommanderAuraState {
                    base_max_hp,
                    active,
                });
            }
        }
    }
}

fn within_commander_aura(commander: Vec3, target: Vec3) -> bool {
    planar_distance_squared(commander, target) <= COMMANDER_AURA_RADIUS * COMMANDER_AURA_RADIUS
}

/// Resources that scale damage between enemies and the hero.
#[derive(SystemParam)]
struct HeroDamageGuards<'w> {
    market_effects: Res<'w, MarketEffects>,
    bond_runtime: ResMut<'w, BondRuntime>,
    encounters: ResMut<'w, EncounterState>,
}

#[allow(clippy::too_many_arguments)]
fn tick_elite_affixes(
    mut commands: Commands,
    mut attack_cues: MessageWriter<EnemyAttackCue>,
    time: Res<Time>,
    mut session: ResMut<GameSession>,
    mut archive: ResMut<ArchiveState>,
    mut trial: ResMut<TrialState>,
    mut gold_trial: ResMut<GoldChallengeState>,
    mut build: ResMut<PlayerBuild>,
    mut vitals: ResMut<HeroVitals>,
    guards: HeroDamageGuards,
    mut field: Field,
    hero_query: Query<&Transform, (With<Hero>, Without<Enemy>)>,
    mut enemies: Query<
        (
            Entity,
            &mut Enemy,
            &Transform,
            &mut EliteAffix,
            Option<&TrialEnemy>,
            Option<&BossEnemy>,
            Option<&super::encounter_bosses::EncounterBoss>,
            Option<&EnemyArchetype>,
            Option<&ArchiveEcho>,
            Option<&CommanderAuraState>,
        ),
        (With<Enemy>, Without<Hero>, Without<Projectile>),
    >,
) {
    let HeroDamageGuards {
        market_effects,
        mut bond_runtime,
        mut encounters,
    } = guards;
    if session.paused || session.finished {
        return;
    }
    let delta = time.delta_secs();
    for (
        entity,
        mut enemy,
        transform,
        mut affix,
        trial_enemy,
        boss_enemy,
        adventure_boss,
        archetype,
        archive_echo,
        commander_state,
    ) in &mut enemies
    {
        if affix.is_volatile_pending() {
            let position = transform.translation;
            affix.volatile_remaining = (affix.volatile_remaining - delta).max(0.0);
            if affix.volatile_remaining > 0.0 {
                let filled = 1.0 - affix.volatile_remaining / VOLATILE_WARNING_SECONDS;
                field.fx.warn(position, VOLATILE_BLAST_RADIUS, filled);
                continue;
            }
            attack_cues.write(EnemyAttackCue {
                source: entity,
                origin: position,
                target: position,
                kind: EnemyAttackKind::Burst,
                contact: 0.0,
            });
            show_affix(&mut field.fx, position, EliteAffixKind::Volatile);
            if let Ok(hero) = hero_query.single()
                && vitals.can_be_targeted()
                && planar_distance_squared(hero.translation, position)
                    <= VOLATILE_BLAST_RADIUS * VOLATILE_BLAST_RADIUS
            {
                let damage = enemy.damage
                    * commander_aura_multiplier(commander_state)
                    * encounters.enemy_damage_multiplier()
                    * VOLATILE_DAMAGE_MULTIPLIER;
                bond_runtime.take_physical_damage(&mut vitals, damage);
                vitals.struck_by = Some(super::Foe::Horde(archetype.map_or(0, |kind| kind.0)));
            }
            enemy.hp = 0.0;
            settle_enemy_defeat(
                &mut commands,
                &mut field,
                &mut session,
                &mut archive,
                &mut trial,
                &mut gold_trial,
                &mut build,
                &mut vitals,
                &market_effects,
                &mut encounters,
                false,
                entity,
                &enemy,
                position,
                trial_enemy,
                boss_enemy,
                adventure_boss,
                archetype,
                archive_echo,
            );
            continue;
        }

        if refresh_bulwark_shield(&enemy, &mut affix, delta) {
            show_affix(
                &mut field.fx,
                transform.translation,
                EliteAffixKind::Bulwark,
            );
        }
    }
}

fn refresh_bulwark_shield(enemy: &Enemy, affix: &mut EliteAffix, delta: f32) -> bool {
    if affix.kind != EliteAffixKind::Bulwark {
        return false;
    }
    affix.shield_remaining -= delta.max(0.0);
    if affix.shield_remaining > 0.0 {
        return false;
    }
    while affix.shield_remaining <= 0.0 {
        affix.shield_remaining += BULWARK_SHIELD_INTERVAL;
    }
    affix.shield = enemy.max_hp * BULWARK_SHIELD_FRACTION;
    true
}

fn planar_distance_squared(left: Vec3, right: Vec3) -> f32 {
    Vec2::new(left.x - right.x, left.z - right.z).length_squared()
}

#[derive(SystemParam)]
struct AttackState<'w> {
    fusion: Option<ResMut<'w, super::hero_fusion::HeroFusion>>,
    rng: ResMut<'w, RunRng>,
    clock: ResMut<'w, AttackClock>,
    volley_runtime: ResMut<'w, AttackVolleyRuntime>,
    bonds: ResMut<'w, BondRuntime>,
}
fn auto_attack(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    vitals: Res<HeroVitals>,
    build: Res<PlayerBuild>,
    attack_speed_modifier: Option<Res<HeroAttackSpeedModifier>>,
    mut basic_attacks: Option<ResMut<BasicAttackCounter>>,
    mut market_effects: ResMut<MarketEffects>,
    mut attack_aim: Option<ResMut<BasicAttackAim>>,
    state: AttackState,
    hero_query: Query<(Entity, &Transform), With<Hero>>,
    enemies: Query<
        (
            Entity,
            &Enemy,
            &Transform,
            Option<&BossEnemy>,
            Option<&super::encounter_bosses::EncounterBoss>,
            Option<&ArchiveEcho>,
            Option<&TrialEnemy>,
            Option<&EnemyArchetype>,
            Option<&EliteAffix>,
        ),
        With<Enemy>,
    >,
) {
    let AttackState {
        mut fusion,
        mut rng,
        mut clock,
        mut volley_runtime,
        mut bonds,
    } = state;
    volley_runtime.resolved_this_frame = 0;
    if let Some(aim) = attack_aim.as_deref_mut() {
        aim.0 = None;
    }
    if session.finished || !vitals.can_act() {
        volley_runtime.pending = 0;
        if let Some(fusion) = fusion.as_deref_mut() {
            fusion.clear_pending_fallback();
        }
        return;
    }
    if session.paused {
        return;
    }
    let Ok((hero_entity, hero)) = hero_query.single() else {
        volley_runtime.pending = 0;
        return;
    };
    let attacks_per_second = effective_basic_attack_rate(
        build.attacks_per_second,
        attack_speed_modifier
            .as_deref()
            .map_or(1.0, |modifier| modifier.0),
    );
    clock
        .0
        .set_duration(std::time::Duration::from_secs_f32(1.0 / attacks_per_second));
    clock.0.tick(time.delta());
    let raw_volley_count = clock.0.times_finished_this_tick();
    let previous_pending = volley_runtime.pending;
    let available = previous_pending.saturating_add(u64::from(raw_volley_count));
    let planned_volley_count = available.min(u64::from(MAX_ATTACK_CATCH_UP_VOLLEYS)) as u32;
    let mut target: Option<(u8, f32, Entity, Vec3)> = None;
    let mut target_positions = Vec::new();
    let weapon = basic_attacks::weapon(vitals.kind);
    let class_stats = basic_attacks::class_basic_stats(vitals.kind, vitals.level, &build);
    let attack_range = class_stats.range;
    let range_squared = attack_range * attack_range;
    for (entity, enemy, enemy_transform, boss, adventure, archive, trial, archetype, affix) in
        &enemies
    {
        if enemy.hp <= 0.0
            || affix.is_some_and(|affix| affix.is_volatile_pending())
            || enemy_transform.translation.x > ENTRANCE
        {
            continue;
        }
        target_positions.push((entity, enemy_transform.translation));
        let dist_sq = hero
            .translation
            .distance_squared(enemy_transform.translation);
        if dist_sq > range_squared {
            continue;
        }
        let tier = target_priority(
            archive.is_some(),
            boss.is_some() || adventure.is_some(),
            trial.is_some(),
            archetype.map(|archetype| archetype.0),
        );
        let within_tier_score = if tier <= 1 {
            dist_sq
        } else {
            enemy_transform.translation.x
        };
        let candidate = (tier, within_tier_score, entity, enemy_transform.translation);
        // Preserve tier/front priority, but resolve equal fronts by visible
        // proximity/coordinates before unrelated render-entity allocation.
        if target.is_none_or(|current| {
            candidate.0 < current.0
                || (candidate.0 == current.0
                    && (candidate.1 < current.1
                        || (candidate.1 == current.1
                            && hero
                                .translation
                                .distance_squared(candidate.3)
                                .total_cmp(&hero.translation.distance_squared(current.3))
                                .then_with(|| candidate.3.z.total_cmp(&current.3.z))
                                .then_with(|| candidate.3.x.total_cmp(&current.3.x))
                                .then_with(|| candidate.3.y.total_cmp(&current.3.y))
                                .then_with(|| candidate.2.to_bits().cmp(&current.2.to_bits()))
                                .is_lt())))
        }) {
            target = Some(candidate);
        }
    }
    // Completed legacy-only opportunities share the four-hit cadence, but
    // never increment native volley counters or trigger native attack procs.
    if let Some(fusion) = fusion.as_deref_mut() {
        let candidates: Vec<_> = HeroKind::ALL
            .into_iter()
            .filter(|kind| fusion.has(*kind) && !basic_attacks::weapon(*kind).melee())
            .filter_map(|kind| {
                let range = basic_attacks::class_basic_stats(kind, vitals.level, &build).range;
                target_positions
                    .iter()
                    .filter(|(_, position)| {
                        position.distance_squared(hero.translation) <= range * range
                    })
                    .min_by(|a, b| {
                        a.1.distance_squared(hero.translation)
                            .total_cmp(&b.1.distance_squared(hero.translation))
                            .then_with(|| a.0.to_bits().cmp(&b.0.to_bits()))
                    })
                    .map(|(entity, _)| (kind, *entity))
            })
            .collect();
        for kind in fusion.fallback_echoes(
            raw_volley_count,
            target.is_some(),
            |kind| candidates.iter().any(|(candidate, _)| *candidate == kind),
            MAX_ATTACK_CATCH_UP_VOLLEYS.saturating_sub(if target.is_some() {
                planned_volley_count
            } else {
                0
            }),
        ) {
            let (_, entity) = candidates
                .iter()
                .find(|(candidate, _)| *candidate == kind)
                .unwrap();
            commands.spawn(super::hero_fusion::FusionRequest {
                hero: hero_entity,
                kind,
                target: *entity,
                damage: build.attack_damage,
                speed: build.projectile_speed,
            });
        }
    }
    let Some((_, _, target_entity, target)) = target else {
        volley_runtime.pending = 0;
        return;
    };
    if planned_volley_count == 0 {
        return;
    };

    let mut archer_targets = target_positions.clone();
    archer_targets
        .retain(|(_, position)| position.distance_squared(hero.translation) <= range_squared);
    archer_targets.sort_by(|a, b| {
        (a.0 != target_entity)
            .cmp(&(b.0 != target_entity))
            .then_with(|| {
                a.1.distance_squared(hero.translation)
                    .total_cmp(&b.1.distance_squared(hero.translation))
            })
            .then_with(|| a.0.to_bits().cmp(&b.0.to_bits()))
    });
    let backlog_volley_count = previous_pending.min(u64::from(planned_volley_count)) as u32;
    let new_volley_count = planned_volley_count - backlog_volley_count;
    volley_runtime.pending = available - u64::from(planned_volley_count);

    for volley_index in 0..planned_volley_count {
        // Roll once for the scheduled volley: bonus attacks use the same weapon
        // and on-attack effects, but can never roll another bonus attack.
        let chance = bonds.extra_attack_chance();
        let extra = chance > 0.0 && rng.unit() < chance;
        for _ in 0..=u32::from(extra) {
            if market_effects.record_basic_attack() {
                for (entity, position) in
                    storm_coil_targets(target_entity, target, &target_positions)
                {
                    let strike = strike_at(
                        &mut commands,
                        position,
                        build.attack_damage * 0.60,
                        0.30,
                        0,
                        DamageProfile::new(DamageElement::Storm, DamageClass::Attack)
                            .as_market_proc(),
                    );
                    restrict_projectile_to_target(&mut commands, strike, entity);
                }
            }

            let base_direction = (target - hero.translation).normalize_or_zero();
            let shot_count = if weapon == basic_attacks::BasicWeapon::Crossbow {
                class_stats
                    .shots
                    .min(archer_targets.len().min(usize::from(u8::MAX)) as u8)
            } else {
                class_stats.shots
            };
            if weapon.melee() {
                commands.spawn(PendingSwing {
                    hero: hero_entity,
                    target: target_entity,
                    kind: vitals.kind,
                    direction: base_direction,
                    damage: build.attack_damage,
                    hit_limit: class_stats.cleave_targets + bonds.melee_cleave(),
                    remaining: basic_attacks::swing_windup(
                        vitals.kind,
                        clock.0.duration().as_secs_f32(),
                    ),
                });
            }
            for i in 0..if weapon.melee() { 0 } else { shot_count } {
                let spread_index = i as f32 - (shot_count as f32 - 1.0) * 0.5;
                let spread = spread_index * 0.14;
                let direction = if weapon == basic_attacks::BasicWeapon::Crossbow {
                    archer_targets.get(usize::from(i)).map_or_else(
                        || Quat::from_rotation_y(spread) * base_direction,
                        |(_, position)| (*position - hero.translation).normalize_or(Vec3::X),
                    )
                } else {
                    Quat::from_rotation_y(spread) * base_direction
                };
                let shot = ranged_release::NativeShot {
                    kind: vitals.kind,
                    level: vitals.level,
                    direction,
                    damage: build.attack_damage,
                    speed: build.projectile_speed,
                    pierce: build.pierce,
                    bounces: class_stats.bounces,
                };
                let is_new_completion = volley_index >= backlog_volley_count;
                let travel =
                    if is_new_completion && (raw_volley_count > 1 || backlog_volley_count > 0) {
                        Some(catch_up_volley_travel_seconds(
                            &clock,
                            raw_volley_count,
                            volley_index - backlog_volley_count,
                            time.delta_secs(),
                        ))
                    } else {
                        None
                    };
                // This whole frame already belongs to the shot; shots that catch up keep their own age.
                let age = travel.unwrap_or(time.delta_secs());
                commands.spawn(ranged_release::PendingRangedShot::new(
                    hero_entity,
                    shot,
                    clock.0.duration().as_secs_f32().clamp(0.03, 0.45)
                        * ranged_release::release_phase(vitals.kind)
                        - age,
                ));
            }
            // Archery is a supporting volley. An empty quiver never stops the native weapon.
            if bonds.archery_active() && bonds.arrows_remaining > 0 {
                for i in 0..build.multishot.max(1) {
                    let direction = Quat::from_rotation_y(
                        (i as f32 - (build.multishot.max(1) as f32 - 1.) * 0.5) * 0.14,
                    ) * base_direction;
                    let lane = hero.translation + Vec3::Y * 0.65;
                    let mut arrow = commands.spawn((
                        Transform::from_translation(lane).looking_to(direction, Vec3::Y),
                        Projectile {
                            velocity: direction * build.projectile_speed,
                            damage: build.attack_damage,
                            radius: 0.3,
                            remaining_hits: build.pierce,
                            lifetime: 1.4,
                        },
                        DamageProfile::PHYSICAL_ATTACK.as_arrow(),
                        missiles::Missile::new(missiles::Kind::Arrow, DamageElement::Physical, 0.8)
                            .leaving(lane + Vec3::Y * 0.7, lane),
                    ));
                    if build.ricochet > 0 {
                        arrow.insert(basic_attacks::Ricochet::new(build.ricochet.min(4)));
                    }
                }
                bonds.consume_arrow();
            }
            if let Some(attacks) = basic_attacks.as_deref_mut() {
                attacks.0 = attacks.0.wrapping_add(1);
            }
            super::basic_relics::on_attack(
                &mut commands,
                target,
                build.attack_damage,
                vitals.spell_power(),
            );
            if let Some(fusion) = fusion.as_deref_mut()
                && let Some(kind) = fusion.on_attack(vitals.kind)
            {
                commands.spawn(super::hero_fusion::FusionRequest {
                    hero: hero_entity,
                    kind,
                    target: target_entity,
                    damage: build.attack_damage,
                    speed: build.projectile_speed,
                });
            }
            if let Some(aim) = attack_aim.as_deref_mut() {
                aim.0 = Some(target);
            }
            volley_runtime.resolved_this_frame =
                volley_runtime.resolved_this_frame.saturating_add(1);
        }
    }

    debug_assert!(new_volley_count <= raw_volley_count);
}

fn storm_coil_targets(
    primary: Entity,
    primary_position: Vec3,
    candidates: &[(Entity, Vec3)],
) -> Vec<(Entity, Vec3)> {
    let mut nearby: Vec<(Entity, Vec3, f32)> = candidates
        .iter()
        .filter_map(|(entity, position)| {
            let distance = planar_distance_squared(primary_position, *position);
            (*entity != primary && distance <= 5.5_f32.powi(2))
                .then_some((*entity, *position, distance))
        })
        .collect();
    nearby.sort_by(|left, right| {
        left.2
            .total_cmp(&right.2)
            .then_with(|| left.0.to_bits().cmp(&right.0.to_bits()))
    });
    let mut targets = Vec::with_capacity(3);
    targets.push((primary, primary_position));
    targets.extend(
        nearby
            .into_iter()
            .take(2)
            .map(|(entity, position, _)| (entity, position)),
    );
    targets
}

/// Something that happens at a place at once: it is not seen flying.
pub(crate) fn strike_at(
    commands: &mut Commands,
    position: Vec3,
    damage: f32,
    radius: f32,
    remaining_hits: u8,
    profile: DamageProfile,
) -> Entity {
    commands
        .spawn((
            Transform::from_translation(position + Vec3::Y * 0.18),
            Projectile {
                velocity: Vec3::ZERO,
                damage,
                radius,
                remaining_hits,
                lifetime: 0.12,
            },
            profile,
        ))
        .id()
}

/// Feed an already validated weapon contact into the authoritative damage pipeline.
/// This carrier has no mesh, travel or area reach and can hit only its chosen enemy.
pub(crate) fn queue_melee_contact(
    commands: &mut Commands,
    target: Entity,
    position: Vec3,
    damage: f32,
) -> Entity {
    commands
        .spawn((
            Transform::from_translation(position),
            Projectile {
                velocity: Vec3::ZERO,
                damage,
                radius: 0.01,
                remaining_hits: 0,
                lifetime: 0.01,
            },
            DamageProfile::PHYSICAL_ATTACK.as_melee(),
            ProjectileTarget(target),
        ))
        .id()
}

pub(crate) fn restrict_projectile_to_target(
    commands: &mut Commands,
    projectile: Entity,
    target: Entity,
) {
    commands.entity(projectile).insert(ProjectileTarget(target));
}

const fn target_priority(archive: bool, boss: bool, trial: bool, archetype: Option<u8>) -> u8 {
    if archive {
        0
    } else if boss {
        1
    } else if trial {
        2
    } else if matches!(archetype, Some(4)) {
        3
    } else {
        4
    }
}

fn move_projectiles(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    targets: Query<(&Enemy, &Transform, Option<&EliteAffix>), Without<Projectile>>,
    mut projectiles: Query<
        (
            Entity,
            &mut Projectile,
            &mut Transform,
            Option<&ProjectileFirstFrameTravel>,
            Option<&basic_attacks::Ricochet>,
        ),
        With<Projectile>,
    >,
) {
    if session.paused || session.finished {
        return;
    }
    let delta = time.delta_secs().max(0.0);
    for (entity, mut projectile, mut transform, first_frame, ricochet) in &mut projectiles {
        if let Some(target) = ricochet.and_then(|bounce| bounce.target) {
            let Ok((enemy, target, affix)) = targets.get(target) else {
                commands.entity(entity).try_despawn();
                continue;
            };
            if enemy.hp <= 0.0 || affix.is_some_and(|affix| affix.is_volatile_pending()) {
                commands.entity(entity).try_despawn();
                continue;
            }
            let direction = (target.translation - transform.translation).normalize_or(Vec3::X);
            projectile.velocity = direction * projectile.velocity.length();
            transform.look_to(direction, Vec3::Y);
        }
        let simulation_seconds = first_frame.map_or(delta, |travel| travel.0.clamp(0.0, delta));
        let travel_seconds = simulation_seconds.min(projectile.lifetime.max(0.0));
        transform.translation += projectile.velocity * travel_seconds;
        projectile.lifetime -= simulation_seconds;
    }
}

fn segment_sphere_hit_progress(start: Vec3, end: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let segment = end - start;
    let length_squared = segment.length_squared();
    if length_squared <= f32::EPSILON {
        return (end.distance_squared(center) <= radius.max(0.0).powi(2)).then_some(0.0);
    }
    let offset = start - center;
    let radius_squared = radius.max(0.0).powi(2);
    let offset_from_surface = offset.length_squared() - radius_squared;
    if offset_from_surface <= 0.0 {
        return Some(0.0);
    }
    let projected = offset.dot(segment);
    let discriminant = projected * projected - length_squared * offset_from_surface;
    if discriminant < 0.0 {
        return None;
    }
    let root = discriminant.sqrt();
    let entry = (-projected - root) / length_squared;
    let exit = (-projected + root) / length_squared;
    (exit >= 0.0 && entry <= 1.0).then_some(entry.clamp(0.0, 1.0))
}

fn apply_enemy_damage(
    enemy: &mut Enemy,
    mut affix: Option<&mut EliteAffix>,
    damage: f32,
) -> DamageResolution {
    if affix
        .as_deref()
        .is_some_and(|affix| affix.is_volatile_pending())
    {
        return DamageResolution::new(DamageOutcome::Pending, 0.0, 0.0);
    }

    let mut remaining = damage.max(0.0);
    let mut absorbed = 0.0;
    if let Some(affix) = affix.as_deref_mut()
        && affix.shield > 0.0
    {
        absorbed = remaining.min(affix.shield);
        affix.shield -= absorbed;
        remaining -= absorbed;
    }
    if remaining <= 0.0 {
        return DamageResolution::new(DamageOutcome::Alive, 0.0, absorbed);
    }

    let hp_before = enemy.hp.max(0.0);
    let hp_damage = remaining.min(hp_before);
    enemy.hp -= remaining;
    if enemy.hp > 0.0 {
        return DamageResolution::new(DamageOutcome::Alive, hp_damage, absorbed);
    }
    let Some(affix) = affix else {
        return DamageResolution::new(DamageOutcome::Defeated, hp_damage, absorbed);
    };
    let outcome = match affix.kind {
        EliteAffixKind::Regeneration if !affix.regenerated => {
            affix.regenerated = true;
            enemy.hp = enemy.max_hp * REGENERATION_HEALTH_FRACTION;
            DamageOutcome::Regenerated
        }
        EliteAffixKind::Volatile => {
            affix.volatile_remaining = VOLATILE_WARNING_SECONDS;
            // Keeping a positive sentinel prevents healing and targeting systems
            // from treating the warning entity as already settled.
            enemy.hp = f32::EPSILON;
            DamageOutcome::VolatileStarted
        }
        _ => DamageOutcome::Defeated,
    };
    DamageResolution::new(outcome, hp_damage, absorbed)
}

#[allow(clippy::too_many_arguments)]
fn settle_enemy_defeat(
    commands: &mut Commands,
    field: &mut Field,
    session: &mut GameSession,
    archive: &mut ArchiveState,
    trial: &mut TrialState,
    gold_trial: &mut GoldChallengeState,
    build: &mut PlayerBuild,
    vitals: &mut HeroVitals,
    market_effects: &MarketEffects,
    encounters: &mut EncounterState,
    frost_mirror_kill: bool,
    enemy_entity: Entity,
    enemy: &Enemy,
    position: Vec3,
    trial_enemy: Option<&TrialEnemy>,
    boss_enemy: Option<&BossEnemy>,
    adventure_boss: Option<&super::encounter_bosses::EncounterBoss>,
    archetype: Option<&EnemyArchetype>,
    archive_echo: Option<&ArchiveEcho>,
) {
    field.roster.fell(commands, enemy_entity);
    let reward_before = (session.gold, session.xp);
    if archive_echo.is_some() {
        commands.queue(clear_projectiles);
        archive.resolve(session, ArchiveOutcome::Captured);
    } else if let Some(challenge) = trial_enemy {
        match challenge.kind {
            ChallengeKind::Tower => {
                complete_tower_challenge(
                    challenge.level,
                    challenge.reward,
                    session,
                    trial,
                    build,
                    vitals,
                );
            }
            ChallengeKind::Gold => {
                complete_gold_target(challenge.level, challenge.reward, session, gold_trial);
            }
        }
    } else if let Some(adventure) = adventure_boss {
        let index = adventure.index;
        commands.queue(move |world: &mut World| {
            super::encounter_bosses::successful_defeat(world, enemy_entity, index);
        });
    } else if let Some(boss) = boss_enemy {
        // Forced March pays the marched boss one and a half times.
        let xp = encounters.boss_reward(boss.index, enemy.xp);
        session.xp = session
            .xp
            .saturating_add(xp_with_efficiency(xp, session.xp_multiplier));
        session.wood += encounters.boss_reward(boss.index, enemy.wood);
        session.gold += encounters.boss_reward(boss.index, enemy.gold);
        session.kills +=
            encounters.kill_credit(encounters.boss_reward(boss.index, enemy.kill_credit));
        session.total_kills += 1;
        session.bosses_defeated = session.bosses_defeated.max(boss.index + 1);
        encounters.bank_for_boss(boss.index);
        if boss.index == 4 {
            session.save_active = true;
            session.save_remaining = 60.0;
        }
    } else {
        session.xp = session
            .xp
            .saturating_add(xp_with_efficiency(enemy.xp, session.xp_multiplier));
        session.wood += enemy.wood;
        session.gold += enemy.gold;
        session.kills += encounters.kill_credit(enemy.kill_credit);
        session.total_kills += 1;
    }
    let gold = session.gold.saturating_sub(reward_before.0);
    let xp = session.xp.saturating_sub(reward_before.1);
    if gold > 0 || xp > 0 {
        let great = boss_enemy.is_some() || trial_enemy.is_some();
        field.fx.loot(position, gold, xp, great);
    }
    if trial_enemy.is_none() && boss_enemy.is_none() && archetype.is_some_and(|kind| kind.0 == 9) {
        enqueue_or_spawn_splitlings(commands, field, position, 3);
    }
    if frost_mirror_kill && market_effects.frost_mirror_enabled() {
        field.fx.blast(position, 3.0, DamageElement::Frost);
        strike_at(
            commands,
            position,
            frost_mirror_damage(market_effects.effective_spell_power(vitals.spell_power())),
            3.0,
            u8::MAX,
            DamageProfile::new(DamageElement::Frost, DamageClass::Reaction).as_market_proc(),
        );
    }
}

fn frost_mirror_damage(effective_spell_power: f32) -> f32 {
    80.0 + 0.5 * effective_spell_power
}

fn xp_with_efficiency(base_xp: u32, multiplier: f32) -> u32 {
    (base_xp as f32 * multiplier.max(0.0)).round() as u32
}

pub(crate) fn clear_projectiles(world: &mut World) {
    let mut projectiles =
        world.query_filtered::<Entity, Or<(With<Projectile>, With<HostileShot>)>>();
    for projectile in projectiles.iter(world).collect::<Vec<_>>() {
        world.despawn(projectile);
    }
}

/// An affix does what it is for.
fn show_affix(fx: &mut Fx, at: Vec3, kind: EliteAffixKind) {
    match kind {
        EliteAffixKind::Volatile => {
            fx.blast(at, VOLATILE_BLAST_RADIUS, DamageElement::Flame);
            fx.flare(at + Vec3::Y, 8.0, Vec3::new(2.4, 0.8, 0.15), 0.5);
        }
        EliteAffixKind::Regeneration => fx.mend(at, 1.2, 14),
        _ => {
            let steel = Vec3::new(0.55, 0.75, 1.0);
            fx.shock(at, 1.7, steel);
            fx.sparks(at + Vec3::Y, Vec3::Y, steel, 8, 0.8);
        }
    }
}

fn projectile_hits(
    mut commands: Commands,
    frame: ProjectileHitFrame,
    mut ledger: ResMut<DamageLedger>,
    mut archive: ResMut<ArchiveState>,
    mut trial: ResMut<TrialState>,
    mut gold_trial: ResMut<GoldChallengeState>,
    mut build: ResMut<PlayerBuild>,
    mut vitals: ResMut<HeroVitals>,
    mut rng: ResMut<RunRng>,
    mut bond_runtime: ResMut<BondRuntime>,
    skill_runtime: Res<SkillRuntime>,
    market_effects: Res<MarketEffects>,
    mut field: Field,
    mut projectiles: Query<
        (
            Entity,
            &mut Projectile,
            &mut Transform,
            Option<&DamageProfile>,
            Option<&mut ProjectileHitMemory>,
            Option<&ProjectileTarget>,
            Option<&ProjectileFirstFrameTravel>,
            Option<&super::hero_fusion::FusionAttack>,
            Option<&mut basic_attacks::Ricochet>,
        ),
        (With<Projectile>, Without<Hero>),
    >,
    mut enemies: Query<
        (
            Entity,
            &mut Enemy,
            &Transform,
            Option<&TrialEnemy>,
            Option<&BossEnemy>,
            Option<&super::encounter_bosses::EncounterBoss>,
            Option<&EnemyArchetype>,
            Option<&ArchiveEcho>,
            Option<&EnemyArmor>,
            Option<&mut EliteAffix>,
            Option<&TimedSpeedEffect>,
            Option<&Assault>,
            Option<&Stand>,
        ),
        Without<Projectile>,
    >,
) {
    let delta = frame.time.delta_secs().max(0.0);
    let hero_position = frame
        .heroes
        .iter()
        .next()
        .map(|transform| transform.translation);
    let mut session = frame.session;
    let mut encounters = frame.encounters;
    let mut hit_feedback = frame.hit_feedback;
    if session.paused || session.finished {
        return;
    }
    let collision_targets: Vec<(Entity, Vec3, bool)> = enemies
        .iter()
        .filter(|(_, enemy, ..)| enemy.hp > 0.0)
        .map(|(entity, enemy, transform, ..)| (entity, transform.translation, enemy.elite))
        .collect();
    let target_positions: Vec<(Entity, Vec3)> = collision_targets
        .iter()
        .map(|(entity, position, _)| (*entity, *position))
        .collect();
    for (
        outer_ordinal,
        (
            projectile_entity,
            mut projectile,
            mut projectile_transform,
            profile,
            mut hit_memory,
            target_lock,
            first_frame,
            fusion,
            mut ricochet,
        ),
    ) in (&mut projectiles).into_iter().enumerate()
    {
        let profile = profile.copied().unwrap_or(DamageProfile::PHYSICAL_ATTACK);
        let simulation_seconds = first_frame.map_or(delta, |travel| travel.0.clamp(0.0, delta));
        let travel_seconds =
            (projectile.lifetime + simulation_seconds).clamp(0.0, simulation_seconds);
        let sweep_start = projectile_transform.translation - projectile.velocity * travel_seconds;
        let projectile_radius = if profile.class == DamageClass::Spell {
            projectile.radius * market_effects.spell_area_multiplier()
        } else if profile.class == DamageClass::Reaction && profile.element.is_elemental() {
            projectile.radius * market_effects.element_reaction_area_multiplier()
        } else {
            projectile.radius
        };
        let mut collision_order: Vec<(f32, Entity, Vec3)> = collision_targets
            .iter()
            .filter_map(|(entity, position, elite)| {
                if target_lock.is_some_and(|target| target.0 != *entity) {
                    return None;
                }
                let already_hit = hit_memory
                    .as_deref()
                    .is_some_and(|memory| memory.enemies.contains(entity));
                if already_hit {
                    return None;
                }
                let hit_radius = projectile_radius + if *elite { 0.95 } else { 0.48 };
                segment_sphere_hit_progress(
                    sweep_start,
                    projectile_transform.translation,
                    *position,
                    hit_radius,
                )
                .map(|progress| (progress, *entity, *position))
            })
            .collect();
        // Entry time remains primary. Initially overlapping volumes share zero
        // entry time; prefer visible geometry before unrelated entity allocation.
        collision_order.sort_by(|left, right| {
            left.0
                .total_cmp(&right.0)
                .then_with(|| {
                    sweep_start
                        .distance_squared(left.2)
                        .total_cmp(&sweep_start.distance_squared(right.2))
                })
                .then_with(|| left.2.z.total_cmp(&right.2.z))
                .then_with(|| left.2.x.total_cmp(&right.2.x))
                .then_with(|| left.2.y.total_cmp(&right.2.y))
                .then_with(|| left.1.to_bits().cmp(&right.1.to_bits()))
        });
        let mut consumed = false;
        let mut first_frame_hits = HashSet::new();
        for (candidate_ordinal, (progress, ordered_enemy, _)) in
            collision_order.into_iter().enumerate()
        {
            let Ok((
                enemy_entity,
                mut enemy,
                enemy_transform,
                trial_enemy,
                boss_enemy,
                adventure_boss,
                archetype,
                archive_echo,
                armor,
                mut affix,
                speed_effect,
                assault,
                stand,
            )) = enemies.get_mut(ordered_enemy)
            else {
                continue;
            };
            let already_hit = hit_memory
                .as_deref()
                .is_some_and(|memory| memory.enemies.contains(&enemy_entity))
                || first_frame_hits.contains(&enemy_entity);
            if enemy.hp <= 0.0
                || affix
                    .as_deref()
                    .is_some_and(|affix| affix.is_volatile_pending())
                || already_hit
            {
                continue;
            }
            let hit_radius = projectile_radius + if enemy.elite { 0.95 } else { 0.48 };
            if segment_sphere_hit_progress(
                sweep_start,
                projectile_transform.translation,
                enemy_transform.translation,
                hit_radius,
            )
            .is_some()
            {
                if let Some(memory) = hit_memory.as_deref_mut() {
                    memory.enemies.insert(enemy_entity);
                } else {
                    first_frame_hits.insert(enemy_entity);
                }
                let direction = projectile
                    .velocity
                    .with_y(0.0)
                    .try_normalize()
                    .or_else(|| {
                        (enemy_transform.translation - hero_position?)
                            .with_y(0.0)
                            .try_normalize()
                    })
                    .unwrap_or(Vec3::ZERO);
                let on_the_shell = profile.element == DamageElement::Physical
                    && archetype.is_some_and(|kind| kind.0 == SHELL_GUARD)
                    && assault.is_some_and(|assault| assault.meets_front(direction));
                let frozen = skill_runtime.is_frozen(enemy_entity);
                let scaled_base_damage =
                    projectile.damage * bond_runtime.damage_multiplier(profile);
                let mut raw_damage = scaled_base_damage;
                let rng_before_crit = rng.state();
                let critical_roll = rng.unit();
                let rng_after_crit = rng.state();
                let crit_multiplier = critical_multiplier(
                    &bond_runtime,
                    market_effects.burns_can_crit(),
                    profile,
                    critical_roll,
                );
                let critical = crit_multiplier > 1.0;
                raw_damage *= crit_multiplier;
                raw_damage *= bond_runtime.target_damage_multiplier(
                    boss_enemy.is_some() || adventure_boss.is_some(),
                    trial_enemy.is_some_and(|trial| trial.kind == ChallengeKind::Tower),
                );
                if let Some(origin) = hero_position {
                    raw_damage *= bond_runtime
                        .distance_damage_multiplier(origin.distance(enemy_transform.translation));
                }
                raw_damage *=
                    market_outgoing_damage_multiplier(&market_effects, profile, &build, &vitals);
                raw_damage *= encounters.outgoing_damage_multiplier();
                raw_damage *= market_effects.chaos_damage_multiplier(&mut rng);
                if let Some(boss) = boss_enemy {
                    raw_damage *= super::bonds::boss_damage_multiplier_with_penetration(
                        profile,
                        BOSSES[usize::from(boss.index.min(4))].modifiers,
                        market_effects.spell_penetration(),
                    );
                }
                let damage = if profile.element == DamageElement::Physical {
                    physical_damage_after_armor(
                        raw_damage,
                        (armor.map_or(0.0, |armor| armor.0)
                            - market_effects.physical_penetration())
                        .max(0.0),
                        on_the_shell,
                    )
                } else {
                    raw_damage
                };
                let hp_before = enemy.hp;
                let through = stand.map_or(damage, |stand| stand.lets_through(&enemy, damage));
                let resolution = apply_enemy_damage(&mut enemy, affix.as_deref_mut(), through);
                ledger.record(profile, resolution.hp_damage + resolution.absorbed, damage);
                // Opt-in resolver observation only. The one critical RNG draw
                // above stays in its original position; trace arguments allocate
                // nothing and are evaluated only when this target is enabled.
                trace!(
                    target: "rogue_commander::projectile_hit",
                    outer_ordinal,
                    candidate_ordinal,
                    progress_bits = progress.to_bits(),
                    projectile = ?projectile_entity,
                    projectile_bits = projectile_entity.to_bits(),
                    enemy = ?enemy_entity,
                    enemy_bits = enemy_entity.to_bits(),
                    profile = ?profile,
                    base_damage = projectile.damage,
                    scaled_base_damage,
                    raw_damage,
                    final_damage = damage,
                    critical_roll,
                    critical_roll_bits = critical_roll.to_bits(),
                    crit_multiplier,
                    hp_before,
                    hp_after = enemy.hp,
                    hp_before_bits = hp_before.to_bits(),
                    hp_after_bits = enemy.hp.to_bits(),
                    hp_damage = resolution.hp_damage,
                    rng_before_crit,
                    rng_after_crit,
                    rng_after_resolution = rng.state(),
                    elapsed_bits = session.elapsed.to_bits(),
                    "PROJECTILE_HIT"
                );
                if resolution.hp_damage > 0.0 {
                    if let Some(fusion) = fusion {
                        super::hero_fusion::apply_contact(
                            &mut commands,
                            enemy_entity,
                            fusion.kind,
                            boss_enemy.is_some() || adventure_boss.is_some(),
                            speed_effect,
                        );
                    }
                    let share = market_effects.life_leech() + bond_runtime.life_leech();
                    let back = leech(resolution.hp_damage, share, vitals.max_health);
                    vitals.heal(back);
                }
                if profile.class == DamageClass::Attack
                    && !profile.market_proc
                    && market_effects.splash_ratio() > 0.0
                {
                    for (splash_target, splash_position) in
                        splash_targets(enemy_entity, enemy_transform.translation, &target_positions)
                    {
                        let strike = strike_at(
                            &mut commands,
                            splash_position,
                            projectile.damage * market_effects.splash_ratio(),
                            0.30,
                            0,
                            profile.as_market_proc(),
                        );
                        restrict_projectile_to_target(&mut commands, strike, splash_target);
                    }
                }
                if resolution.hp_damage > 0. {
                    let (echo, chain_count) = bond_runtime.spell_procs(profile, rng.unit());
                    let mut proc_targets = Vec::new();
                    if echo && enemy.hp > 0. {
                        proc_targets.push((enemy_entity, enemy_transform.translation));
                    }
                    proc_targets.extend(
                        splash_targets(
                            enemy_entity,
                            enemy_transform.translation,
                            &target_positions,
                        )
                        .into_iter()
                        .take(chain_count as usize),
                    );
                    for (target, position) in proc_targets {
                        let strike = strike_at(
                            &mut commands,
                            position,
                            projectile.damage,
                            0.2,
                            0,
                            profile.as_card_proc(),
                        );
                        restrict_projectile_to_target(&mut commands, strike, target);
                    }
                }
                if let Some(feedback) = hit_feedback.as_deref_mut()
                    && resolution.outcome != DamageOutcome::Pending
                {
                    feedback.push(HitEvent {
                        target: enemy_entity,
                        position: enemy_transform.translation,
                        direction,
                        element: profile.element,
                        weight: if boss_enemy.is_some() || adventure_boss.is_some() {
                            HitWeight::Boss
                        } else if enemy.elite {
                            HitWeight::Elite
                        } else {
                            HitWeight::Normal
                        },
                        amount: resolution.hp_damage,
                        critical,
                        killed: resolution.outcome == DamageOutcome::Defeated,
                    });
                }
                match resolution.outcome {
                    DamageOutcome::Regenerated => show_affix(
                        &mut field.fx,
                        enemy_transform.translation,
                        EliteAffixKind::Regeneration,
                    ),
                    DamageOutcome::Defeated => settle_enemy_defeat(
                        &mut commands,
                        &mut field,
                        &mut session,
                        &mut archive,
                        &mut trial,
                        &mut gold_trial,
                        &mut build,
                        &mut vitals,
                        &market_effects,
                        &mut encounters,
                        frozen && !profile.market_proc,
                        enemy_entity,
                        &enemy,
                        enemy_transform.translation,
                        trial_enemy,
                        boss_enemy,
                        adventure_boss,
                        archetype,
                        archive_echo,
                    ),
                    DamageOutcome::Alive
                    | DamageOutcome::VolatileStarted
                    | DamageOutcome::Pending => {}
                }
                if projectile.remaining_hits == 0 {
                    let origin = enemy_transform.translation;
                    let next = if ricochet
                        .as_deref()
                        .is_some_and(|bounce| bounce.remaining > 0)
                    {
                        let mut hit = first_frame_hits.clone();
                        if let Some(memory) = hit_memory.as_deref() {
                            hit.extend(memory.enemies.iter().copied());
                        }
                        let alive: Vec<_> = enemies
                            .iter()
                            .filter(|(_, enemy, _, _, _, _, _, _, _, affix, ..)| {
                                enemy.hp > 0.0
                                    && !affix
                                        .as_deref()
                                        .is_some_and(|affix| affix.is_volatile_pending())
                            })
                            .map(|(entity, _, transform, ..)| (entity, transform.translation))
                            .collect();
                        basic_attacks::next_ricochet_target(origin, &alive, &hit)
                    } else {
                        None
                    };
                    if let Some((target, position)) = next {
                        let bounce = ricochet.as_deref_mut().expect("active ricochet");
                        bounce.remaining -= 1;
                        bounce.bounces_used += 1;
                        bounce.target = Some(target);
                        projectile.damage *= basic_attacks::RICOCHET_DAMAGE_RATIO;
                        let speed = projectile.velocity.length().max(1.0);
                        let direction = (position - origin).normalize_or(Vec3::X);
                        projectile.velocity = direction * speed;
                        projectile.lifetime = basic_attacks::RICOCHET_RANGE / speed + 0.2;
                        projectile_transform.translation = origin + Vec3::Y * 0.25;
                        projectile_transform.look_to(direction, Vec3::Y);
                        break;
                    }
                    consumed = true;
                    break;
                }
                projectile.remaining_hits -= 1;
            }
        }
        if first_frame.is_some() {
            commands
                .entity(projectile_entity)
                .try_remove::<ProjectileFirstFrameTravel>();
        }
        if !consumed && hit_memory.is_none() && !first_frame_hits.is_empty() {
            commands
                .entity(projectile_entity)
                .try_insert(ProjectileHitMemory {
                    enemies: first_frame_hits,
                });
        }
        if consumed || projectile.lifetime <= 0.0 {
            commands.entity(projectile_entity).try_despawn();
        }
    }
}

pub(crate) fn effective_basic_attack_rate(base: f32, modifier: f32) -> f32 {
    (base * modifier).max(0.2)
}

fn physical_damage_after_armor(damage: f32, armor: f32, shell_guard_direct_hit: bool) -> f32 {
    let armor_multiplier = 100.0 / (100.0 + 5.0 * armor.max(0.0));
    damage * armor_multiplier * if shell_guard_direct_hit { 0.6 } else { 1.0 }
}

pub(crate) fn market_outgoing_damage_multiplier(
    effects: &MarketEffects,
    profile: DamageProfile,
    build: &PlayerBuild,
    vitals: &HeroVitals,
) -> f32 {
    let threefold = if profile.class == DamageClass::Reaction {
        1.0
    } else {
        effects.threefold_multiplier()
    };
    let elemental_secondary =
        if profile.class == DamageClass::Reaction && profile.element.is_elemental() {
            effects.element_reaction_multiplier()
        } else {
            1.0
        };
    threefold
        * elemental_secondary
        * effects.low_health_damage_multiplier(vitals)
        * effects.top_skill_multiplier(profile.skill_index, build)
        * effects.last_oath_damage_multiplier()
}

fn splash_targets(
    source: Entity,
    position: Vec3,
    candidates: &[(Entity, Vec3)],
) -> Vec<(Entity, Vec3)> {
    let mut nearby: Vec<(Entity, Vec3, f32)> = candidates
        .iter()
        .filter_map(|(entity, target_position)| {
            let distance = planar_distance_squared(position, *target_position);
            (*entity != source && distance <= 3.0_f32.powi(2)).then_some((
                *entity,
                *target_position,
                distance,
            ))
        })
        .collect();
    nearby.sort_by(|left, right| {
        left.2
            .total_cmp(&right.2)
            .then_with(|| left.1.z.total_cmp(&right.1.z))
            .then_with(|| left.1.x.total_cmp(&right.1.x))
            .then_with(|| left.1.y.total_cmp(&right.1.y))
            .then_with(|| left.0.to_bits().cmp(&right.0.to_bits()))
    });
    nearby
        .into_iter()
        .take(6)
        .map(|(entity, target_position, _)| (entity, target_position))
        .collect()
}

fn cast_active_skill(
    time: Res<Time>,
    session: Res<GameSession>,
    mut active: ResMut<ActiveSkill>,
    pressure: Option<Res<ElitePressure>>,
    hero_query: Query<&Transform, With<Hero>>,
    enemies: Query<(
        &Enemy,
        &Transform,
        Option<&EnemyArchetype>,
        Option<&ArchiveEcho>,
        Option<&EliteAffix>,
    )>,
) {
    let hero_position = hero_query.single().ok().map(|hero| hero.translation);
    let null_eye_nearby = hero_position.is_some_and(|hero| {
        enemies
            .iter()
            .any(|(enemy, transform, archetype, archive_echo, affix)| {
                enemy.hp > 0.0
                    && !affix.is_some_and(|affix| affix.is_volatile_pending())
                    && archive_echo.is_none()
                    && archetype.is_some_and(|kind| kind.0 == 10)
                    && hero.distance_squared(transform.translation) <= 20.25
            })
    });
    if active.remaining > 0.0 && !session.paused && !session.finished {
        active.remaining = (active.remaining
            - time.delta_secs()
                * ultimate_recovery_rate(null_eye_nearby)
                * pressure
                    .as_ref()
                    .map_or(1.0, |p| p.cooldown_recovery_multiplier()))
        .max(0.0);
    }
}

const fn ultimate_recovery_rate(null_eye_nearby: bool) -> f32 {
    if null_eye_nearby { 0.85 } else { 1.0 }
}

fn enqueue_or_spawn_splitlings(
    commands: &mut Commands,
    field: &mut Field,
    position: Vec3,
    logical_count: usize,
) {
    let physical_slots = splitling_physical_slots(field, logical_count);
    if physical_slots == 0
        || spawn_splitlings(commands, field, position, logical_count, physical_slots) == 0
    {
        field.roster.brood(position, logical_count);
    }
}

fn drain_splitling_backlog(commands: &mut Commands, field: &mut Field) {
    while let Some((position, logical_count)) = field.roster.next_brood() {
        let physical_slots = splitling_physical_slots(field, logical_count);
        if physical_slots == 0 {
            field.roster.brood_waits(position, logical_count);
            break;
        }
        if spawn_splitlings(commands, field, position, logical_count, physical_slots) == 0 {
            field.roster.brood_waits(position, logical_count);
            break;
        }
    }
}

fn splitling_physical_slots(field: &Field, logical_count: usize) -> usize {
    MAX_REGULAR_ENEMIES
        .saturating_sub(field.roster.horde())
        .min(field.roster.room())
        .min(logical_count)
        .min(3)
}

fn spawn_splitlings(
    commands: &mut Commands,
    field: &mut Field,
    position: Vec3,
    logical_count: usize,
    physical_slots: usize,
) -> usize {
    let physical_slots = physical_slots.min(logical_count).min(3);
    if physical_slots == 0 || logical_count == 0 {
        return 0;
    }
    let look = cast::look("gnawling");
    let bodies: Vec<_> = (0..physical_slots)
        .map(|slot| {
            let logical_count =
                logical_count / physical_slots + usize::from(slot < logical_count % physical_slots);
            let offset = (slot as f32 - (physical_slots as f32 - 1.0) * 0.5) * 0.65;
            let multiplier = logical_count as f32;
            (
                look,
                0.68 * (1.0 + (multiplier - 1.0) * 0.18),
                Vec3::new(position.x + 0.45, 0.0, position.z + offset),
            )
        })
        .collect();
    let Some(entities) = field.roster.admit(commands, Rank::Horde, &bodies) else {
        return 0;
    };
    for (slot, entity) in entities.iter().copied().enumerate() {
        let logical_count =
            logical_count / physical_slots + usize::from(slot < logical_count % physical_slots);
        let multiplier = logical_count as f32;
        commands.entity(entity).insert((
            Name::new(if logical_count > 1 {
                format!("SPLITLING · MERGED x{logical_count}")
            } else {
                "SPLITLING".to_owned()
            }),
            Enemy {
                hp: 22.0 * multiplier,
                max_hp: 22.0 * multiplier,
                speed: 3.2,
                damage: 3.0 * multiplier,
                xp: 0,
                wood: 0,
                gold: 0,
                kill_credit: 0,
                elite: false,
            },
            EnemyArchetype(1),
            EnemyArmor(0.0),
            EnemyBreachDamage(4.0 * multiplier),
        ));
    }
    entities.len()
}

pub(crate) fn reset_run(world: &mut World) {
    world.insert_resource(WaveSpawnRuntime::default());
    world.insert_resource(RaidWarning::default());
    world.insert_resource(ElitePressure::default());
    world.insert_resource(AttackVolleyRuntime::default());
}

#[cfg(test)]
#[path = "combat/tests.rs"]
mod tests;
