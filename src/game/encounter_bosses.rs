//! Optional wild leaders own distinct skills and never advance campaign checkpoints.
use super::bonds::DamageElement;
use super::bosses::{BossAction, BossActionStage};
use super::combat::{CombatSet, EnemyArmor, EnemyBreachDamage};
use super::content::ENEMIES;
use super::figures::{Figure, cast};
use super::fx::{DUST, Fx, Pool, Show};
use super::road_collision::{LAIR_HEIGHT, PARAPET};
use super::roster::{Field, Rank};
use super::{
    Core, DraftState, Enemy, EnemyAttackCue, EnemyAttackKind, Foe, GameSession, Hero, HeroVitals,
    RecruitmentProgress,
};
use bevy::prelude::*;

pub const ADVENTURE_OFFER_TIMES: [f32; 3] = [180.0, 480.0, 780.0];
/// The lairs on the far side of the road, a little higher than it. The middle one is a pool: whoever
/// lives there stands in the water.
pub const ADVENTURE_SITES: [Vec3; 3] = [
    Vec3::new(2.2, LAIR_HEIGHT, -8.9),
    Vec3::new(7.3, LAIR_HEIGHT - 0.32, -8.9),
    Vec3::new(12.4, LAIR_HEIGHT, -8.9),
];
/// Where a leader comes down when it leaps over the parapet.
pub const ADVENTURE_LANDING_SITES: [Vec3; 3] = [
    Vec3::new(2.2, 0.0, -3.0),
    Vec3::new(7.0, 0.0, -3.0),
    Vec3::new(10.0, 0.0, -3.0),
];
/// The light of each leader, linear.
pub(crate) const ADVENTURE_COLOURS: [Vec3; 3] = [
    Vec3::new(1.0, 0.34, 0.05),
    Vec3::new(0.24, 0.74, 1.0),
    Vec3::new(0.52, 0.90, 0.10),
];

pub(crate) fn leader_look(index: usize) -> &'static cast::Look {
    cast::look(["embermaw", "tidehorn", "plaguejaw"][index.min(2)])
}

