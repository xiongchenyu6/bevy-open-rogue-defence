use std::collections::BTreeMap;

use bevy::prelude::*;

use super::bonds::DamageElement;
use super::combat::CombatSet;
use super::content::{BOSSES, ENEMIES};
use super::figures::cast;
use super::fx::Show;
use super::missiles::HOSTILE;
use super::road_collision::PARAPET;
use super::roster::{Field, Rank};
use super::{
    BossEnemy, Core, Enemy, EnemyArchetype, EnemyAttackCue, EnemyAttackKind, GameSession, Hero,
};

mod dangers;
pub use dangers::{BossDangerShape, BossPhaseCue, BossTelegraph};

pub struct BossesPlugin;

impl Plugin for BossesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BossRuntime>()
            .add_message::<BossPhaseCue>()
            .add_systems(
                Update,
                (
                    register_bosses,
                    remove_defeated_bosses,
                    stand,
                    run_boss_mechanics,
                    sync_action_state,
                    dangers::tick_dangers,
                )
                    .chain()
                    .after(CombatSet),
            )
            .add_systems(PostUpdate, dangers::show_dangers.in_set(Show));
    }
}

/// The light of each lord of the rift, linear.
pub(crate) const COLOURS: [Vec3; 5] = [
    Vec3::new(1.0, 0.30, 0.04),
    Vec3::new(0.06, 0.66, 0.78),
    Vec3::new(0.62, 0.16, 0.95),
    Vec3::new(1.0, 0.72, 0.22),
    Vec3::new(0.46, 0.88, 0.12),
];

/// The life of a lord who comes up the road has this many parts, and each but the last holds until its time is over,
/// however hard he is struck: his blows are seen before he falls, and one has to get out of their way.
pub(crate) const PARTS: u8 = 4;
const PART_SECONDS: f32 = 9.0;

/// How long such a lord has stood on the road.
#[derive(Component, Debug, Clone, Copy, Default)]
pub(crate) struct Stand(f32);

impl Stand {
    /// The share of his life that nobody can take from him yet.
    fn floor(self) -> f32 {
        let over = (self.0 / PART_SECONDS).floor();
        (1.0 - (over + 1.0) / f32::from(PARTS)).max(0.0)
    }

    /// How much of a blow gets through.
    pub(crate) fn lets_through(self, enemy: &Enemy, damage: f32) -> f32 {
        damage.min((enemy.hp - enemy.max_hp * self.floor()).max(0.0))
    }

    /// Nothing hurts him until this part is over.
    pub(crate) fn holds(self, enemy: &Enemy) -> bool {
        let floor = self.floor();
        floor > 0.0 && enemy.hp <= enemy.max_hp * (floor + 0.0001)
    }
}

/// It goes on while he is frozen or stunned: whoever can hold him is not punished for it.
fn stand(time: Res<Time>, session: Res<GameSession>, mut lords: Query<&mut Stand>) {
    if session.still() {
        return;
    }
    for mut lord in &mut lords {
        lord.0 += time.delta_secs();
    }
}

/// The titan covers its leap in this time, at the end of its warning.
const LEAP_SECONDS: f32 = 0.24;

#[derive(Debug, Clone, Copy)]
struct BossProfile {
    first_cast_secs: f32,
    period_secs: f32,
    warning_secs: f32,
}

const BOSS_PROFILES: [BossProfile; 5] = [
    BossProfile {
        first_cast_secs: 3.0,
        period_secs: 8.0,
        warning_secs: 0.9,
    },
    BossProfile {
        first_cast_secs: 4.0,
        period_secs: 10.0,
        warning_secs: 1.1,
    },
    BossProfile {
        first_cast_secs: 4.0,
        period_secs: 9.0,
        warning_secs: 0.8,
    },
    BossProfile {
        first_cast_secs: 3.0,
        period_secs: 6.0,
        warning_secs: 1.0,
    },
    BossProfile {
        first_cast_secs: 3.0,
        period_secs: 7.0,
        warning_secs: 1.0,
    },
];

#[derive(Resource, Default)]
pub(crate) struct BossRuntime {
    // Multiple bosses may overlap when a previous timed boss is still alive.
    // Entity order keeps their state updates deterministic across processes;
    // HashMap iteration would otherwise depend on a randomized hasher.
    states: BTreeMap<Entity, BossState>,
}

impl BossRuntime {
    pub(crate) fn is_enraged(&self, boss: Entity) -> bool {
        self.states.get(&boss).is_some_and(|state| state.enraged)
    }

    pub(crate) fn action_locked(&self, boss: Entity) -> bool {
        self.states
            .get(&boss)
            .is_some_and(|state| state.pending.is_some() || state.recovery_remaining > 0.0)
    }
}