pub const CAMP_ARRIVAL_SECONDS: f32 = 1.0;
pub const ADVENTURE_GUARD_VISUALS: [usize; 3] = [0, 3, 9];
pub const ADVENTURE_BATTLE_SECONDS: f32 = 90.0;
#[derive(Clone, Copy)]
pub struct AdventureAbility {
    pub name_en: &'static str,
    pub name_zh: &'static str,
    pub description_en: &'static str,
    pub description_zh: &'static str,
}
#[derive(Clone, Copy)]
pub struct AdventureBossDef {
    pub name_en: &'static str,
    pub name_zh: &'static str,
    pub move_speed: f32,
    pub hp: f32,
    pub damage: f32,
    pub reward_xp: u32,
    pub reward_gold: u32,
    pub reward_wood: u32,
    pub small_gold: u32,
    pub small_wood: u32,
    pub abilities: [AdventureAbility; 3],
}
const PHASE: AdventureAbility = AdventureAbility {
    name_en: "Desperate fury",
    name_zh: "半血狂暴",
    description_en: "Below half its life it strikes 25% faster, wider and 35% harder.",
    description_zh: "生命低于一半后，出手加快25%，范围更大，伤害提高35%。",
};
pub const ADVENTURE_BOSSES: [AdventureBossDef; 3] = [
    AdventureBossDef {
        name_en: "Embermaw Alpha",
        name_zh: "炎牙兽王",
        move_speed: 0.9,
        hp: 30_000.0,
        damage: 18.0,
        reward_xp: 400,
        reward_gold: 600,
        reward_wood: 100,
        small_gold: 90,
        small_wood: 15,
        abilities: [
            AdventureAbility {
                name_en: "Rending fan",
                name_zh: "裂焰扇爪",
                description_en: "Claws in a wide arc before it: 200% of a blow. Get behind it.",
                description_zh: "横扫身前的扇形区域，造成200%攻击力的伤害。绕到它背后。",
            },
            AdventureAbility {
                name_en: "Meteor triad",
                name_zh: "三重陨火",
                description_en: "Three burning stones fall where you stand. Keep walking.",
                description_zh: "三颗燃烧的陨石落向你所在之处。不要停下脚步。",
            },
            PHASE,
        ],
    },
    AdventureBossDef {
        name_en: "Tidehorn Matriarch",
        name_zh: "潮角巨兽",
        move_speed: 0.75,
        hp: 200_000.0,
        damage: 30.0,
        reward_xp: 700,
        reward_gold: 1200,
        reward_wood: 180,
        small_gold: 180,
        small_wood: 25,
        abilities: [
            AdventureAbility {
                name_en: "Glacial surge",
                name_zh: "冰海奔涌",
                description_en: "A wave runs down a strip of the road and freezes whom it hits. Step aside.",
                description_zh: "巨浪沿一条直线奔涌，冻结被击中的人。向旁边闪开。",
            },
            AdventureAbility {
                name_en: "Frost crown",
                name_zh: "霜冠爆裂",
                description_en: "Ice bursts out all around it. Leave the ring before it fills.",
                description_zh: "冰霜在它四周炸开。在红圈填满之前离开。",
            },
            PHASE,
        ],
    },
    AdventureBossDef {
        name_en: "Plaguejaw Elder",
        name_zh: "疫颚长老",
        move_speed: 0.8,
        hp: 650_000.0,
        damage: 45.0,
        reward_xp: 1000,
        reward_gold: 2000,
        reward_wood: 300,
        small_gold: 300,
        small_wood: 40,
        abilities: [
            AdventureAbility {
                name_en: "Venom pods",
                name_zh: "疫毒孢囊",
                description_en: "Three pools of poison lie on the road for 5 s. Do not stand in them.",
                description_zh: "三处毒池在路面上停留5秒。不要站在里面。",
            },
            AdventureAbility {
                name_en: "Plague burst",
                name_zh: "疫颚爆种",
                description_en: "A spore bursts where you stand: 220% of a blow. Dash away.",
                description_zh: "孢子在你脚下爆开，造成220%攻击力的伤害。及时冲刺。",
            },
            PHASE,
        ],
    },
];
#[derive(Component, Debug, Clone, Copy)]
pub struct EncounterBoss {
    pub index: u8,
}
#[derive(Component, Debug, Clone, Copy)]
pub struct EncounterGuard {
    pub owner: Entity,
}
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct CampCombatant {
    pub center: Vec3,
}
#[derive(Component)]
pub struct AdventureSkillClock {
    pub enraged: bool,
    cooldowns: [f32; 2],
    winding_up: bool,
    recovery_remaining: f32,
    action_target: Vec3,
}
impl Default for AdventureSkillClock {
    fn default() -> Self {
        Self {
            enraged: false,
            cooldowns: [2.0, 4.0],
            winding_up: false,
            recovery_remaining: 0.0,
            action_target: Vec3::ZERO,
        }
    }
}
#[derive(Message, Clone, Copy)]
pub struct AdventurePhaseCue {
    pub owner: Entity,
    pub index: u8,
    pub origin: Vec3,
}
#[derive(Message, Clone, Copy)]
pub struct AdventureImpactCue {
    pub owner: Entity,
    pub index: u8,
    pub kind: u8,
    pub origin: Vec3,
    pub target: Vec3,
    pub shape: AdventureDangerShape,
}
#[derive(Clone, Copy, Debug)]
pub enum AdventureDangerShape {
    Circle { radius: f32 },
    Cone { range: f32, half_angle: f32 },
    Wave { half_width: f32, length: f32 },
}
#[derive(Component)]
pub struct AdventureDanger {
    pub owner: Entity,
    pub index: u8,
    pub kind: u8,
    pub origin: Vec3,
    pub target: Vec3,
    pub remaining_secs: f32,
    pub warning_secs: f32,
    pub active: bool,
    pub shape: AdventureDangerShape,
    /// Against the commander, and against the wall.
    damage: f32,
    breach: f32,
    physical: bool,
    freeze_secs: f32,
    active_secs: f32,
    tick_remaining: f32,
    distance: f32,
    wave_origin: Vec3,
    direction: Vec3,
    hit_hero: bool,
    hit_gate: bool,
}
const ADVENTURE_COOLDOWNS: [[f32; 2]; 3] = [[4.0, 7.0], [6.0, 9.0], [5.0, 8.0]];
fn tick_adventure_skills(
    mut commands: Commands,
    time: Res<Time>,
    controls: Res<super::skills::SkillRuntime>,
    session: Res<GameSession>,
    hero: Query<&Transform, With<Hero>>,
    mut leaders: Query<(
        Entity,
        &EncounterBoss,
        &Enemy,
        &EnemyBreachDamage,
        &Transform,
        &mut AdventureSkillClock,
    )>,
    mut phase: MessageWriter<AdventurePhaseCue>,
    mut cues: MessageWriter<EnemyAttackCue>,
) {
    if session.paused || session.finished || session.save_active {
        return;
    }
    let Some(hero) = hero.iter().next() else {
        return;
    };
    for (owner, boss, enemy, breach, transform, mut clock) in &mut leaders {
        if enemy.hp <= 0.0 {
            continue;
        }
        let delta = controls.action_delta(owner, time.delta_secs());
        if controls.actions_blocked(owner) || (delta <= 0.0 && time.delta_secs() > 0.0) {
            continue;
        }
        if !clock.enraged && enemy.hp <= enemy.max_hp * 0.5 {
            clock.enraged = true;
            phase.write(AdventurePhaseCue {
                owner,
                index: boss.index,
                origin: transform.translation,
            });
        }
        let target = hero.translation;
        // Both original clocks keep running through committed actions. A due
        // skill waits for the current recovery instead of replacing it.
        for cooldown in &mut clock.cooldowns {
            *cooldown -= delta;
        }
        if clock.winding_up {
            continue;
        }
        if clock.recovery_remaining > 0.0 {
            clock.recovery_remaining = (clock.recovery_remaining - delta).max(0.0);
            if clock.recovery_remaining > 0.0 {
                commands.entity(owner).insert(BossAction {
                    stage: BossActionStage::Recovery,
                    remaining: clock.recovery_remaining,
                    duration: adventure_recovery(boss.index),
                    target: clock.action_target,
                });
                continue;
            }
            commands.entity(owner).remove::<BossAction>();
        }
        let kind = if clock.cooldowns[0] <= clock.cooldowns[1] {
            0
        } else {
            1
        };
        if clock.cooldowns[kind] > 0.0 {
            continue;
        }
        // Preserve the nominal due schedule; do not restart from delayed release.
        clock.cooldowns[kind] += ADVENTURE_COOLDOWNS[usize::from(boss.index)][kind]
            * if clock.enraged { 0.75 } else { 1.0 };
        clock.winding_up = true;
        clock.action_target = target;
        let warning = spawn_adventure_dangers(
            &mut commands,
            owner,
            boss.index,
            kind as u8,
            transform.translation,
            target,
            (enemy.damage, breach.0),
            clock.enraged,
        );
        cues.write(EnemyAttackCue {
            source: owner,
            origin: transform.translation,
            target,
            kind: if boss.index == 0 && kind == 0 {
                EnemyAttackKind::Slash
            } else {
                EnemyAttackKind::Burst
            },
            contact: warning,
        });
    }
}
fn spawn_adventure_dangers(
    commands: &mut Commands,
    owner: Entity,
    index: u8,
    kind: u8,
    origin: Vec3,
    target: Vec3,
    (attack, breach): (f32, f32),
    enraged: bool,
) -> f32 {
    let size = if enraged { 1.2 } else { 1.0 };
    let power = if enraged { 1.35 } else { 1.0 };
    let (shape, warning, active, ratio, physical, freeze, count) = match (index, kind) {
        (0, 0) => (
            AdventureDangerShape::Cone {
                range: 5.0 * size,
                half_angle: 0.8,
            },
            0.7,
            0.05,
            2.0,
            true,
            0.0,
            1,
        ),
        (0, 1) => (
            AdventureDangerShape::Circle { radius: 1.6 * size },
            1.1,
            0.05,
            1.6,
            false,
            0.0,
            3,
        ),
        (1, 0) => (
            AdventureDangerShape::Wave {
                half_width: 1.5 * size,
                length: 14.0,
            },
            0.9,
            14.0 / 9.0,
            1.5,
            false,
            0.6,
            1,
        ),
        (1, 1) => (
            AdventureDangerShape::Circle { radius: 4.0 * size },
            1.2,
            0.05,
            1.8,
            false,
            1.0,
            1,
        ),
        (2, 0) => (
            AdventureDangerShape::Circle { radius: 2.0 * size },
            0.8,
            5.0,
            0.35,
            false,
            0.0,
            3,
        ),
        (2, 1) => (
            AdventureDangerShape::Circle { radius: 2.8 * size },
            1.3,
            0.05,
            2.2,
            false,
            0.0,
            1,
        ),
        _ => unreachable!("three leaders with two skills each"),
    };
    commands.entity(owner).insert(BossAction {
        stage: BossActionStage::Windup,
        remaining: warning,
        duration: warning,
        target,
    });
    for n in 0..count {
        let offset = if count == 3 {
            Vec3::new((n as f32 - 1.0) * 2.0, 0.0, (n % 2) as f32 * 1.4)
        } else {
            Vec3::ZERO
        };
        let center = if index == 1 && kind == 1 {
            origin
        } else {
            target + offset
        };
        commands.spawn((
            Name::new("Adventure skill danger"),
            AdventureDanger {
                owner,
                index,
                kind,
                origin,
                target: center,
                remaining_secs: warning,
                warning_secs: warning,
                active: false,
                shape,
                damage: attack * ratio * power,
                breach: breach * ratio * power,
                physical,
                freeze_secs: freeze,
                active_secs: active,
                tick_remaining: 0.0,
                distance: 0.0,
                wave_origin: origin,
                direction: (target - origin).with_y(0.0).normalize_or(Vec3::NEG_X),
                hit_hero: false,
                hit_gate: false,
            },
        ));
    }
    warning
}
fn adventure_contains(danger: &AdventureDanger, point: Vec3) -> bool {
    match danger.shape {
        AdventureDangerShape::Circle { radius } => {
            point.xz().distance_squared(danger.target.xz()) <= radius * radius
        }
        AdventureDangerShape::Cone { range, half_angle } => {
            let offset = point.xz() - danger.origin.xz();
            offset.length_squared() <= range * range
                && (offset.length_squared() < 0.001
                    || offset
                        .normalize()
                        .dot((danger.target.xz() - danger.origin.xz()).normalize_or(Vec2::NEG_X))
                        >= half_angle.cos())
        }
        AdventureDangerShape::Wave { half_width, length } => {
            let direction = (danger.target.xz() - danger.origin.xz()).normalize_or(Vec2::NEG_X);
            let offset = point.xz() - danger.origin.xz();
            let forward = offset.dot(direction);
            forward >= 0.0 && forward <= length && offset.perp_dot(direction).abs() <= half_width
        }
    }
}
fn adventure_recovery(index: u8) -> f32 {
    [0.7, 0.85, 0.8][usize::from(index.min(2))]
}
fn tick_adventure_dangers(
    mut commands: Commands,
    time: Res<Time>,
    mut session: ResMut<GameSession>,
    mut vitals: ResMut<HeroVitals>,
    hero: Query<&Transform, With<Hero>>,
    gate: Query<&Transform, With<Core>>,
    mut leaders: Query<(&Enemy, Option<&mut AdventureSkillClock>), With<EncounterBoss>>,
    controls: Res<super::skills::SkillRuntime>,
    mut dangers: Query<(Entity, &mut AdventureDanger)>,
    mut impacts: MessageWriter<AdventureImpactCue>,
) {
    for (entity, mut danger) in &mut dangers {
        if session.finished
            || leaders.get(danger.owner).is_err()
            || leaders
                .get(danger.owner)
                .is_ok_and(|(enemy, _)| enemy.hp <= 0.0)
        {
            commands.entity(entity).try_despawn();
            continue;
        }
        if session.paused || session.save_active {
            continue;
        }
        let delta = if danger.active {
            time.delta_secs()
        } else {
            if controls.actions_blocked(danger.owner) {
                continue;
            }
            controls.action_delta(danger.owner, time.delta_secs())
        };
        danger.remaining_secs -= delta;
        if !danger.active {
            if danger.remaining_secs > 0.0 {
                commands.entity(danger.owner).insert(BossAction {
                    stage: BossActionStage::Windup,
                    remaining: danger.remaining_secs,
                    duration: danger.warning_secs,
                    target: danger.origin + danger.direction * 5.0,
                });
                continue;
            }
            if let Ok((_, Some(mut clock))) = leaders.get_mut(danger.owner)
                && clock.winding_up
            {
                clock.winding_up = false;
                clock.recovery_remaining = adventure_recovery(danger.index);
                commands.entity(danger.owner).insert(BossAction {
                    stage: BossActionStage::Recovery,
                    remaining: clock.recovery_remaining,
                    duration: clock.recovery_remaining,
                    target: clock.action_target,
                });
            }
            danger.active = true;
            danger.remaining_secs = danger.active_secs;
            impacts.write(AdventureImpactCue {
                owner: danger.owner,
                index: danger.index,
                kind: danger.kind,
                origin: danger.origin,
                target: danger.target,
                shape: danger.shape,
            });
        }
        if let AdventureDangerShape::Wave { half_width, .. } = danger.shape {
            let direction = danger.direction;
            danger.origin = danger.wave_origin + direction * danger.distance;
            danger.target = danger.origin + direction * 14.0;
            let step = (delta * 9.0).min((14.0 - danger.distance).max(0.0));
            danger.shape = AdventureDangerShape::Wave {
                half_width,
                length: (step + 3.0).min(14.0 - danger.distance),
            };
            danger.distance += step;
            // Bounds cover the entire swept front, so high speed cannot tunnel past the hero.
            danger.tick_remaining = 0.0;
            danger.remaining_secs = if danger.distance >= 14.0 {
                0.0
            } else {
                danger.remaining_secs
            };
            // Apply damage below before moving the visible front for the next tick.
            if !danger.hit_hero
                && let Some(hero) = hero.iter().next()
                && adventure_contains(&danger, hero.translation)
            {
                let dealt = vitals.take_magical_damage(danger.damage);
                if dealt > 0.0 {
                    vitals.struck_by = Some(Foe::Lord(danger.index));
                    vitals.stunned_remaining = vitals.stunned_remaining.max(danger.freeze_secs);
                    danger.hit_hero = true;
                }
            }
            if !danger.hit_gate
                && let Some(gate) = gate.iter().next()
                && session.core_hp > 0.0
            {
                let distance = (gate.translation.x - danger.origin.x) / direction.x;
                if direction.x.abs() > 0.001 && distance >= 0.0 {
                    let point = danger.origin + direction * distance;
                    if point.z.abs() <= PARAPET && adventure_contains(&danger, point) {
                        session.core_hp = (session.core_hp - danger.breach).max(0.0);
                        danger.hit_gate = true;
                    }
                }
            }
        } else {
            danger.tick_remaining -= delta;
            if danger.tick_remaining <= 0.0 {
                danger.tick_remaining = 0.5;
                if let Some(gate) = gate.iter().next()
                    && session.core_hp > 0.0
                    && !danger.hit_gate
                {
                    let center = match danger.shape {
                        AdventureDangerShape::Circle { .. } => danger.target,
                        _ => danger.origin,
                    };
                    let point =
                        Vec3::new(gate.translation.x, 0.0, center.z.clamp(-PARAPET, PARAPET));
                    if adventure_contains(&danger, point) {
                        session.core_hp = (session.core_hp - danger.breach).max(0.0);
                        if danger.active_secs < 0.5 {
                            danger.hit_gate = true;
                        }
                    }
                }
                if let Some(hero) = hero.iter().next()
                    && vitals.alive
                    && !danger.hit_hero
                    && adventure_contains(&danger, hero.translation)
                {
                    let dealt = if danger.physical {
                        vitals.take_physical_damage(danger.damage)
                    } else {
                        vitals.take_magical_damage(danger.damage)
                    };
                    if dealt > 0.0 {
                        vitals.struck_by = Some(Foe::Lord(danger.index));
                        vitals.stunned_remaining = vitals.stunned_remaining.max(danger.freeze_secs);
                        if danger.active_secs < 0.5 {
                            danger.hit_hero = true;
                        }
                    }
                }
            }
        }
        if danger.active_secs < 0.5 || danger.remaining_secs <= 0.0 {
            commands.entity(entity).try_despawn();
        }
    }
}
/// No Enemy component exists in flight, so all real damage/targeting ignores arrivals.
#[derive(Component)]
pub struct CampArrival {
    pub start: Vec3,
    pub end: Vec3,
    pub remaining_secs: f32,
    enemy: Option<Enemy>,
    leader: bool,
}
fn arrival_position(start: Vec3, end: Vec3, progress: f32) -> Vec3 {
    let progress = progress.clamp(0.0, 1.0);
    start.lerp(end, progress) + Vec3::Y * (4.0 * progress * (1.0 - progress) * 2.8)
}
fn advance_arrivals(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<GameSession>,
    mut fx: ResMut<Fx>,
    mut arrivals: Query<(
        Entity,
        &mut Transform,
        &mut CampArrival,
        Option<&mut Figure>,
    )>,
) {
    if session.paused || session.finished || session.save_active {
        return;
    }
    for (entity, mut transform, mut arrival, figure) in &mut arrivals {
        arrival.remaining_secs = (arrival.remaining_secs - time.delta_secs()).max(0.0);
        transform.translation = arrival_position(
            arrival.start,
            arrival.end,
            1.0 - arrival.remaining_secs / CAMP_ARRIVAL_SECONDS,
        );
        if arrival.remaining_secs <= 0.0 {
            if let Some(enemy) = arrival.enemy.take() {
                commands.entity(entity).insert(enemy);
            }
            let weight = if arrival.leader { 2.6 } else { 0.9 };
            fx.ring_of_dust(arrival.end, weight, DUST);
            fx.rubble(
                arrival.end,
                Vec3::Y,
                (weight * 4.0) as usize,
                0.2,
                Vec3::new(0.46, 0.38, 0.30),
            );
            if let Some(mut figure) = figure.filter(|_| arrival.leader) {
                let roar = figure.look.cast;
                figure.play(roar);
            }
            if arrival.leader {
                commands
                    .entity(entity)
                    .insert(AdventureSkillClock::default());
            }
            commands.entity(entity).remove::<CampArrival>();
        }
    }
}
#[derive(Message, Debug, Clone, Copy)]
pub struct AdventureCampRequest(pub u8);
#[derive(Resource, Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AdventureBossState {
    #[serde(skip)]
    pub pending: Option<u8>,
    #[serde(skip)]
    pub active: Option<Entity>,
    #[serde(skip)]
    pub remaining_secs: f32,
    pub revision: u64,
    pub completed: u8,
    pub unlocked: u8,
    pub resolved: u8,
    /// Whose leaders left their lair to fight, whatever came of it.
    pub(crate) fought: u8,
    #[serde(skip)]
    boss_defeated: bool,
    pub active_index: u8,
}