/// Presentation reads this snapshot of the real ability state; it owns no timer.
#[derive(Component, Debug, Clone, Copy)]
pub struct BossAction {
    pub stage: BossActionStage,
    pub remaining: f32,
    pub duration: f32,
    pub target: Vec3,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BossActionStage {
    Windup,
    Recovery,
}
fn recovery_seconds(index: usize) -> f32 {
    [0.85, 0.65, 0.70, 0.95, 0.80][index.min(4)]
}

fn sync_action_state(
    mut commands: Commands,
    runtime: Res<BossRuntime>,
    bosses: Query<Entity, With<BossEnemy>>,
    existing: Query<
        Entity,
        (
            With<BossAction>,
            Without<super::encounter_bosses::EncounterBoss>,
        ),
    >,
) {
    for entity in &existing {
        if !runtime.action_locked(entity) || !bosses.contains(entity) {
            commands.entity(entity).remove::<BossAction>();
        }
    }
    for entity in &bosses {
        let Some(state) = runtime.states.get(&entity) else {
            continue;
        };
        if let Some(pending) = state.pending {
            commands.entity(entity).insert(BossAction {
                stage: BossActionStage::Windup,
                remaining: pending.remaining_secs.max(0.0),
                duration: BOSS_PROFILES[usize::from(state.index)].warning_secs,
                target: pending.target,
            });
        } else if state.recovery_remaining > 0.0 {
            commands.entity(entity).insert(BossAction {
                stage: BossActionStage::Recovery,
                remaining: state.recovery_remaining,
                duration: recovery_seconds(usize::from(state.index)),
                target: state.recovery_target,
            });
        }
    }
}

#[derive(Debug)]
struct BossState {
    index: u8,
    age_secs: f32,
    casts_started: u32,
    pending: Option<PendingAbility>,
    recovery_remaining: f32,
    recovery_target: Vec3,
    base_speed: f32,
    base_damage: f32,
    action_speed_multiplier: f32,
    enrage_stacks: u8,
    entity: Entity,
    summon_count: usize,
    /// Seconds until it throws something at the commander again.
    throws_in: f32,
    enraged: bool,
}

#[derive(Debug, Clone, Copy)]
struct PendingAbility {
    remaining_secs: f32,
    origin: Vec3,
    target: Vec3,
    variant: u8,
}

/// Marks enemies created by boss mechanics so they do not consume one of the
/// 130 ordinary wave slots.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct BossSummon(pub(crate) Entity);

pub(crate) fn register_bosses(
    mut commands: Commands,
    mut new_bosses: Query<
        (
            Entity,
            &BossEnemy,
            &mut Enemy,
            Option<&super::encounter_bosses::EncounterBoss>,
        ),
        Added<BossEnemy>,
    >,
    mut runtime: ResMut<BossRuntime>,
) {
    for (entity, boss, mut enemy, adventure) in &mut new_bosses {
        let index = usize::from(boss.index.min(4));
        let modifiers = BOSSES[index].modifiers;
        let health_ratio = if enemy.max_hp > 0.0 {
            enemy.hp / enemy.max_hp
        } else {
            1.0
        };
        enemy.max_hp *= modifiers.max_hp_multiplier;
        enemy.hp = enemy.max_hp * health_ratio;
        enemy.speed *= modifiers.move_speed_multiplier;
        commands.entity(entity).insert(Name::new(adventure.map_or(
            BOSSES[index].name_en,
            |adventure| {
                super::encounter_bosses::ADVENTURE_BOSSES[usize::from(adventure.index)].name_en
            },
        )));
        runtime.states.insert(
            entity,
            BossState {
                index: index as u8,
                age_secs: 0.0,
                casts_started: 0,
                pending: None,
                recovery_remaining: 0.0,
                recovery_target: Vec3::ZERO,
                base_speed: enemy.speed,
                base_damage: enemy.damage,
                action_speed_multiplier: modifiers.attack_speed_multiplier,
                enrage_stacks: 0,
                entity,
                summon_count: 0,
                throws_in: 4.0,
                enraged: false,
            },
        );
    }
}

fn remove_defeated_bosses(living: Query<(), With<BossEnemy>>, mut runtime: ResMut<BossRuntime>) {
    runtime
        .states
        .retain(|entity, _| living.get(*entity).is_ok());
}

fn run_boss_mechanics(
    mut cues: MessageWriter<EnemyAttackCue>,
    mut phases: MessageWriter<BossPhaseCue>,
    mut commands: Commands,
    time: Res<Time>,
    controls: Res<super::skills::SkillRuntime>,
    mut session: ResMut<GameSession>,
    hero: Query<&Transform, (With<Hero>, Without<BossEnemy>)>,
    core: Query<&Transform, (With<Core>, Without<BossEnemy>)>,
    mut bosses: Query<
        (
            &BossEnemy,
            &mut Enemy,
            &mut Transform,
            Option<&super::combat::EnemyBreachDamage>,
            Option<&super::encounter_bosses::CampCombatant>,
        ),
        With<BossEnemy>,
    >,
    mut runtime: ResMut<BossRuntime>,
    mut field: Field,
    summons: Query<(&BossSummon, &Enemy), Without<BossEnemy>>,
) {
    if session.paused || session.finished || session.save_active {
        return;
    }
    let hero_position = hero.single().ok().map(|transform| transform.translation);
    let core_position = core.single().ok().map(|transform| transform.translation);
    let delta = time.delta_secs();

    for (entity, state) in &mut runtime.states {
        let Ok((boss, mut enemy, mut transform, breach, camp)) = bosses.get_mut(*entity) else {
            continue;
        };
        let hero_position = hero_position.filter(|position| {
            camp.is_none_or(|camp| position.xz().distance(camp.center.xz()) <= 6.0)
        });
        if camp.is_some() && hero_position.is_none() {
            continue;
        }
        let index = usize::from(boss.index.min(4));
        if index != usize::from(state.index) {
            continue;
        }
        if enemy.hp <= 0.0 {
            continue;
        }
        let delta = controls.action_delta(*entity, delta);
        if controls.actions_blocked(*entity) || (delta <= 0.0 && time.delta_secs() > 0.0) {
            continue;
        }
        if enter_second_phase(state, &enemy) {
            phases.write(BossPhaseCue {
                boss: *entity,
                index: index as u8,
                origin: transform.translation,
            });
        }
        state.summon_count = summons
            .iter()
            .filter(|(summon, enemy)| summon.0 == *entity && enemy.hp > 0.0)
            .count();
        let profile = BOSS_PROFILES[index];
        state.age_secs += delta;
        // Recovery consumes time inside the existing ability cycle. It never
        // adds a new cooldown or advances damage/ordinary attacks in parallel.
        if state.recovery_remaining > 0.0 {
            state.recovery_remaining = (state.recovery_remaining - delta).max(0.0);
            if state.recovery_remaining > 0.0 {
                continue;
            }
        }

        if index == 4 {
            let desired_stacks = green_regent_enrage_stacks(state.age_secs);
            if desired_stacks > state.enrage_stacks {
                state.enrage_stacks = desired_stacks;
                enemy.damage = state.base_damage * green_regent_damage_multiplier(desired_stacks);
                enemy.speed = state.base_speed * (1.0 + desired_stacks as f32 * 0.06);
                field.fx.shock(transform.translation, 4.5, COLOURS[index]);
                field.fx.flare(
                    transform.translation + Vec3::Y * 2.5,
                    8.0,
                    COLOURS[index] * 2.0,
                    0.6,
                );
            }
        }

        if let Some(mut pending) = state.pending.take() {
            pending.remaining_secs -= delta;
            if pending.remaining_secs > 0.0 {
                if index == 0 && pending.remaining_secs < LEAP_SECONDS {
                    let way = 1.0 - pending.remaining_secs / LEAP_SECONDS;
                    let to = super::combat::stop_at_live_gate(
                        &session,
                        core_position,
                        pending.origin,
                        pending.target,
                    );
                    let height = (way * std::f32::consts::PI).sin() * 1.1;
                    transform.translation = pending.origin.lerp(to, way).with_y(height);
                }
                state.pending = Some(pending);
                continue;
            }
            if !resolve_ability(
                &mut commands,
                &mut field,
                &mut session,
                state,
                &mut enemy,
                &mut transform,
                core_position,
                pending,
            ) {
                if pending.remaining_secs > -2.0 {
                    state.pending = Some(pending);
                }
            } else {
                state.recovery_remaining = recovery_seconds(index);
                state.recovery_target = pending.target;
            }
            continue;
        }

        state.throws_in -= delta;
        if state.throws_in <= 0.0
            && let Some(hero) = hero_position
            && transform.translation.xz().distance(hero.xz()) > 3.5
        {
            state.throws_in = if state.enraged { 3.4 } else { 4.8 };
            dangers::throw(
                &mut commands,
                *entity,
                index,
                transform.translation,
                hero,
                enemy.damage,
                state.enraged,
            );
        }

        let expected_casts = ability_cycles_elapsed(
            state.age_secs,
            profile.first_cast_secs,
            profile.period_secs / state.action_speed_multiplier.max(0.01),
        );
        if expected_casts <= state.casts_started {
            continue;
        }

        let variant = state.casts_started as u8;
        state.casts_started = state.casts_started.saturating_add(1);
        let target = warning_target(
            index,
            transform.translation,
            hero_position,
            core_position,
            variant,
        );
        // what makes it strike harder makes it break more of the wall as well
        let breach = breach.map_or(0.0, |breach| breach.0) * enemy.damage / state.base_damage;
        dangers::spawn_dangers(
            &mut commands,
            *entity,
            index,
            transform.translation,
            hero_position,
            core_position,
            &session,
            variant,
            state.enraged,
            (enemy.damage, breach),
            profile.warning_secs,
        );
        state.pending = Some(PendingAbility {
            remaining_secs: profile.warning_secs,
            origin: transform.translation,
            target,
            variant,
        });
        cues.write(EnemyAttackCue {
            source: *entity,
            origin: transform.translation,
            target: hero_position.unwrap_or(transform.translation - Vec3::X * 6.0),
            kind: match index {
                0 => EnemyAttackKind::Slam,
                3 => EnemyAttackKind::Beam,
                _ => EnemyAttackKind::Burst,
            },
            contact: profile.warning_secs,
        });

        if index == 1 {
            enemy.speed = state.base_speed * 0.22;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_ability(
    commands: &mut Commands,
    field: &mut Field,
    session: &mut GameSession,
    state: &mut BossState,
    enemy: &mut Enemy,
    transform: &mut Transform,
    core_position: Option<Vec3>,
    pending: PendingAbility,
) -> bool {
    let index = usize::from(state.index);
    let colour = COLOURS[index];
    match index {
        0 => {
            transform.translation = super::combat::stop_at_live_gate(
                session,
                core_position,
                pending.origin,
                pending.target,
            )
            .with_y(0.0);
            let here = transform.translation;
            if core_position.is_some_and(|core| core.distance(here) <= 6.0) {
                session.core_hp = (session.core_hp - 32.0).max(0.0);
            }
            field.fx.blast(here, 3.6, DamageElement::Flame);
            field
                .fx
                .rubble(here, Vec3::Y, 14, 0.42, Vec3::new(0.34, 0.27, 0.22));
        }
        1 => {
            enemy.speed = state.base_speed;
            enemy.hp = (enemy.hp + enemy.max_hp * 0.08).min(enemy.max_hp);
            field.fx.splash(transform.translation, 2.6, colour);
            field.fx.mend(transform.translation, 2.6, 12);
        }
        2 => {
            let from = transform.translation;
            let to = super::combat::stop_at_live_gate(session, core_position, from, pending.target)
                .with_y(0.0);
            if !spawn_pressure_wave(
                commands,
                field,
                (state.entity, to),
                boss_summon_count(index, state.enraged, state.summon_count),
                3,
                session.wave,
            ) {
                return false;
            }
            transform.translation = to;
            // it goes up in black smoke here and comes out of it there
            for (at, count) in [(from, 7), (to, 9)] {
                field.fx.smoke(
                    at + Vec3::Y * 0.6,
                    1.7,
                    count,
                    Vec3::new(0.10, 0.05, 0.14),
                    0.9,
                );
                field
                    .fx
                    .sparks(at + Vec3::Y * 2.0, Vec3::Y, colour, 14, 1.4);
            }
        }
        3 => {
            let solar_phase = pending.variant.is_multiple_of(2);
            let here = transform.translation;
            if solar_phase {
                enemy.speed = state.base_speed * 1.45;
                enemy.damage = state.base_damage * 1.35;
                if core_position.is_some_and(|core| core.distance(here) <= 11.0) {
                    session.core_hp = (session.core_hp - 14.0).max(0.0);
                }
                field.fx.sign(here, 3.4, colour, 0.9);
                field
                    .fx
                    .flare(here + Vec3::Y * 3.0, 11.0, colour * 2.6, 0.7);
            } else {
                enemy.speed = state.base_speed * 0.72;
                enemy.damage = state.base_damage * 0.82;
                enemy.hp = (enemy.hp + enemy.max_hp * 0.035).min(enemy.max_hp);
                field.fx.mend(here, 2.4, 10);
            }
        }
        4 => {
            if !spawn_pressure_wave(
                commands,
                field,
                (state.entity, transform.translation),
                boss_summon_count(index, state.enraged, state.summon_count),
                1,
                session.wave,
            ) {
                return false;
            }
            field.fx.shock(transform.translation, 5.0, colour);
            field
                .fx
                .smoke(transform.translation, 1.6, 9, colour * 0.45, 0.6);
        }
        _ => unreachable!("boss index is clamped when registered"),
    }
    true
}

fn enter_second_phase(state: &mut BossState, enemy: &Enemy) -> bool {
    if state.enraged || enemy.hp <= 0.0 || enemy.hp > enemy.max_hp * 0.5 {
        return false;
    }
    state.enraged = true;
    state.action_speed_multiplier *= 1.3;
    true
}

fn warning_target(
    index: usize,
    boss: Vec3,
    hero: Option<Vec3>,
    core: Option<Vec3>,
    variant: u8,
) -> Vec3 {
    match index {
        0 => {
            let gate_x =
                core.map_or(super::resources::GATE_POSITION.x, |position| position.x) + 2.4;
            Vec3::new(
                (boss.x - 5.6).max(gate_x),
                0.0,
                hero.map_or(0.0, |position| position.z).clamp(-4.0, 4.0),
            )
        }
        2 => {
            let side = if variant.is_multiple_of(2) { 1.0 } else { -1.0 };
            Vec3::new((boss.x + 2.4).min(13.4), 0.0, side * 3.15)
        }
        _ => Vec3::new(boss.x, 0.0, boss.z),
    }
}

fn boss_summon_count(index: usize, enraged: bool, active: usize) -> usize {
    let desired = match index {
        2 => {
            if enraged {
                6
            } else {
                3
            }
        }
        4 => {
            if enraged {
                10
            } else {
                5
            }
        }
        _ => 0,
    };
    desired.min(12_usize.saturating_sub(active))
}

fn spawn_pressure_wave(
    commands: &mut Commands,
    field: &mut Field,
    owner_origin: (Entity, Vec3),
    count: usize,
    scene_index: usize,
    wave: u32,
) -> bool {
    if count == 0 {
        return true;
    }
    let (owner, origin) = owner_origin;
    let scene_index = scene_index.min(3);
    let kind = if scene_index == 1 { 1 } else { 0 };
    let soldier = &ENEMIES[scene_index];
    let hp = soldier.hp * super::waves::wave(wave).health;
    let look = cast::look(soldier.look);
    let bodies: Vec<_> = (0..count)
        .map(|unit| {
            let centered = unit as f32 - (count as f32 - 1.0) * 0.5;
            let at = Vec3::new(
                (origin.x + 1.1 + unit as f32 * 0.18).min(15.6),
                0.0,
                if origin.z.abs() > PARAPET {
                    origin.z + centered * 0.4
                } else {
                    (origin.z + centered * 1.35).clamp(-4.3, 4.3)
                },
            );
            (look, 0.9, at)
        })
        .collect();
    let Some(entities) = field.roster.admit(commands, Rank::Special, &bodies) else {
        return false;
    };
    for (_, _, at) in &bodies {
        field
            .fx
            .smoke(*at, 0.7, 3, Vec3::new(0.16, 0.10, 0.18), 0.8);
        field
            .fx
            .sparks(*at + Vec3::Y * 0.4, Vec3::Y, HOSTILE, 5, 0.8);
    }
    for entity in entities {
        if origin.z.abs() > PARAPET {
            commands
                .entity(entity)
                .insert(super::encounter_bosses::CampCombatant { center: origin });
        }
        commands.entity(entity).insert((
            Enemy {
                hp,
                max_hp: hp,
                speed: 2.05 + count as f32 * 0.08,
                damage: soldier.damage,
                xp: 0,
                wood: 0,
                gold: 0,
                kill_credit: 0,
                elite: false,
            },
            EnemyArchetype(kind),
            BossSummon(owner),
        ));
    }
    true
}

fn ability_cycles_elapsed(age_secs: f32, first_cast_secs: f32, period_secs: f32) -> u32 {
    if age_secs < first_cast_secs || period_secs <= 0.0 {
        0
    } else {
        ((age_secs - first_cast_secs) / period_secs).floor() as u32 + 1
    }
}

fn green_regent_enrage_stacks(age_secs: f32) -> u8 {
    if age_secs < 90.0 {
        0
    } else {
        (1 + ((age_secs - 90.0) / 10.0).floor() as u32).min(u8::MAX as u32) as u8
    }
}

fn green_regent_damage_multiplier(stacks: u8) -> f32 {
    1.25_f32.powi(i32::from(stacks))
}

pub(crate) fn reset_run(world: &mut World) {
    let dangers: Vec<Entity> = world
        .query_filtered::<Entity, With<BossTelegraph>>()
        .iter(world)
        .collect();
    for entity in dangers {
        world.despawn(entity);
    }
    let actions: Vec<_> = world
        .query_filtered::<Entity, With<BossAction>>()
        .iter(world)
        .collect();
    for entity in actions {
        world.entity_mut(entity).remove::<BossAction>();
    }
    world.insert_resource(BossRuntime::default());
}

#[cfg(test)]
pub(crate) fn test_release_fatal_circle(world: &mut World, boss: Entity, hero: Vec3) {
    use bevy::ecs::system::RunSystemOnce;
    world
        .run_system_once(move |mut commands: Commands, session: Res<GameSession>| {
            dangers::spawn_dangers(
                &mut commands,
                boss,
                2,
                Vec3::X * 30.,
                Some(hero),
                None,
                &session,
                0,
                false,
                (100_000., 0.),
                0.,
            );
        })
        .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{
        HeroKind, HeroVitals, PlayerBuild, RunRequest, SpawnDirector,
        archive::ArchiveEcho,
        fx::Fx,
        lead_with,
        pilot::{self, Pilot},
        roster::Roster,
        testing::whole_game_with,
    };
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    #[test]
    fn each_part_of_a_lord_holds_until_its_time_is_over() {
        let foe = |hp: f32| Enemy {
            hp,
            max_hp: 100.0,
            speed: 1.0,
            damage: 1.0,
            xp: 0,
            wood: 0,
            gold: 0,
            kill_credit: 0,
            elite: true,
        };
        for (age, floor) in [
            (0.0, 75.0),
            (8.9, 75.0),
            (9.1, 50.0),
            (18.1, 25.0),
            (27.1, 0.0),
        ] {
            let stand = Stand(age);
            assert_eq!(
                stand.lets_through(&foe(100.0), 1.0e9),
                100.0 - floor,
                "{age}"
            );
            assert_eq!(stand.lets_through(&foe(100.0), 3.0), 3.0);
            assert_eq!(stand.holds(&foe(floor)), floor > 0.0);
            assert!(!stand.holds(&foe(floor + 1.0)));
        }
    }

    /// However strong the commander is: every lord is seen for half a minute, and strikes in both his ways.
    #[test]
    fn nobody_fells_a_lord_before_he_has_shown_what_he_can_do() {
        let mut app = whole_game_with(Vec2::new(1280.0, 720.0), |app| {
            app.insert_resource(Pilot::new(4, true))
                .add_plugins(pilot::plugin);
        });
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 30.0,
        )));
        app.world_mut().resource_mut::<RunRequest>().0 = Some(0);
        app.update();
        lead_with(app.world_mut(), HeroKind::EmberRanger);
        for (lord, boss) in BOSSES.iter().enumerate() {
            let world = app.world_mut();
            world.resource_mut::<GameSession>().elapsed = boss.spawn_seconds - 1.0;
            for earlier in 0..lord {
                world.resource_mut::<SpawnDirector>().boss_spawned[earlier] = true;
            }
            let (mut came, mut strokes) = (None, 0);
            for frame in 0.. {
                assert!(frame < 9_000, "lord {lord} does not fall");
                let world = app.world_mut();
                let mut build = world.resource_mut::<PlayerBuild>();
                // a mighty bow, and nothing that holds anybody
                build.attack_damage = 1.0e12;
                build.skills.fill(0);
                build.owned_bond_cards.fill(false);
                let mut vitals = world.resource_mut::<HeroVitals>();
                vitals.health = vitals.max_health;
                app.update();
                let session = app.world().resource::<GameSession>();
                for state in app.world().resource::<BossRuntime>().states.values() {
                    came.get_or_insert(session.elapsed);
                    strokes = strokes.max(state.casts_started);
                }
                if usize::from(session.bosses_defeated) > lord {
                    let lived = session.elapsed - came.unwrap();
                    assert!((26.9..36.0).contains(&lived), "lord {lord} lived {lived} s");
                    assert!(strokes >= 2, "lord {lord} struck {strokes} times");
                    break;
                }
            }
        }
    }

    #[test]
    fn frozen_boss_preserves_pending_windup_and_age_until_thaw() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<GameSession>()
            .init_resource::<super::super::skills::SkillRuntime>()
            .init_resource::<BossRuntime>()
            .init_resource::<Roster>()
            .init_resource::<Fx>()
            .add_message::<EnemyAttackCue>()
            .add_message::<BossPhaseCue>()
            .add_systems(Update, (register_bosses, run_boss_mechanics).chain());
        let boss = app
            .world_mut()
            .spawn((
                BossEnemy { index: 0 },
                Transform::default(),
                Enemy {
                    hp: 100.0,
                    max_hp: 100.0,
                    speed: 1.0,
                    damage: 10.0,
                    xp: 0,
                    wood: 0,
                    gold: 0,
                    kill_credit: 0,
                    elite: false,
                },
            ))
            .id();
        app.update();
        app.world_mut()
            .resource_mut::<BossRuntime>()
            .states
            .get_mut(&boss)
            .unwrap()
            .pending = Some(PendingAbility {
            remaining_secs: 0.9,
            origin: Vec3::ZERO,
            target: Vec3::X,
            variant: 0,
        });
        app.world_mut()
            .resource_mut::<super::super::skills::SkillRuntime>()
            .freeze_relic(boss, 1.0, false, false, 10.0);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(0.5));
        app.update();
        let state = &app.world().resource::<BossRuntime>().states[&boss];
        assert_eq!(state.age_secs, 0.0);
        assert_eq!(state.pending.unwrap().remaining_secs, 0.9);
        assert_eq!(app.world().resource::<Messages<EnemyAttackCue>>().len(), 0);
        app.world_mut()
            .insert_resource(super::super::skills::SkillRuntime::default());
        app.update();
        let state = &app.world().resource::<BossRuntime>().states[&boss];
        assert_eq!(state.age_secs, 0.5);
        assert!((state.pending.unwrap().remaining_secs - 0.4).abs() < 0.0001);
    }

    #[test]
    fn real_ability_enters_recovery_and_keeps_the_original_cycle_clock() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<GameSession>()
            .init_resource::<super::super::skills::SkillRuntime>()
            .init_resource::<BossRuntime>()
            .init_resource::<Roster>()
            .init_resource::<Fx>()
            .add_message::<EnemyAttackCue>()
            .add_message::<BossPhaseCue>()
            .add_systems(
                Update,
                (register_bosses, run_boss_mechanics, sync_action_state).chain(),
            );
        let boss = app
            .world_mut()
            .spawn((
                BossEnemy { index: 0 },
                Transform::default(),
                Enemy {
                    hp: 100.0,
                    max_hp: 100.0,
                    speed: 1.0,
                    damage: 10.0,
                    xp: 0,
                    wood: 0,
                    gold: 0,
                    kill_credit: 0,
                    elite: false,
                },
            ))
            .id();
        app.update();
        let mut windup = false;
        let mut recovery = false;
        let mut committed_target = None;
        for _ in 0..45 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(100));
            app.update();
            if let Some(action) = app.world().get::<BossAction>(boss) {
                windup |= action.stage == BossActionStage::Windup;
                recovery |= action.stage == BossActionStage::Recovery;
                if action.stage == BossActionStage::Windup {
                    committed_target = Some(action.target);
                } else {
                    assert_eq!(
                        Some(action.target),
                        committed_target,
                        "recovery must keep the committed target, not the actor root facing"
                    );
                }
                assert!(app.world().resource::<BossRuntime>().action_locked(boss));
            }
        }
        assert!(windup && recovery);
        let remaining = app.world().get::<BossAction>(boss).unwrap().remaining;
        let age = app.world().resource::<BossRuntime>().states[&boss].age_secs;
        app.world_mut().resource_mut::<GameSession>().paused = true;
        app.update();
        assert_eq!(
            app.world().get::<BossAction>(boss).unwrap().remaining,
            remaining
        );
        assert_eq!(
            app.world().resource::<BossRuntime>().states[&boss].age_secs,
            age
        );
        app.world_mut().resource_mut::<GameSession>().paused = false;
        for _ in 0..65 {
            app.update();
        }
        let state = &app.world().resource::<BossRuntime>().states[&boss];
        assert!(
            (state.age_secs - 11.0).abs() < 0.001,
            "recovery is inside the original clock"
        );
        // Floating-point boundary may defer exactly 11.0 by one tick.
        app.update();
        assert_eq!(
            app.world().resource::<BossRuntime>().states[&boss].casts_started,
            2
        );
        assert_eq!(app.world().get::<Enemy>(boss).unwrap().damage, 10.0);
    }

    #[test]
    fn a_wave_called_by_a_boss_comes_whole_or_not_at_all() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.init_resource::<Roster>();
        world.init_resource::<Fx>();
        let called = world
            .run_system_once(|mut commands: Commands, mut field: Field| {
                let crowd = vec![(cast::look("rift_sapper"), 1.0, Vec3::ZERO); 156];
                field
                    .roster
                    .admit(&mut commands, Rank::Horde, &crowd)
                    .expect("room for the crowd");
                spawn_pressure_wave(
                    &mut commands,
                    &mut field,
                    (Entity::PLACEHOLDER, Vec3::ZERO),
                    5,
                    1,
                    25,
                )
            })
            .unwrap();
        assert!(!called);
        assert_eq!(world.resource::<Roster>().foes(), 156);
        let summons = world
            .query_filtered::<Entity, With<BossSummon>>()
            .iter(&world)
            .count();
        assert_eq!(summons, 0);
    }

    #[test]
    fn half_health_phase_is_permanent_and_triggers_once_for_all_five_bosses() {
        for index in 0..5 {
            let mut state = BossState {
                index,
                age_secs: 0.0,
                casts_started: 0,
                pending: None,
                throws_in: 4.0,
                recovery_remaining: 0.0,
                recovery_target: Vec3::ZERO,
                base_speed: 1.0,
                base_damage: 10.0,
                action_speed_multiplier: 1.0,
                enrage_stacks: 0,
                entity: Entity::PLACEHOLDER,
                summon_count: 0,
                enraged: false,
            };
            let mut enemy = Enemy {
                hp: 51.0,
                max_hp: 100.0,
                speed: 1.0,
                damage: 10.0,
                xp: 0,
                wood: 0,
                gold: 0,
                kill_credit: 0,
                elite: false,
            };
            assert!(!enter_second_phase(&mut state, &enemy));
            enemy.hp = 50.0;
            assert!(enter_second_phase(&mut state, &enemy));
            enemy.hp = 80.0;
            assert!(!enter_second_phase(&mut state, &enemy));
            assert_eq!(state.action_speed_multiplier, 1.3);
            assert!(state.enraged);
        }
    }

    #[test]
    fn exposed_phase_survives_healing_but_not_death_reset_or_entity_reuse() {
        let mut app = App::new();
        app.init_resource::<BossRuntime>()
            .init_resource::<Roster>()
            .init_resource::<Fx>()
            .add_systems(Update, (register_bosses, remove_defeated_bosses).chain());
        let entity = app
            .world_mut()
            .spawn((
                BossEnemy { index: 0 },
                Transform::default(),
                Enemy {
                    hp: 100.0,
                    max_hp: 100.0,
                    speed: 1.0,
                    damage: 10.0,
                    xp: 0,
                    wood: 0,
                    gold: 0,
                    kill_credit: 0,
                    elite: false,
                },
            ))
            .id();
        app.update();
        assert!(!app.world().resource::<BossRuntime>().is_enraged(entity));
        let enemy = Enemy {
            hp: 49.0,
            max_hp: 100.0,
            speed: 1.0,
            damage: 10.0,
            xp: 0,
            wood: 0,
            gold: 0,
            kill_credit: 0,
            elite: false,
        };
        {
            let mut runtime = app.world_mut().resource_mut::<BossRuntime>();
            assert!(enter_second_phase(
                runtime.states.get_mut(&entity).unwrap(),
                &enemy
            ));
        }
        app.world_mut().get_mut::<Enemy>(entity).unwrap().hp = 80.0;
        app.update();
        assert!(app.world().resource::<BossRuntime>().is_enraged(entity));
        app.world_mut().entity_mut(entity).remove::<BossEnemy>();
        app.update();
        assert!(!app.world().resource::<BossRuntime>().is_enraged(entity));
        app.world_mut()
            .entity_mut(entity)
            .insert(BossEnemy { index: 1 });
        app.update();
        assert!(!app.world().resource::<BossRuntime>().is_enraged(entity));
        app.world_mut().insert_resource(BossRuntime::default());
        assert!(!app.world().resource::<BossRuntime>().is_enraged(entity));
    }

    #[test]
    fn boss_summon_pressure_grows_in_phase_two_but_is_bounded_per_boss() {
        assert_eq!(boss_summon_count(2, false, 0), 3);
        assert_eq!(boss_summon_count(2, true, 0), 6);
        assert_eq!(boss_summon_count(4, false, 0), 5);
        assert_eq!(boss_summon_count(4, true, 0), 10);
        assert_eq!(boss_summon_count(4, true, 10), 2);
        assert_eq!(boss_summon_count(4, true, 12), 0);
        assert_eq!(boss_summon_count(4, true, 100), 0);
    }

    #[test]
    fn ability_periods_match_existing_boss_order() {
        let periods: Vec<f32> = BOSS_PROFILES
            .iter()
            .map(|profile| profile.period_secs)
            .collect();
        assert_eq!(periods, [8.0, 10.0, 9.0, 6.0, 7.0]);
    }

    #[test]
    fn ability_cycles_have_exact_boundaries() {
        assert_eq!(ability_cycles_elapsed(2.999, 3.0, 8.0), 0);
        assert_eq!(ability_cycles_elapsed(3.0, 3.0, 8.0), 1);
        assert_eq!(ability_cycles_elapsed(10.999, 3.0, 8.0), 1);
        assert_eq!(ability_cycles_elapsed(11.0, 3.0, 8.0), 2);
        assert_eq!(ability_cycles_elapsed(43.0, 3.0, 8.0), 6);
    }

    #[test]
    fn public_boss_health_movement_and_action_modifiers_are_runtime_inputs() {
        let leviathan = BOSSES[1].modifiers;
        assert_eq!(28_000.0 * leviathan.max_hp_multiplier, 47_600.0);
        assert!((0.62 * leviathan.move_speed_multiplier - 0.372).abs() < 0.0001);

        let sun_crown = BOSSES[3].modifiers;
        let effective_period = BOSS_PROFILES[3].period_secs / sun_crown.attack_speed_multiplier;
        assert_eq!(effective_period, 4.0);
        assert_eq!(ability_cycles_elapsed(7.0, 3.0, effective_period), 2);
    }

    #[test]
    fn green_regent_enrages_at_ninety_then_every_ten_seconds() {
        assert_eq!(green_regent_enrage_stacks(89.999), 0);
        assert_eq!(green_regent_enrage_stacks(90.0), 1);
        assert_eq!(green_regent_enrage_stacks(99.999), 1);
        assert_eq!(green_regent_enrage_stacks(100.0), 2);
        assert_eq!(green_regent_enrage_stacks(130.0), 5);
        assert!((green_regent_damage_multiplier(1) - 1.25).abs() < 0.0001);
        assert!((green_regent_damage_multiplier(2) - 1.5625).abs() < 0.0001);
    }

    #[test]
    fn archive_echo_without_boss_marker_is_not_trackable() {
        let mut world = World::new();
        let echo = world.spawn(ArchiveEcho).id();
        let boss = world.spawn(BossEnemy { index: 4 }).id();
        let mut query = world.query_filtered::<Entity, With<BossEnemy>>();
        let tracked: Vec<Entity> = query.iter(&world).collect();
        assert_eq!(tracked, [boss]);
        assert!(!tracked.contains(&echo));
    }

    #[test]
    fn control_time_partial_thaw_keeps_boss_pending_and_warning_in_sync() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<GameSession>()
            .init_resource::<crate::game::HeroVitals>()
            .init_resource::<crate::game::PlayerBuild>()
            .init_resource::<crate::game::market::MarketEffects>()
            .init_resource::<crate::game::encounters::EncounterState>()
            .init_resource::<crate::game::skills::SkillRuntime>()
            .init_resource::<BossRuntime>()
            .init_resource::<Roster>()
            .init_resource::<Fx>()
            .add_message::<EnemyAttackCue>()
            .add_message::<BossPhaseCue>();
        let boss = app
            .world_mut()
            .spawn((
                BossEnemy { index: 0 },
                Transform::default(),
                Enemy {
                    hp: 100.,
                    max_hp: 100.,
                    speed: 1.,
                    damage: 10.,
                    xp: 0,
                    wood: 0,
                    gold: 0,
                    kill_credit: 0,
                    elite: false,
                },
            ))
            .id();
        let register = app.world_mut().register_system(register_bosses);
        app.world_mut().run_system(register).unwrap();
        app.world_mut()
            .resource_mut::<BossRuntime>()
            .states
            .get_mut(&boss)
            .unwrap()
            .pending = Some(PendingAbility {
            remaining_secs: 0.9,
            origin: Vec3::ZERO,
            target: Vec3::X,
            variant: 0,
        });
        let session = GameSession::default();
        {
            let mut commands = app.world_mut().commands();
            dangers::spawn_dangers(
                &mut commands,
                boss,
                0,
                Vec3::ZERO,
                Some(Vec3::X),
                None,
                &session,
                0,
                false,
                (10., 10.),
                0.9,
            );
        }
        app.world_mut().flush();
        app.world_mut()
            .resource_mut::<crate::game::skills::SkillRuntime>()
            .freeze_relic(boss, 1., false, false, 0.1);
        let tick = app
            .world_mut()
            .register_system(crate::game::skills::tick_skill_runtime);
        let mechanics = app.world_mut().register_system(run_boss_mechanics);
        let warning = app.world_mut().register_system(dangers::tick_dangers);
        let delta = 32.0 / 60.0;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(delta));
        app.world_mut().run_system(tick).unwrap();
        app.world_mut().run_system(mechanics).unwrap();
        app.world_mut().run_system(warning).unwrap();
        let state = &app.world().resource::<BossRuntime>().states[&boss];
        let pending = state.pending.unwrap().remaining_secs;
        assert!((state.age_secs - (delta - 0.1)).abs() < 0.00001);
        assert!((pending - (0.9 - (delta - 0.1))).abs() < 0.00001);
        let warnings: Vec<_> = app
            .world_mut()
            .query::<&BossTelegraph>()
            .iter(app.world())
            .copied()
            .collect();
        assert!(!warnings.is_empty());
        for danger in warnings {
            assert!(!danger.active);
            assert!((danger.remaining - pending).abs() < 0.00001);
        }
        assert_eq!(app.world().resource::<Messages<EnemyAttackCue>>().len(), 0);
    }
}