impl AdventureBossState {
    /// As the lairs are when the wave begins again: a leader who is out fighting is back in its own.
    pub(crate) fn rested(&self) -> Self {
        let mut rested = self.clone();
        if self.active.is_some() {
            let others = !(1 << self.active_index);
            rested.resolved &= others;
            rested.fought &= others;
        }
        rested
    }
}
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdventureBossChoice {
    Fight,
    TakeReward,
    Later,
}
pub struct EncounterBossesPlugin;
impl Plugin for EncounterBossesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AdventureBossState>()
            .add_message::<AdventureBossChoice>()
            .add_message::<AdventureCampRequest>()
            .add_message::<AdventurePhaseCue>()
            .add_message::<AdventureImpactCue>()
            .add_message::<EnemyAttackCue>()
            .add_systems(Update, advance_arrivals.before(CombatSet))
            .add_systems(
                Update,
                (
                    tick_adventure,
                    choose_adventure,
                    tick_adventure_skills,
                    tick_adventure_dangers,
                )
                    .chain()
                    .after(CombatSet),
            )
            .add_systems(PostUpdate, show_adventure_dangers.in_set(Show));
    }
}
fn can_offer(session: &GameSession) -> bool {
    !session.paused && !session.finished && !session.save_active
}
fn tick_adventure(
    mut commands: Commands,
    time: Res<Time>,
    mut session: ResMut<GameSession>,
    mut state: ResMut<AdventureBossState>,
    draft: Option<Res<DraftState>>,
    recruitment: Option<Res<RecruitmentProgress>>,
    bosses: Query<&Transform, (With<Enemy>, With<EncounterBoss>)>,
    dangers: Query<(Entity, &AdventureDanger)>,
    guards: Query<(Entity, &EncounterGuard, Option<&Enemy>, &Transform)>,
    arrivals: Query<(), With<CampArrival>>,
    mut requests: MessageReader<AdventureCampRequest>,
    mut field: Field,
) {
    let incoming: Vec<u8> = requests.read().map(|request| request.0).collect();
    for (index, due) in ADVENTURE_OFFER_TIMES.iter().enumerate() {
        if session.elapsed >= *due {
            state.unlocked |= 1 << index;
        }
    }
    if let Some(active) = state.active {
        if state.boss_defeated
            && !guards.iter().any(|(_, guard, enemy, _)| {
                guard.owner == active && enemy.is_none_or(|enemy| enemy.hp > 0.0)
            })
            && !session.finished
        {
            cleanup_battle(&mut commands, active, &dangers);
            commands.queue(move |world: &mut World| award_victory(world, active));
        } else if session.finished {
            // what becomes of them is told by the last moments
        } else if !state.boss_defeated && bosses.get(active).is_err() && !arrivals.contains(active)
        {
            field.roster.dismiss(&mut commands, active);
            cleanup_battle(&mut commands, active, &dangers);
            for (entity, guard, ..) in &guards {
                if guard.owner == active {
                    field.roster.dismiss(&mut commands, entity);
                }
            }
            state.active = None;
            state.remaining_secs = 0.0;
        } else if !session.paused && !session.save_active {
            state.remaining_secs = (state.remaining_secs - time.delta_secs()).max(0.0);
            if state.remaining_secs <= 0.0 {
                cleanup_battle(&mut commands, active, &dangers);
                let band = guards
                    .iter()
                    .filter(|(_, guard, ..)| guard.owner == active)
                    .map(|(entity, .., at)| (entity, at))
                    .chain(bosses.get(active).map(|at| (active, at)));
                for (who, at) in band {
                    let (at, dark) = (at.translation, Vec3::new(0.27, 0.22, 0.21));
                    field.fx.smoke(at + Vec3::Y * 0.9, 1.5, 6, dark, 0.65);
                    field.fx.ring_of_dust(at, 1.3, super::fx::DUST);
                    field.roster.dismiss(&mut commands, who);
                }
                state.active = None;
                state.revision += 1;
            }
        }
        return;
    }
    if state.pending.is_some()
        || !can_offer(&session)
        || draft.as_deref().is_some_and(|draft| draft.root.is_some())
        || recruitment
            .as_deref()
            .is_some_and(|recruitment| recruitment.pending.is_some())
    {
        return;
    }
    for index in incoming {
        if index < 3 && state.unlocked & (1 << index) != 0 && state.resolved & (1 << index) == 0 {
            state.pending = Some(index);
            session.paused = true;
            break;
        }
    }
}
fn choose_adventure(
    mut commands: Commands,
    mut choices: MessageReader<AdventureBossChoice>,
    mut state: ResMut<AdventureBossState>,
    mut session: ResMut<GameSession>,
    mut field: Field,
) {
    for choice in choices.read() {
        let Some(index) = state.pending else {
            continue;
        };
        if session.finished {
            continue;
        }
        let def = &ADVENTURE_BOSSES[usize::from(index)];
        match choice {
            AdventureBossChoice::Later => {
                state.pending = None;
                state.revision += 1;
                session.paused = false;
                continue;
            }
            AdventureBossChoice::TakeReward => {
                session.gold = session.gold.saturating_add(def.small_gold);
                session.wood = session.wood.saturating_add(def.small_wood);
                let lair = ADVENTURE_SITES[usize::from(index)];
                field.fx.loot(lair, def.small_gold, 0, false);
            }
            AdventureBossChoice::Fight => {
                let site = ADVENTURE_SITES[usize::from(index)];
                let landing = ADVENTURE_LANDING_SITES[usize::from(index)];
                let mut bodies = vec![(leader_look(usize::from(index)), 1.0, site)];
                for (unit, kind) in ADVENTURE_GUARD_VISUALS.into_iter().enumerate() {
                    let aside = Vec3::new(1.8, 0.0, unit as f32 * 1.3 - 1.3);
                    bodies.push((cast::look(ENEMIES[kind].look), 1.0, site + aside));
                }
                // All four or none: without room the offer stays.
                let Some(entities) = field.roster.admit(&mut commands, Rank::Special, &bodies)
                else {
                    continue;
                };
                let entity = entities[0];
                for (unit, guard) in entities.iter().enumerate().skip(1) {
                    commands.entity(*guard).insert((
                        CampArrival {
                            start: bodies[unit].2,
                            end: landing + (bodies[unit].2 - site).with_y(0.0),
                            remaining_secs: CAMP_ARRIVAL_SECONDS,
                            leader: false,
                            enemy: Some(Enemy {
                                hp: def.hp * 0.06,
                                max_hp: def.hp * 0.06,
                                speed: 1.6,
                                damage: def.damage * 0.35,
                                xp: 0,
                                gold: 0,
                                wood: 0,
                                kill_credit: 0,
                                elite: false,
                            }),
                        },
                        EncounterGuard { owner: entity },
                        CampCombatant { center: landing },
                        EnemyArmor(0.0),
                    ));
                }
                commands.entity(entity).insert((
                    CampArrival {
                        start: site,
                        end: landing,
                        remaining_secs: CAMP_ARRIVAL_SECONDS,
                        leader: true,
                        enemy: Some(Enemy {
                            hp: def.hp,
                            max_hp: def.hp,
                            speed: def.move_speed,
                            damage: def.damage,
                            xp: 0,
                            wood: 0,
                            gold: 0,
                            kill_credit: 0,
                            elite: true,
                        }),
                    },
                    EncounterBoss { index },
                    CampCombatant { center: landing },
                    EnemyArmor(0.0),
                    EnemyBreachDamage(def.damage),
                    Name::new(def.name_en),
                ));
                state.active = Some(entity);
                state.active_index = index;
                state.fought |= 1 << index;
                state.boss_defeated = false;
                state.remaining_secs = ADVENTURE_BATTLE_SECONDS;
            }
        }
        state.resolved |= 1 << index;
        state.pending = None;
        state.revision += 1;
        session.paused = false;
    }
}
fn cleanup_battle(
    commands: &mut Commands,
    boss: Entity,
    dangers: &Query<(Entity, &AdventureDanger)>,
) {
    for (entity, danger) in dangers {
        if danger.owner == boss {
            commands.entity(entity).try_despawn();
        }
    }
}
/// What the leaders' skills look like: red ground first, then what breaks loose, then what stays.
fn show_adventure_dangers(
    time: Res<Time>,
    session: Res<GameSession>,
    mut fx: ResMut<Fx>,
    mut impacts: MessageReader<AdventureImpactCue>,
    dangers: Query<&AdventureDanger>,
) {
    let dt = if session.paused {
        0.0
    } else {
        time.delta_secs()
    };
    for cue in impacts.read() {
        let colour = ADVENTURE_COLOURS[usize::from(cue.index.min(2))];
        let element = [
            DamageElement::Flame,
            DamageElement::Frost,
            DamageElement::Physical,
        ][usize::from(cue.index.min(2))];
        match cue.shape {
            AdventureDangerShape::Circle { radius } => {
                if cue.index == 0 {
                    // it falls from the sky
                    let high = cue.target + Vec3::new(3.0, 8.0, -2.0);
                    fx.ray(high, cue.target, 0.5, colour, 0.22);
                }
                fx.blast(cue.target, radius, element);
                fx.flare(cue.target + Vec3::Y, radius * 2.0, colour * 1.6, 0.4);
            }
            AdventureDangerShape::Cone { range, half_angle } => {
                let along = (cue.target - cue.origin)
                    .with_y(0.0)
                    .normalize_or(Vec3::NEG_X);
                let turns = half_angle / std::f32::consts::PI;
                for (i, high) in [0.5, 0.95, 1.4].into_iter().enumerate() {
                    let reach = range * (0.7 + 0.15 * i as f32);
                    fx.slash(
                        cue.origin + Vec3::Y * high,
                        along,
                        reach,
                        turns,
                        colour,
                        0.34,
                    );
                }
                for i in 0..6 {
                    let turn = (i as f32 / 5.0 * 2.0 - 1.0) * half_angle;
                    let way = Quat::from_rotation_y(turn) * along;
                    let far = range * fx.between(0.45, 0.9);
                    fx.flame(cue.origin + way * far, 1.1, colour, 0.6);
                }
            }
            AdventureDangerShape::Wave { .. } => fx.splash(cue.origin, 2.0, colour),
        }
    }
    for danger in &dangers {
        let colour = ADVENTURE_COLOURS[usize::from(danger.index.min(2))];
        let along = danger.direction;
        if !danger.active {
            let filled = 1.0 - danger.remaining_secs / danger.warning_secs;
            match danger.shape {
                AdventureDangerShape::Circle { radius } => {
                    fx.warn(danger.target, radius, filled);
                }
                AdventureDangerShape::Cone { range, half_angle } => {
                    fx.warn_cone(danger.origin, along, range, half_angle, filled);
                }
                AdventureDangerShape::Wave { half_width, length } => {
                    let to = danger.origin + along * length;
                    fx.warn_strip(danger.origin, to, half_width, filled);
                }
            }
            continue;
        }
        match danger.shape {
            AdventureDangerShape::Wave { half_width, .. } => {
                let front = danger.wave_origin + along * danger.distance;
                fx.surge(front, along, half_width, colour, time.elapsed_secs());
                fx.foam(front, along, half_width, colour, dt);
            }
            AdventureDangerShape::Circle { radius } if danger.active_secs > 0.5 => {
                let left = (danger.remaining_secs / 0.4).min(1.0);
                fx.pool(danger.target, radius, Pool::Poison, colour, left, dt);
            }
            _ => {}
        }
    }
}
/// Called only by the real enemy defeat resolver; stale or duplicate requests pay nothing.
pub(crate) fn successful_defeat(world: &mut World, entity: Entity, index: u8) {
    let Some(mut state) = world.get_resource_mut::<AdventureBossState>() else {
        return;
    };
    if state.active == Some(entity) && state.completed & (1 << index) == 0 {
        state.boss_defeated = true;
    }
}
pub(crate) fn award_victory(world: &mut World, entity: Entity) {
    let Some(state) = world.get_resource::<AdventureBossState>() else {
        return;
    };
    if state.active != Some(entity) || !state.boss_defeated {
        return;
    }
    let index = state.active_index;
    let mut state = world.resource_mut::<AdventureBossState>();
    state.active = None;
    state.boss_defeated = false;
    state.remaining_secs = 0.0;
    state.completed |= 1 << index;
    state.revision += 1;
    let def = &ADVENTURE_BOSSES[usize::from(index)];
    let mut session = world.resource_mut::<GameSession>();
    if session.finished {
        return;
    }
    session.xp = session
        .xp
        .saturating_add((def.reward_xp as f32 * session.xp_multiplier) as u32);
    session.gold = session.gold.saturating_add(def.reward_gold);
    session.wood = session.wood.saturating_add(def.reward_wood);
    session.total_kills += 1;
    let rewarded_xp = (def.reward_xp as f32 * session.xp_multiplier) as u32;
    let position = world
        .get::<Transform>(entity)
        .map_or(ADVENTURE_LANDING_SITES[usize::from(index)], |t| {
            t.translation
        });
    if let Some(mut fx) = world.get_resource_mut::<Fx>() {
        fx.loot(position, def.reward_gold, rewarded_xp, true);
    }
    if let Some(mut relics) = world.get_resource_mut::<super::BasicRelics>() {
        relics.grant(index);
    }
    if let Some(mut recruitment) = world.get_resource_mut::<RecruitmentProgress>() {
        recruitment.fruit_count = recruitment.fruit_count.saturating_add(1);
    }
}
pub(crate) fn reset_run(world: &mut World) {
    let mut query = world.query_filtered::<Entity, With<AdventureDanger>>();
    let hazards: Vec<_> = query.iter(world).collect();
    for entity in hazards {
        world.despawn(entity);
    }
    let leaders: Vec<_> = world
        .query_filtered::<Entity, With<EncounterBoss>>()
        .iter(world)
        .collect();
    for entity in leaders {
        world.entity_mut(entity).remove::<BossAction>();
    }
    world.insert_resource(AdventureBossState::default());
    if let Some(mut messages) = world.get_resource_mut::<Messages<AdventureBossChoice>>() {
        messages.clear();
    }
    if let Some(mut messages) = world.get_resource_mut::<Messages<AdventureCampRequest>>() {
        messages.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::super::{BossEnemy, roster::Roster};
    use super::*;
    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<GameSession>()
            .init_resource::<RecruitmentProgress>()
            .init_resource::<super::super::BasicRelics>()
            .init_resource::<Roster>()
            .init_resource::<Fx>()
            .init_resource::<AdventureBossState>()
            .init_resource::<super::super::skills::SkillRuntime>()
            .add_message::<AdventureCampRequest>()
            .add_message::<AdventureBossChoice>()
            .add_message::<AdventurePhaseCue>()
            .add_message::<AdventureImpactCue>()
            .add_message::<EnemyAttackCue>();
        app
    }
    #[test]
    fn later_keeps_camp_available_without_rewards_and_can_reopen() {
        let mut app = test_app();
        app.add_systems(Update, (tick_adventure, choose_adventure).chain());
        app.world_mut().resource_mut::<GameSession>().elapsed = 180.0;
        app.world_mut().write_message(AdventureCampRequest(0));
        app.update();
        assert_eq!(
            app.world().resource::<AdventureBossState>().pending,
            Some(0)
        );
        let gold = app.world().resource::<GameSession>().gold;
        app.world_mut().write_message(AdventureBossChoice::Later);
        app.update();
        let state = app.world().resource::<AdventureBossState>();
        assert_eq!(state.pending, None);
        assert_eq!(state.resolved, 0);
        assert_eq!(state.completed, 0);
        assert!(!app.world().resource::<GameSession>().paused);
        assert_eq!(app.world().resource::<GameSession>().gold, gold);
        app.world_mut().write_message(AdventureCampRequest(0));
        app.update();
        assert_eq!(
            app.world().resource::<AdventureBossState>().pending,
            Some(0)
        );
    }

    #[test]
    fn camp_offer_requires_unlocked_request_and_allows_existing_campaign_boss() {
        let mut app = test_app();
        app.add_systems(Update, tick_adventure);
        app.world_mut().resource_mut::<GameSession>().elapsed = 180.0;
        app.update();
        assert_eq!(app.world().resource::<AdventureBossState>().unlocked, 1);
        assert!(
            app.world()
                .resource::<AdventureBossState>()
                .pending
                .is_none()
        );
        app.world_mut().spawn((
            BossEnemy { index: 0 },
            Enemy {
                hp: 10.0,
                max_hp: 10.0,
                speed: 1.0,
                damage: 1.0,
                xp: 0,
                gold: 0,
                wood: 0,
                kill_credit: 0,
                elite: true,
            },
        ));
        app.world_mut().resource_mut::<GameSession>().elapsed = 300.0;
        app.world_mut().write_message(AdventureCampRequest(0));
        app.update();
        assert_eq!(
            app.world().resource::<AdventureBossState>().pending,
            Some(0)
        );
        assert!(app.world().resource::<GameSession>().paused);
        assert!(can_offer(&GameSession {
            elapsed: 299.0,
            ..default()
        }));
        assert!(!can_offer(&GameSession {
            paused: true,
            ..default()
        }));
    }
    #[test]
    fn banked_draft_allows_camp_preserves_offers_and_visible_draft_blocks() {
        for visible in [false, true] {
            let mut app = test_app();
            app.add_systems(Update, tick_adventure);
            let root = visible.then(|| app.world_mut().spawn_empty().id());
            let choices = vec![crate::game::DraftChoice::Skill(crate::game::SkillId(0))];
            app.insert_resource(DraftState {
                choices: choices.clone(),
                root,
                kind: Some(crate::game::DraftKind::Skill),
                ..default()
            });
            app.world_mut().resource_mut::<GameSession>().elapsed = 240.;
            app.world_mut().resource_mut::<GameSession>().gold = 420;
            app.world_mut().write_message(AdventureCampRequest(0));
            app.update();
            assert_eq!(
                app.world().resource::<AdventureBossState>().pending,
                if visible { None } else { Some(0) }
            );
            assert_eq!(app.world().resource::<DraftState>().choices, choices);
            assert_eq!(app.world().resource::<DraftState>().root, root);
            assert_eq!(
                app.world().resource::<DraftState>().kind,
                Some(crate::game::DraftKind::Skill)
            );
            assert_eq!(app.world().resource::<GameSession>().gold, 420);
        }
    }
    #[test]
    fn without_room_the_choice_stays_and_the_small_reward_pays_once() {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = test_app();
        app.add_systems(Update, choose_adventure);
        app.world_mut()
            .run_system_once(|mut commands: Commands, mut field: Field| {
                let crowd = vec![(cast::look("rift_sapper"), 1.0, Vec3::ZERO); 158];
                field
                    .roster
                    .admit(&mut commands, Rank::Horde, &crowd)
                    .unwrap();
            })
            .unwrap();
        app.world_mut().resource_mut::<AdventureBossState>().pending = Some(0);
        app.world_mut().resource_mut::<GameSession>().paused = true;
        app.world_mut().write_message(AdventureBossChoice::Fight);
        app.update();
        assert_eq!(
            app.world().resource::<AdventureBossState>().pending,
            Some(0)
        );
        let before = app.world().resource::<GameSession>().gold;
        app.world_mut()
            .write_message(AdventureBossChoice::TakeReward);
        app.world_mut()
            .write_message(AdventureBossChoice::TakeReward);
        app.update();
        assert_eq!(
            app.world().resource::<GameSession>().gold,
            before + ADVENTURE_BOSSES[0].small_gold
        );
        assert_eq!(app.world().resource::<RecruitmentProgress>().fruit_count, 0);
        assert!(!app.world().resource::<super::super::BasicRelics>().owns(0));
        assert!(!app.world().resource::<GameSession>().paused);
    }
    #[test]
    fn real_boss_defeat_waits_for_guard_then_awards_once_without_campaign_credit() {
        let mut app = test_app();
        app.add_systems(Update, tick_adventure);
        let boss = app.world_mut().spawn(EncounterBoss { index: 1 }).id();
        let guard = app
            .world_mut()
            .spawn((
                EncounterGuard { owner: boss },
                Transform::default(),
                Enemy {
                    hp: 20.0,
                    max_hp: 20.0,
                    speed: 1.0,
                    damage: 1.0,
                    xp: 0,
                    gold: 0,
                    wood: 0,
                    kill_credit: 0,
                    elite: false,
                },
            ))
            .id();
        {
            let mut state = app.world_mut().resource_mut::<AdventureBossState>();
            state.active = Some(boss);
            state.active_index = 1;
            state.remaining_secs = 90.0;
        }
        successful_defeat(app.world_mut(), boss, 1);
        let gold = app.world().resource::<GameSession>().gold;
        app.update();
        assert_eq!(app.world().resource::<GameSession>().gold, gold);
        app.world_mut().entity_mut(guard).despawn();
        app.update();
        assert_eq!(
            app.world().resource::<GameSession>().gold,
            gold + ADVENTURE_BOSSES[1].reward_gold
        );
        assert_eq!(app.world().resource::<RecruitmentProgress>().fruit_count, 1);
        assert!(app.world().resource::<super::super::BasicRelics>().owns(1));
        assert_eq!(app.world().resource::<GameSession>().bosses_defeated, 0);
        assert!(!app.world().resource::<GameSession>().save_active);
        award_victory(app.world_mut(), boss);
        assert_eq!(app.world().resource::<RecruitmentProgress>().fruit_count, 1);
        reset_run(app.world_mut());
        assert_eq!(app.world().resource::<AdventureBossState>().unlocked, 0);
    }
    #[test]
    fn wild_arrival_is_airborne_untargetable_and_paused_until_real_landing() {
        use bevy::ecs::system::RunSystemOnce;
        use std::time::Duration;
        let mut app = test_app();
        let start = ADVENTURE_SITES[0];
        let end = ADVENTURE_LANDING_SITES[0];
        let actor = app
            .world_mut()
            .spawn((
                Transform::from_translation(start),
                CampArrival {
                    start,
                    end,
                    remaining_secs: CAMP_ARRIVAL_SECONDS,
                    leader: true,
                    enemy: Some(Enemy {
                        hp: 100.0,
                        max_hp: 100.0,
                        speed: 1.0,
                        damage: 10.0,
                        xp: 0,
                        gold: 0,
                        wood: 0,
                        kill_credit: 0,
                        elite: true,
                    }),
                },
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(0.5));
        app.world_mut().resource_mut::<GameSession>().paused = true;
        app.world_mut().run_system_once(advance_arrivals).unwrap();
        assert_eq!(
            app.world().get::<Transform>(actor).unwrap().translation,
            start
        );
        assert!(app.world().get::<Enemy>(actor).is_none());
        app.world_mut().resource_mut::<GameSession>().paused = false;
        app.world_mut().run_system_once(advance_arrivals).unwrap();
        let midpoint = app.world().get::<Transform>(actor).unwrap().translation;
        assert!((midpoint.y - (start.y + end.y) * 0.5 - 2.8).abs() < 0.001);
        assert!((midpoint.z - (start.z + end.z) * 0.5).abs() < 0.001);
        assert!(app.world().get::<Enemy>(actor).is_none());
        assert!(app.world().get::<BossEnemy>(actor).is_none());
        app.world_mut().run_system_once(advance_arrivals).unwrap();
        assert_eq!(
            app.world().get::<Transform>(actor).unwrap().translation,
            end
        );
        assert!(app.world().get::<CampArrival>(actor).is_none());
        assert_eq!(app.world().get::<Enemy>(actor).unwrap().hp, 100.0);
        assert!(app.world().get::<BossEnemy>(actor).is_none());
        assert!(app.world().get::<AdventureSkillClock>(actor).is_some());
    }
    #[test]
    fn every_leader_is_bigger_than_its_three_different_guards_and_leaps_onto_the_road() {
        assert_eq!(
            std::collections::BTreeSet::from(ADVENTURE_GUARD_VISUALS).len(),
            3
        );
        for index in 0..3 {
            for guard in ADVENTURE_GUARD_VISUALS {
                let guard = cast::look(ENEMIES[guard].look);
                assert!(leader_look(index).tall > guard.tall);
            }
        }
        for (site, landing) in ADVENTURE_SITES.iter().zip(ADVENTURE_LANDING_SITES) {
            assert!(site.z.abs() > PARAPET);
            assert!(landing.z.abs() < PARAPET);
            assert!(
                landing.x <= crate::game::road_collision::HERO_MAX_X,
                "the hero can get there"
            );
        }
    }
    fn skill_test_enemy(hp: f32) -> Enemy {
        Enemy {
            hp,
            max_hp: 100.0,
            speed: 1.0,
            damage: 20.0,
            xp: 0,
            gold: 0,
            wood: 0,
            kill_credit: 0,
            elite: true,
        }
    }
    #[test]
    fn independent_leaders_cast_distinct_loadouts_and_phase_once_without_campaign_components() {
        use bevy::ecs::system::RunSystemOnce;
        use std::time::Duration;
        for index in 0..3 {
            let mut app = test_app();
            app.add_message::<AdventurePhaseCue>();
            app.world_mut()
                .spawn((Hero, Transform::from_xyz(-2.0, 0.0, 0.0)));
            let leader = app
                .world_mut()
                .spawn((
                    EncounterBoss { index },
                    skill_test_enemy(49.0),
                    EnemyBreachDamage(20.0),
                    Transform::default(),
                    AdventureSkillClock::default(),
                ))
                .id();
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_secs(2));
            app.world_mut()
                .run_system_once(tick_adventure_skills)
                .unwrap();
            assert!(app.world().get::<BossEnemy>(leader).is_none());
            assert!(
                app.world()
                    .get::<AdventureSkillClock>(leader)
                    .unwrap()
                    .enraged
            );
            let mut query = app.world_mut().query::<&AdventureDanger>();
            let hazards: Vec<_> = query.iter(app.world()).collect();
            assert_eq!(hazards.len(), if index == 2 { 3 } else { 1 });
            match (index, hazards[0].shape) {
                (0, AdventureDangerShape::Cone { range, .. }) => {
                    assert!((range - 6.0).abs() < 0.001)
                }
                (1, AdventureDangerShape::Wave { half_width, .. }) => {
                    assert!((half_width - 1.8).abs() < 0.001)
                }
                (2, AdventureDangerShape::Circle { radius }) => {
                    assert!((radius - 2.4).abs() < 0.001)
                }
                _ => panic!("wrong leader-specific skill geometry"),
            }
            app.world_mut().get_mut::<Enemy>(leader).unwrap().hp = 100.0;
            app.world_mut()
                .run_system_once(tick_adventure_skills)
                .unwrap();
            assert_eq!(
                app.world().resource::<Messages<AdventurePhaseCue>>().len(),
                1
            );
            let mut query = app.world_mut().query::<&AdventureDanger>();
            assert!(
                !query.iter(app.world()).any(|hazard| hazard.kind == 1),
                "secondary cannot overwrite committed windup"
            );
            app.init_resource::<HeroVitals>();
            app.world_mut()
                .run_system_once(tick_adventure_dangers)
                .unwrap();
            assert_eq!(
                app.world().get::<BossAction>(leader).unwrap().stage,
                BossActionStage::Recovery
            );
            app.world_mut()
                .run_system_once(tick_adventure_skills)
                .unwrap();
            let mut query = app.world_mut().query::<&AdventureDanger>();
            assert!(
                query.iter(app.world()).any(|hazard| hazard.kind == 1),
                "overdue secondary follows recovery without resetting its schedule"
            );
        }
    }
    #[test]
    fn real_wave_sweep_hits_at_high_speed_freezes_after_damage_and_cleans_on_owner_death() {
        use bevy::ecs::system::RunSystemOnce;
        use std::time::Duration;
        let mut app = test_app();
        app.init_resource::<HeroVitals>();
        app.world_mut().resource_mut::<GameSession>().core_hp = 0.0;
        app.world_mut()
            .resource_mut::<HeroVitals>()
            .magic_resistance = 0.0;
        let leader = app
            .world_mut()
            .spawn((EncounterBoss { index: 1 }, skill_test_enemy(100.0)))
            .id();
        app.world_mut()
            .spawn((Hero, Transform::from_xyz(-6.0, 0.0, 0.0)));
        app.world_mut()
            .run_system_once(move |mut commands: Commands| {
                spawn_adventure_dangers(
                    &mut commands,
                    leader,
                    1,
                    0,
                    Vec3::ZERO,
                    Vec3::NEG_X * 12.0,
                    (20.0, 20.0),
                    false,
                );
            })
            .unwrap();
        let health = app.world().resource::<HeroVitals>().health;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(0.8));
        app.world_mut()
            .run_system_once(tick_adventure_dangers)
            .unwrap();
        assert_eq!(app.world().resource::<HeroVitals>().health, health);
        app.world_mut()
            .run_system_once(tick_adventure_dangers)
            .unwrap();
        assert!((app.world().resource::<HeroVitals>().health - (health - 30.0)).abs() < 0.001);
        assert!((app.world().resource::<HeroVitals>().stunned_remaining - 0.6).abs() < 0.001);
        app.world_mut().resource_mut::<GameSession>().paused = true;
        app.world_mut().entity_mut(leader).remove::<Enemy>();
        app.world_mut()
            .run_system_once(tick_adventure_dangers)
            .unwrap();
        assert_eq!(
            app.world_mut()
                .query::<&AdventureDanger>()
                .iter(app.world())
                .count(),
            0
        );
    }
    #[test]
    fn independent_claw_warning_dodge_and_armor_are_real() {
        use bevy::ecs::system::RunSystemOnce;
        use std::time::Duration;
        let mut app = test_app();
        app.init_resource::<HeroVitals>();
        app.world_mut().resource_mut::<GameSession>().core_hp = 0.0;
        app.world_mut().resource_mut::<HeroVitals>().armor = 20.0;
        let leader = app
            .world_mut()
            .spawn((EncounterBoss { index: 0 }, skill_test_enemy(100.0)))
            .id();
        let hero = app
            .world_mut()
            .spawn((Hero, Transform::from_xyz(-2.0, 0.0, 0.0)))
            .id();
        app.world_mut()
            .run_system_once(move |mut commands: Commands| {
                spawn_adventure_dangers(
                    &mut commands,
                    leader,
                    0,
                    0,
                    Vec3::ZERO,
                    Vec3::NEG_X * 2.0,
                    (20.0, 20.0),
                    false,
                )
            })
            .unwrap();
        let health = app.world().resource::<HeroVitals>().health;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(0.4));
        app.world_mut()
            .run_system_once(tick_adventure_dangers)
            .unwrap();
        assert_eq!(app.world().resource::<HeroVitals>().health, health);
        app.world_mut()
            .get_mut::<Transform>(hero)
            .unwrap()
            .translation = Vec3::Z * 5.0;
        app.world_mut()
            .run_system_once(tick_adventure_dangers)
            .unwrap();
        assert_eq!(app.world().resource::<HeroVitals>().health, health);
        app.world_mut()
            .run_system_once(move |mut commands: Commands| {
                spawn_adventure_dangers(
                    &mut commands,
                    leader,
                    0,
                    0,
                    Vec3::ZERO,
                    Vec3::NEG_X * 2.0,
                    (20.0, 20.0),
                    false,
                )
            })
            .unwrap();
        app.world_mut()
            .get_mut::<Transform>(hero)
            .unwrap()
            .translation = Vec3::NEG_X * 2.0;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(0.8));
        app.world_mut()
            .run_system_once(tick_adventure_dangers)
            .unwrap();
        assert!((app.world().resource::<HeroVitals>().health - (health - 20.0)).abs() < 0.001);
        reset_run(app.world_mut());
        assert_eq!(
            app.world_mut()
                .query::<&AdventureDanger>()
                .iter(app.world())
                .count(),
            0
        );
    }
}
