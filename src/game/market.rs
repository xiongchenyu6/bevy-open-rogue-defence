//! The black market: what it has on offer, what it costs, and what a purchase does. Its stall is
//! built in `market/stall.rs`.
use bevy::prelude::*;

use super::audio::{self, Cue};
use super::combat::SurvivalSet;
use super::content::Rarity as BuildRarity;
use super::crafting::{CraftingState, RecipeId};
use super::hud::Herald;
use super::kit;
use super::{GameLanguage, GameSession, HeroVitals, PlayerBuild, RunRng};

mod stall;
use stall::Deal;

pub struct MarketPlugin;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct MarketSet;

impl Plugin for MarketPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameLanguage>()
            .init_resource::<super::ControlScheme>()
            .init_resource::<kit::Shape>()
            .init_resource::<CraftingState>()
            .init_resource::<MarketState>()
            .init_resource::<MarketEffects>()
            .add_systems(Startup, lay_in_stock)
            .add_systems(
                Update,
                (
                    maintain_market_stock,
                    act,
                    super::crafting::forge,
                    tick_market_effects,
                    tick_market_notice,
                    stall::lay,
                    stall::show,
                )
                    .chain()
                    .in_set(MarketSet)
                    .before(SurvivalSet)
                    .before(super::bonds::BondSet),
            );
    }
}

pub(crate) const MARKET_UNLOCK_AT: f32 = 180.0;
const STOCK_INTERVAL: f32 = 180.0;
// The current public match footage shows five stock rows before any equipment
// is purchased. All five are always visible; MarketBadge is valuable for its
// price reduction instead of fabricating a sixth row outside the observed UI.
const OFFER_COUNT: usize = 5;
const REFRESH_COSTS: [u32; 4] = [60, 80, 100, 120];
const MARKET_LEVEL_COUNT: u8 = 5;
const FATAL_RECOVERY_RATIO: f32 = 0.35;
const FATAL_INVULNERABILITY_SECONDS: f32 = 1.0;
const LAST_OATH_EMPOWERMENT_SECONDS: f32 = 8.0;
const LAST_OATH_DAMAGE_MULTIPLIER: f32 = 1.50;
const WORLD_ANCHOR_CONTROL_GUARD_SECONDS: f32 = 1.0;
const GUARDIAN_INTERCEPT_COOLDOWN_SECONDS: f32 = 30.0;
const NOTICE_SECONDS: f32 = 3.5;

// Public footage exposes these exact odds for market levels 1 through 5.
// Columns are White, Blue, Purple, Orange and Red.
const RARITY_WEIGHTS: [[u8; 5]; MARKET_LEVEL_COUNT as usize] = [
    [80, 15, 5, 0, 0],
    [50, 30, 10, 7, 3],
    [40, 25, 20, 9, 6],
    [20, 30, 25, 15, 10],
    [10, 25, 30, 20, 15],
];

const CONSUMABLES: [MarketItem; 5] = [
    MarketItem::CorePatch,
    MarketItem::SkillTuner,
    MarketItem::BondCompass,
    MarketItem::SlowHourglass,
    MarketItem::RevivalSeed,
];

const WHITE_EQUIPMENT: [MarketItem; 5] = [
    MarketItem::SerratedDisc,
    MarketItem::ArcLens,
    MarketItem::HardenedPlate,
    MarketItem::SpiritDrum,
    MarketItem::WindBoots,
];

const BLUE_EQUIPMENT: [MarketItem; 4] = [
    MarketItem::EchoCore,
    MarketItem::EmberHeart,
    MarketItem::StormCoil,
    MarketItem::FrostMirror,
];

const PURPLE_EQUIPMENT: [MarketItem; 4] = [
    MarketItem::ThreefoldRelic,
    MarketItem::BloodContract,
    MarketItem::MarketBadge,
    MarketItem::GuardianSeed,
];

const ORANGE_EQUIPMENT: [MarketItem; 3] = [
    MarketItem::AscendantCrown,
    MarketItem::WorldAnchor,
    MarketItem::LegionStandard,
];

const RED_EQUIPMENT: [MarketItem; 3] = [
    MarketItem::ChaosDie,
    MarketItem::PrismaticEngine,
    MarketItem::LastOath,
];

const ALL_EQUIPMENT: [MarketItem; 19] = [
    MarketItem::SerratedDisc,
    MarketItem::ArcLens,
    MarketItem::HardenedPlate,
    MarketItem::SpiritDrum,
    MarketItem::WindBoots,
    MarketItem::EchoCore,
    MarketItem::EmberHeart,
    MarketItem::StormCoil,
    MarketItem::FrostMirror,
    MarketItem::ThreefoldRelic,
    MarketItem::BloodContract,
    MarketItem::MarketBadge,
    MarketItem::GuardianSeed,
    MarketItem::AscendantCrown,
    MarketItem::ChaosDie,
    MarketItem::WorldAnchor,
    MarketItem::LegionStandard,
    MarketItem::PrismaticEngine,
    MarketItem::LastOath,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarketQuality {
    White,
    Blue,
    Purple,
    Orange,
    Red,
}

impl MarketQuality {
    const ALL: [Self; 5] = [
        Self::White,
        Self::Blue,
        Self::Purple,
        Self::Orange,
        Self::Red,
    ];

    const fn index(self) -> usize {
        match self {
            Self::White => 0,
            Self::Blue => 1,
            Self::Purple => 2,
            Self::Orange => 3,
            Self::Red => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub(crate) enum MarketItem {
    CorePatch,
    SkillTuner,
    BondCompass,
    SlowHourglass,
    RevivalSeed,
    SerratedDisc,
    ArcLens,
    HardenedPlate,
    SpiritDrum,
    WindBoots,
    EchoCore,
    EmberHeart,
    StormCoil,
    FrostMirror,
    ThreefoldRelic,
    BloodContract,
    MarketBadge,
    GuardianSeed,
    AscendantCrown,
    ChaosDie,
    WorldAnchor,
    LegionStandard,
    PrismaticEngine,
    LastOath,
}

impl MarketItem {
    /// The name of its picture.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::CorePatch => "core_patch",
            Self::SkillTuner => "skill_tuner",
            Self::BondCompass => "bond_compass",
            Self::SlowHourglass => "slow_hourglass",
            Self::RevivalSeed => "revival_seed",
            Self::SerratedDisc => "serrated_disc",
            Self::ArcLens => "arc_lens",
            Self::HardenedPlate => "hardened_plate",
            Self::SpiritDrum => "spirit_drum",
            Self::WindBoots => "wind_boots",
            Self::EchoCore => "echo_core",
            Self::EmberHeart => "ember_heart",
            Self::StormCoil => "storm_coil",
            Self::FrostMirror => "frost_mirror",
            Self::ThreefoldRelic => "threefold_relic",
            Self::BloodContract => "blood_contract",
            Self::MarketBadge => "market_badge",
            Self::GuardianSeed => "guardian_seed",
            Self::AscendantCrown => "ascendant_crown",
            Self::ChaosDie => "chaos_die",
            Self::WorldAnchor => "world_anchor",
            Self::LegionStandard => "legion_standard",
            Self::PrismaticEngine => "prismatic_engine",
            Self::LastOath => "last_oath",
        }
    }

    pub(crate) fn name(self, language: GameLanguage) -> &'static str {
        let (english, chinese) = match self {
            Self::CorePatch => ("Gate Patch", "城门修补包"),
            Self::SkillTuner => ("Skill Tuner", "技能调谐器"),
            Self::BondCompass => ("Bond Compass", "羁绊罗盘"),
            Self::SlowHourglass => ("Slow Hourglass", "缓时沙漏"),
            Self::RevivalSeed => ("Revival Seed", "复生种子"),
            Self::SerratedDisc => ("Serrated Disc", "锯齿圆盘"),
            Self::ArcLens => ("Arc Lens", "奥术透镜"),
            Self::HardenedPlate => ("Hardened Plate", "淬硬甲片"),
            Self::SpiritDrum => ("Spirit Drum", "灵鼓"),
            Self::WindBoots => ("Wind Boots", "疾风靴"),
            Self::EchoCore => ("Echo Core", "回响核心"),
            Self::EmberHeart => ("Ember Heart", "余烬之心"),
            Self::StormCoil => ("Storm Coil", "雷暴线圈"),
            Self::FrostMirror => ("Frost Mirror", "霜镜"),
            Self::ThreefoldRelic => ("Threefold Relic", "三元遗物"),
            Self::BloodContract => ("Blood Contract", "血契"),
            Self::MarketBadge => ("Market Badge", "黑市徽章"),
            Self::GuardianSeed => ("Guardian Seed", "守护种子"),
            Self::AscendantCrown => ("Ascendant Crown", "登临之冠"),
            Self::ChaosDie => ("Chaos Die", "混沌骰"),
            Self::WorldAnchor => ("World Anchor", "世界之锚"),
            Self::LegionStandard => ("Legion Standard", "军团战旗"),
            Self::PrismaticEngine => ("Prismatic Engine", "棱镜引擎"),
            Self::LastOath => ("Last Oath", "最后誓约"),
        };
        language.pick(english, chinese)
    }

    fn price(self) -> u32 {
        match self {
            Self::CorePatch => 120,
            Self::SkillTuner => 140,
            Self::BondCompass
            | Self::RevivalSeed
            | Self::SerratedDisc
            | Self::ArcLens
            | Self::HardenedPlate => 180,
            Self::SlowHourglass | Self::SpiritDrum => 200,
            Self::WindBoots => 160,
            Self::EchoCore | Self::GuardianSeed => 300,
            Self::EmberHeart | Self::StormCoil | Self::FrostMirror => 280,
            Self::ThreefoldRelic => 340,
            Self::BloodContract => 320,
            Self::MarketBadge => 260,
            Self::AscendantCrown | Self::LegionStandard => 480,
            Self::ChaosDie | Self::LastOath => 450,
            Self::WorldAnchor => 500,
            Self::PrismaticEngine => 520,
        }
    }

    fn market_quality(self) -> MarketQuality {
        if self == Self::CorePatch || WHITE_EQUIPMENT.contains(&self) {
            MarketQuality::White
        } else if self == Self::SkillTuner || BLUE_EQUIPMENT.contains(&self) {
            MarketQuality::Blue
        } else if self == Self::BondCompass || PURPLE_EQUIPMENT.contains(&self) {
            MarketQuality::Purple
        } else if self == Self::SlowHourglass || ORANGE_EQUIPMENT.contains(&self) {
            MarketQuality::Orange
        } else {
            MarketQuality::Red
        }
    }

    fn equipment_index(self) -> Option<usize> {
        ALL_EQUIPMENT.iter().position(|item| *item == self)
    }

    fn is_consumable(self) -> bool {
        self.equipment_index().is_none()
    }

    /// Keep the observed five internal stock bands while presenting the same
    /// four build tiers used by heroes, skills and bonds.
    pub(crate) fn build_rarity(self) -> BuildRarity {
        match self.market_quality() {
            MarketQuality::White => BuildRarity::R,
            MarketQuality::Blue => BuildRarity::Sr,
            MarketQuality::Purple | MarketQuality::Orange => BuildRarity::Ssr,
            MarketQuality::Red => BuildRarity::Ur,
        }
    }

    pub(crate) fn effect_text(self, language: GameLanguage) -> &'static str {
        let (english, chinese) = match self {
            Self::CorePatch => ("The gate regains 200 life.", "城门恢复 200 点耐久。"),
            Self::SkillTuner => (
                "One more chance to deal other cards.",
                "多一次更换卡牌的机会。",
            ),
            Self::BondCompass => (
                "The next bond draft leans towards the bond you have most of.",
                "下一次羁绊抽取偏向进度最高的羁绊。",
            ),
            Self::SlowHourglass => (
                "All enemies move at 50% speed for 15 s.",
                "所有敌人移动速度降低 50%，持续 15 秒。",
            ),
            Self::RevivalSeed => (
                "The next deadly blow leaves you with 35% of your life.",
                "抵消下一次致命伤害，并保留 35% 生命。",
            ),
            Self::SerratedDisc => (
                "+22% attack, +3 armor pierced. Basic attacks splash for 30%.",
                "攻击力 +22%，护甲穿透 +3。普通攻击造成 30% 溅射。",
            ),
            Self::ArcLens => (
                "+18% spell radius, +10% spell power, +10% resistance pierced.",
                "法术范围 +18%，法术强度 +10%，法术穿透 +10%。",
            ),
            Self::HardenedPlate => ("+6 armor, +20% life.", "护甲 +6，最大生命 +20%。"),
            Self::SpiritDrum => ("Summons strike 25% faster.", "召唤物攻击速度 +25%。"),
            Self::WindBoots => (
                "+15% speed, +8% evasion, and you can dodge 15% sooner.",
                "移动速度 +15%，闪避率 +8%，闪避冷却 -15%。",
            ),
            Self::EchoCore => (
                "Every spell has a 20% chance to echo at 45% strength.",
                "技能有 20% 概率以 45% 威力回响。",
            ),
            Self::EmberHeart => (
                "+8% critical chance. Burns can be critical too.",
                "暴击率 +8%，燃烧伤害也可以暴击。",
            ),
            Self::StormCoil => (
                "Every 5th basic attack sends out chain lightning.",
                "每第 5 次普通攻击释放连锁闪电。",
            ),
            Self::FrostMirror => (
                "Enemies that die frozen burst into ice.",
                "冻结的敌人死亡时爆发寒冰。",
            ),
            Self::ThreefoldRelic => (
                "Attacks, spells and summons strengthen each other by 12%.",
                "攻击、法术与召唤互相强化 12%。",
            ),
            Self::BloodContract => (
                "+5% lifesteal. Below half your life you deal 40% more damage.",
                "吸血 +5%。生命低于一半时伤害 +40%。",
            ),
            Self::MarketBadge => ("Everything here costs 20% less.", "黑市价格降低 20%。"),
            Self::GuardianSeed => (
                "The gate regains 1 life a second, and every 30 s it shrugs off a blow.",
                "城门每秒恢复 1 点耐久，每 30 秒抵挡一次攻击。",
            ),
            Self::AscendantCrown => (
                "Your highest skill rises above its limit to rank 6 and gains 30% power.",
                "等级最高的技能突破上限升至 6 级，威力 +30%。",
            ),
            Self::ChaosDie => (
                "Every hit rolls for 0.7, 1.0 or 1.8 times its damage.",
                "每次伤害随机变为 0.7、1.0 或 1.8 倍。",
            ),
            Self::WorldAnchor => (
                "Bosses are 15% slower. Nothing can stun you for 1 s after a dodge.",
                "首领移动速度 -15%。闪避后 1 秒内免疫控制。",
            ),
            Self::LegionStandard => (
                "One more summon, and all of them take 30% more of your strength.",
                "召唤上限 +1，召唤物继承属性 +30%。",
            ),
            Self::PrismaticEngine => (
                "Fire, frost and lightning do 80% more after the hit and reach 40% further.",
                "元素的持续与连锁伤害 +80%，范围 +40%。",
            ),
            Self::LastOath => (
                "Saves you once from a deadly blow. For 8 s after it you deal 50% more damage.",
                "抵消一次致命伤害，之后 8 秒内伤害 +50%。",
            ),
        };
        language.pick(english, chinese)
    }

    pub(super) fn apply(
        self,
        session: &mut GameSession,
        build: &mut PlayerBuild,
        vitals: &mut HeroVitals,
        effects: &mut MarketEffects,
    ) {
        if let Some(index) = self.equipment_index() {
            effects.owned_equipment |= 1 << index;
        }

        match self {
            Self::CorePatch => {
                session.heal_gate(200.0);
            }
            Self::SkillTuner => {
                session.skill_rerolls = session.skill_rerolls.saturating_add(1);
                effects.skill_tuner_uses = effects.skill_tuner_uses.saturating_add(1);
            }
            Self::BondCompass => {
                effects.bond_compass_uses = effects.bond_compass_uses.saturating_add(1)
            }
            Self::SlowHourglass => effects.enemy_slow_remaining = 15.0,
            Self::RevivalSeed => effects.revival_seeds = effects.revival_seeds.saturating_add(1),
            Self::SerratedDisc => {
                effects.physical_penetration = 3.0;
                build.attack_damage *= 1.22;
                effects.splash_ratio = effects.splash_ratio.max(0.30);
            }
            Self::ArcLens => {
                effects.spell_penetration = 0.10;
                effects.spell_area_multiplier *= 1.18;
                effects.spell_power_multiplier *= 1.10;
            }
            Self::HardenedPlate => {
                let health_ratio = if vitals.max_health > 0.0 {
                    (vitals.health / vitals.max_health).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                vitals.command_health_multiplier *= 1.20;
                vitals.max_health *= 1.20;
                vitals.health = vitals.max_health * health_ratio;
                vitals.armor += 6.0;
            }
            Self::SpiritDrum => {
                effects.summon_attack_speed_multiplier *= 1.25;
            }
            Self::WindBoots => {
                effects.evasion = 0.08;
                build.move_speed *= 1.15;
                effects.dodge_cooldown_multiplier *= 0.85;
            }
            Self::EchoCore => effects.spell_echo_chance = 0.20,
            Self::EmberHeart => {
                effects.burns_can_crit = true;
                effects.critical_chance = 0.08;
            }
            Self::StormCoil => effects.storm_coil = true,
            Self::FrostMirror => effects.frost_mirror = true,
            Self::ThreefoldRelic => effects.threefold_multiplier = 1.12,
            Self::BloodContract => {
                effects.low_health_damage_multiplier = 1.40;
                effects.life_leech = 0.05;
            }
            Self::MarketBadge => {
                effects.market_discount = 0.20;
            }
            Self::GuardianSeed => effects.activate_guardian_seed(),
            Self::AscendantCrown => {
                if let Some(index) = highest_ranked_skill_index(build) {
                    build.skills[index] = build.skills[index].saturating_add(1).min(6);
                }
                effects.top_skill_power_multiplier = 1.30;
            }
            Self::ChaosDie => effects.chaos_die = true,
            Self::WorldAnchor => {
                effects.boss_speed_multiplier = 0.85;
                effects.world_anchor_control_guard = true;
            }
            Self::LegionStandard => {
                effects.summon_cap_bonus = effects.summon_cap_bonus.saturating_add(1);
                effects.summon_inherit_bonus += 0.30;
            }
            Self::PrismaticEngine => {
                effects.element_reaction_multiplier = 1.80;
                effects.element_reaction_area_multiplier = 1.40;
            }
            Self::LastOath => effects.last_oath_available = true,
        }
    }
}

fn highest_ranked_skill_index(build: &PlayerBuild) -> Option<usize> {
    build
        .skills
        .iter()
        .enumerate()
        .filter(|(_, rank)| **rank > 0)
        .max_by_key(|(index, rank)| (**rank, std::cmp::Reverse(*index)))
        .map(|(index, _)| index)
}

const fn chaos_multiplier_for_roll(roll: u32) -> f32 {
    match roll % 3 {
        0 => 0.7,
        1 => 1.0,
        _ => 1.8,
    }
}

fn roll_chaos_multiplier(rng: &mut RunRng) -> f32 {
    loop {
        let roll = rng.next_u32();
        // 2^32 is not divisible by three. Rejecting the single extra value
        // keeps all three outcomes exactly equiprobable.
        if roll != u32::MAX {
            return chaos_multiplier_for_roll(roll);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct MarketOffer {
    item: MarketItem,
}

impl MarketOffer {
    const PLACEHOLDER: Self = Self {
        item: MarketItem::CorePatch,
    };
}

#[derive(Resource, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct MarketState {
    offers: [MarketOffer; OFFER_COUNT],
    marked: [Option<MarketItem>; OFFER_COUNT],
    level: u8,
    manual_refreshes: u32,
    next_stock_at: f32,
    stock_generation: u32,
    #[serde(skip)]
    open: bool,
    #[serde(skip)]
    paused_by_market: bool,
    /// what has just happened at the stall
    #[serde(skip)]
    notice: String,
    #[serde(skip)]
    notice_timer: f32,
}

/// Puts other goods on the stall: with 0, 1, 2 .. everything there is lies there once.
#[cfg(test)]
pub(crate) fn test_stock(world: &mut World, turn: usize) -> bool {
    let all: Vec<_> = CONSUMABLES.into_iter().chain(ALL_EQUIPMENT).collect();
    let mut state = world.resource_mut::<MarketState>();
    for (place, offer) in state.offers.iter_mut().enumerate() {
        offer.item = all[(turn * OFFER_COUNT + place) % all.len()];
    }
    turn * OFFER_COUNT < all.len()
}

#[cfg(test)]
pub(crate) fn test_stock_generation(world: &World) -> u32 {
    world.resource::<MarketState>().stock_generation
}

impl Default for MarketState {
    fn default() -> Self {
        Self {
            offers: [MarketOffer::PLACEHOLDER; OFFER_COUNT],
            marked: [None; OFFER_COUNT],
            level: 1,
            manual_refreshes: 0,
            next_stock_at: MARKET_UNLOCK_AT + STOCK_INTERVAL,
            stock_generation: 0,
            open: false,
            paused_by_market: false,
            notice: String::new(),
            notice_timer: 0.0,
        }
    }
}

impl MarketState {
    /// Seconds until the traders come.
    pub(crate) fn closed_for(&self, session: &GameSession) -> f32 {
        (MARKET_UNLOCK_AT - session.elapsed).max(0.0)
    }

    /// He stands at the stall.
    pub(crate) fn open(&self) -> bool {
        self.open
    }

    /// What is on offer, what it costs him, and whether it is set aside.
    pub(crate) fn goods(
        &self,
        effects: &MarketEffects,
    ) -> impl Iterator<Item = (MarketItem, u32, bool)> {
        self.offers.iter().zip(&self.marked).map(|(offer, marked)| {
            let price = discounted_cost(offer.item.price(), effects);
            (offer.item, price, *marked == Some(offer.item))
        })
    }

    /// What the cheapest thing on offer costs that he does not have yet.
    pub(crate) fn cheapest(&self, effects: &MarketEffects) -> Option<u32> {
        self.offers
            .iter()
            .filter(|offer| !effects.owns(offer.item))
            .map(|offer| discounted_cost(offer.item.price(), effects))
            .min()
    }

    /// Says what has happened: at the stall if he stands there, over the battle otherwise.
    pub(crate) fn tell(&mut self, herald: Option<&mut Herald>, what: String, more: &str) {
        if self.open {
            self.notice = if more.is_empty() {
                what
            } else {
                format!("{what}: {more}")
            };
            self.notice_timer = NOTICE_SECONDS;
        } else if let Some(herald) = herald {
            herald.say(what, more, kit::GOLD);
        }
    }

    fn refresh_price(&self, effects: &MarketEffects) -> u32 {
        let tier = (self.manual_refreshes as usize).min(REFRESH_COSTS.len() - 1);
        discounted_cost(REFRESH_COSTS[tier], effects)
    }
}

fn market_level(bosses_defeated: u8) -> u8 {
    bosses_defeated
        .saturating_add(1)
        .clamp(1, MARKET_LEVEL_COUNT)
}

#[derive(Resource, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct MarketEffects {
    owned_equipment: u32,
    consumed_equipment: u32,
    skill_tuner_uses: u8,
    bond_compass_uses: u8,
    revival_seeds: u8,
    enemy_slow_remaining: f32,
    splash_ratio: f32,
    physical_penetration: f32,
    spell_penetration: f32,
    evasion: f32,
    critical_chance: f32,
    spell_area_multiplier: f32,
    spell_power_multiplier: f32,
    summon_attack_speed_multiplier: f32,
    dodge_cooldown_multiplier: f32,
    spell_echo_chance: f32,
    burns_can_crit: bool,
    storm_coil: bool,
    storm_coil_attacks: u64,
    frost_mirror: bool,
    threefold_multiplier: f32,
    low_health_damage_multiplier: f32,
    life_leech: f32,
    market_discount: f32,
    core_regen_per_second: f32,
    guardian_seed_owned: bool,
    guardian_intercept_remaining: f32,
    guardian_intercept_ready: bool,
    top_skill_power_multiplier: f32,
    chaos_die: bool,
    boss_speed_multiplier: f32,
    world_anchor_control_guard: bool,
    control_guard_remaining: f32,
    summon_cap_bonus: u8,
    summon_inherit_bonus: f32,
    element_reaction_multiplier: f32,
    element_reaction_area_multiplier: f32,
    last_oath_available: bool,
    last_oath_empowerment_remaining: f32,
}

impl Default for MarketEffects {
    fn default() -> Self {
        Self {
            owned_equipment: 0,
            consumed_equipment: 0,
            skill_tuner_uses: 0,
            bond_compass_uses: 0,
            revival_seeds: 0,
            enemy_slow_remaining: 0.0,
            splash_ratio: 0.0,
            physical_penetration: 0.0,
            spell_penetration: 0.0,
            evasion: 0.0,
            critical_chance: 0.0,
            spell_area_multiplier: 1.0,
            spell_power_multiplier: 1.0,
            summon_attack_speed_multiplier: 1.0,
            dodge_cooldown_multiplier: 1.0,
            spell_echo_chance: 0.0,
            burns_can_crit: false,
            storm_coil: false,
            storm_coil_attacks: 0,
            frost_mirror: false,
            threefold_multiplier: 1.0,
            low_health_damage_multiplier: 1.0,
            life_leech: 0.0,
            market_discount: 0.0,
            core_regen_per_second: 0.0,
            guardian_seed_owned: false,
            guardian_intercept_remaining: 0.0,
            guardian_intercept_ready: false,
            top_skill_power_multiplier: 1.0,
            chaos_die: false,
            boss_speed_multiplier: 1.0,
            world_anchor_control_guard: false,
            control_guard_remaining: 0.0,
            summon_cap_bonus: 0,
            summon_inherit_bonus: 0.0,
            element_reaction_multiplier: 1.0,
            element_reaction_area_multiplier: 1.0,
            last_oath_available: false,
            last_oath_empowerment_remaining: 0.0,
        }
    }
}

/// The names of everything the commander carries.
fn possessions(effects: &MarketEffects, forge: &CraftingState) -> Vec<&'static str> {
    (effects.equipment().into_iter().map(MarketItem::id))
        .chain(forge.equipment().into_iter().map(RecipeId::id))
        .collect()
}

pub fn equipment(world: &World) -> Vec<&'static str> {
    possessions(world.resource(), world.resource())
}

impl MarketEffects {
    pub(crate) fn equipment(&self) -> Vec<MarketItem> {
        ALL_EQUIPMENT
            .iter()
            .copied()
            .filter(|item| self.has(*item))
            .collect()
    }
    /// Owned and not yet part of something greater.
    pub(crate) fn has(&self, item: MarketItem) -> bool {
        item.equipment_index().is_some_and(|index| {
            (self.owned_equipment & !self.consumed_equipment) & (1 << index) != 0
        })
    }
    pub(crate) fn consume_equipment(&mut self, item: MarketItem) {
        if let Some(index) = item.equipment_index() {
            self.consumed_equipment |= 1 << index;
        }
    }
    pub(crate) fn apply_crafting_bonus(&mut self, recipe: RecipeId, vitals: &mut HeroVitals) {
        match recipe {
            RecipeId::Bloodreaver => {
                self.physical_penetration += 3.0;
                self.life_leech += 0.05;
            }
            RecipeId::AstralPrism => {
                self.spell_penetration += 0.10;
                self.spell_power_multiplier *= 1.15;
            }
            RecipeId::StormBastion => {
                vitals.armor += 4.0;
                self.evasion += 0.05;
            }
            RecipeId::Suncoil => {
                self.critical_chance += 0.05;
                self.spell_power_multiplier *= 1.15;
            }
            RecipeId::NightCrown => {
                self.physical_penetration += 4.0;
                self.life_leech += 0.05;
                vitals.armor += 4.0;
            }
            RecipeId::WorldEngine => {
                self.spell_penetration += 0.10;
                self.spell_echo_chance = (self.spell_echo_chance + 0.10).min(1.0);
            }
        }
    }

    fn owns(&self, item: MarketItem) -> bool {
        item.equipment_index()
            .is_some_and(|index| self.owned_equipment & (1 << index) != 0)
    }

    pub(crate) fn enemy_movement_multiplier(&self, is_boss: bool) -> f32 {
        let slow = if self.enemy_slow_remaining > 0.0 {
            0.5
        } else {
            1.0
        };
        let anchor = if is_boss {
            self.boss_speed_multiplier
        } else {
            1.0
        };
        slow * anchor
    }

    pub(crate) fn dodge_cooldown_multiplier(&self) -> f32 {
        self.dodge_cooldown_multiplier
    }

    pub(crate) fn splash_ratio(&self) -> f32 {
        self.splash_ratio
    }

    pub(crate) fn spell_area_multiplier(&self) -> f32 {
        self.spell_area_multiplier
    }

    pub(crate) fn effective_spell_power(&self, base: f32) -> f32 {
        base * self.spell_power_multiplier
    }

    pub(crate) fn effective_summon_power(&self, base: f32) -> f32 {
        base * (1.0 + self.summon_inherit_bonus)
    }

    pub(crate) fn summon_attack_speed_multiplier(&self) -> f32 {
        self.summon_attack_speed_multiplier
    }

    pub(crate) fn spell_echo_chance(&self) -> f32 {
        self.spell_echo_chance
    }

    pub(crate) fn burns_can_crit(&self) -> bool {
        self.burns_can_crit
    }

    pub(crate) fn record_basic_attack(&mut self) -> bool {
        if !self.storm_coil {
            return false;
        }
        self.storm_coil_attacks = self.storm_coil_attacks.wrapping_add(1);
        self.storm_coil_attacks.is_multiple_of(5)
    }

    pub(crate) fn frost_mirror_enabled(&self) -> bool {
        self.frost_mirror
    }

    pub(crate) fn threefold_multiplier(&self) -> f32 {
        self.threefold_multiplier
    }

    pub(crate) fn low_health_damage_multiplier(&self, vitals: &HeroVitals) -> f32 {
        if vitals.alive && vitals.max_health > 0.0 && vitals.health / vitals.max_health <= 0.50 {
            self.low_health_damage_multiplier
        } else {
            1.0
        }
    }

    pub(crate) fn physical_penetration(&self) -> f32 {
        self.physical_penetration
    }
    pub(crate) fn spell_penetration(&self) -> f32 {
        self.spell_penetration
    }
    pub(crate) fn evasion(&self) -> f32 {
        self.evasion
    }
    pub(crate) fn critical_chance(&self) -> f32 {
        self.critical_chance
    }

    pub(crate) fn life_leech(&self) -> f32 {
        self.life_leech
    }

    pub(crate) fn top_skill_multiplier(&self, skill_index: Option<u8>, build: &PlayerBuild) -> f32 {
        if highest_ranked_skill_index(build)
            .is_some_and(|highest| skill_index.map(usize::from) == Some(highest))
        {
            self.top_skill_power_multiplier
        } else {
            1.0
        }
    }

    pub(crate) fn chaos_damage_bounds(&self) -> (f32, f32) {
        if self.chaos_die {
            (chaos_multiplier_for_roll(0), chaos_multiplier_for_roll(2))
        } else {
            (1.0, 1.0)
        }
    }

    pub(crate) fn chaos_damage_multiplier(&self, rng: &mut RunRng) -> f32 {
        if !self.chaos_die {
            return 1.0;
        }
        roll_chaos_multiplier(rng)
    }

    pub(crate) fn summon_cap_bonus(&self) -> u8 {
        self.summon_cap_bonus
    }

    pub(crate) fn element_reaction_multiplier(&self) -> f32 {
        self.element_reaction_multiplier
    }

    pub(crate) fn element_reaction_area_multiplier(&self) -> f32 {
        self.element_reaction_area_multiplier
    }

    pub(crate) fn last_oath_damage_multiplier(&self) -> f32 {
        if self.last_oath_empowerment_remaining > 0.0 {
            LAST_OATH_DAMAGE_MULTIPLIER
        } else {
            1.0
        }
    }

    pub(crate) fn begin_dodge_control_guard(&mut self) {
        if self.world_anchor_control_guard {
            self.control_guard_remaining = WORLD_ANCHOR_CONTROL_GUARD_SECONDS;
        }
    }

    pub(crate) fn try_apply_hero_stun(&self, vitals: &mut HeroVitals, duration: f32) -> bool {
        if self.control_guard_remaining > 0.0 || duration <= 0.0 {
            return false;
        }
        vitals.stunned_remaining = vitals.stunned_remaining.max(duration);
        true
    }

    pub(crate) fn bond_compass_available(&self) -> bool {
        self.bond_compass_uses > 0
    }

    pub(crate) fn consume_bond_compass(&mut self) -> bool {
        if self.bond_compass_uses == 0 {
            return false;
        }
        self.bond_compass_uses -= 1;
        true
    }

    pub(crate) fn intercept_hero_fatal(&mut self, vitals: &mut HeroVitals) -> bool {
        if self.last_oath_available {
            self.last_oath_available = false;
            self.last_oath_empowerment_remaining = LAST_OATH_EMPOWERMENT_SECONDS;
        } else if self.revival_seeds > 0 {
            self.revival_seeds -= 1;
        } else {
            return false;
        }

        vitals.alive = true;
        vitals.health =
            (vitals.max_health * FATAL_RECOVERY_RATIO).clamp(1.0, vitals.max_health.max(1.0));
        vitals.revive_remaining = 0.0;
        vitals.invulnerable_remaining = vitals
            .invulnerable_remaining
            .max(FATAL_INVULNERABILITY_SECONDS);
        true
    }

    #[allow(dead_code)]
    pub(crate) fn last_oath_empowerment_remaining(&self) -> f32 {
        self.last_oath_empowerment_remaining
    }

    pub(crate) fn try_intercept_ordinary_breach(&mut self) -> bool {
        if !self.guardian_seed_owned || !self.guardian_intercept_ready {
            return false;
        }
        self.guardian_intercept_ready = false;
        self.guardian_intercept_remaining = GUARDIAN_INTERCEPT_COOLDOWN_SECONDS;
        true
    }

    fn activate_guardian_seed(&mut self) {
        self.core_regen_per_second = 1.0;
        self.guardian_seed_owned = true;
        self.guardian_intercept_ready = false;
        self.guardian_intercept_remaining = GUARDIAN_INTERCEPT_COOLDOWN_SECONDS;
    }

    fn advance(&mut self, delta: f32) {
        self.enemy_slow_remaining = (self.enemy_slow_remaining - delta).max(0.0);
        self.control_guard_remaining = (self.control_guard_remaining - delta).max(0.0);
        self.last_oath_empowerment_remaining =
            (self.last_oath_empowerment_remaining - delta).max(0.0);
        if self.guardian_seed_owned && !self.guardian_intercept_ready {
            self.guardian_intercept_remaining =
                (self.guardian_intercept_remaining - delta).max(0.0);
            if self.guardian_intercept_remaining <= 0.0001 {
                self.guardian_intercept_remaining = 0.0;
                self.guardian_intercept_ready = true;
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn with_revival_seed_for_test() -> Self {
        Self {
            revival_seeds: 1,
            ..default()
        }
    }
}

/// Opens the market.
#[derive(Component)]
pub(crate) struct MarketButton;

fn lay_in_stock(
    mut state: ResMut<MarketState>,
    effects: Res<MarketEffects>,
    mut rng: ResMut<RunRng>,
) {
    let level = state.level;
    reroll_all(&mut state, &effects, &mut rng, level);
}

fn maintain_market_stock(
    session: Res<GameSession>,
    effects: Res<MarketEffects>,
    mut state: ResMut<MarketState>,
    mut rng: ResMut<RunRng>,
) {
    state.level = market_level(session.bosses_defeated);
    if session.elapsed < MARKET_UNLOCK_AT {
        return;
    }
    while session.elapsed >= state.next_stock_at {
        let level = state.level;
        reroll_all(&mut state, &effects, &mut rng, level);
        state.next_stock_at += STOCK_INTERVAL;
        state.stock_generation = state.stock_generation.saturating_add(1);
    }
}

/// What he does at the stall, and what the market does for him by itself.
#[expect(clippy::too_many_arguments, reason = "a purchase reaches everything")]
fn act(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    language: Res<GameLanguage>,
    mut state: ResMut<MarketState>,
    mut effects: ResMut<MarketEffects>,
    mut session: ResMut<GameSession>,
    mut build: ResMut<PlayerBuild>,
    mut vitals: ResMut<HeroVitals>,
    mut rng: ResMut<RunRng>,
    mut herald: Option<ResMut<Herald>>,
    entry: Query<&kit::Tap, With<MarketButton>>,
    deals: Query<(&Deal, &kit::Tap)>,
) {
    let language = *language;
    let deal = deals.iter().find(|(_, tap)| tap.0).map(|(deal, _)| *deal);
    let toggled = keyboard.just_pressed(KeyCode::KeyB) || entry.iter().any(|tap| tap.0);
    if state.open {
        if toggled || deal == Some(Deal::Leave) || keyboard.just_pressed(KeyCode::Escape) {
            close_market(&mut state, &mut session);
        }
    } else if toggled && !session.paused && !session.finished {
        let wait = state.closed_for(&session).ceil() as u32;
        if wait > 0 {
            state.tell(
                herald.as_deref_mut(),
                language
                    .pick("The black market is not here yet", "黑市尚未开张")
                    .into(),
                &format!(
                    "{} {}:{:02}",
                    language.pick("It comes in", "剩余"),
                    wait / 60,
                    wait % 60
                ),
            );
        } else {
            state.open = true;
            state.paused_by_market = true;
            session.paused = true;
        }
    }

    let number = kit::number_pressed(&keyboard).filter(|place| *place < OFFER_COUNT);
    match deal.or(number.map(Deal::Take)).filter(|_| state.open) {
        Some(Deal::Take(place)) if place < OFFER_COUNT => {
            let item = state.offers[place].item;
            match purchase_offer(
                place,
                &mut state,
                &mut effects,
                &mut session,
                &mut build,
                &mut vitals,
                &mut rng,
            ) {
                PurchaseOutcome::Bought(item) => {
                    let what = bought(language, &[item]);
                    state.tell(None, what, "");
                    audio::play(&mut commands, Cue::Buy);
                }
                PurchaseOutcome::Unaffordable(_) => {
                    let kept = state.marked[place] == Some(item);
                    state.marked[place] = (!kept).then_some(item);
                    audio::play(&mut commands, Cue::Deny);
                }
                PurchaseOutcome::Owned | PurchaseOutcome::Hidden => {}
            }
        }
        Some(Deal::Fresh) => {
            let price = state.refresh_price(&effects);
            if session.kills >= price {
                session.kills -= price;
                state.manual_refreshes = state.manual_refreshes.saturating_add(1);
                let level = state.level;
                reroll_all(&mut state, &effects, &mut rng, level);
            }
        }
        _ => {}
    }

    if session.elapsed >= MARKET_UNLOCK_AT && !session.finished {
        let goods = process_auto_purchases(
            &mut state,
            &mut effects,
            &mut session,
            &mut build,
            &mut vitals,
            &mut rng,
        );
        if !goods.is_empty() {
            let more = if let [item] = goods[..] {
                item.effect_text(language)
            } else {
                ""
            };
            state.tell(herald.as_deref_mut(), bought(language, &goods), more);
            audio::play(&mut commands, Cue::Buy);
        }
    }
}

fn bought(language: GameLanguage, items: &[MarketItem]) -> String {
    let names: Vec<_> = items.iter().map(|item| item.name(language)).collect();
    if language.is_chinese() {
        format!("已购得{}", names.join("、"))
    } else {
        format!("Bought: {}", names.join(", "))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PurchaseOutcome {
    Bought(MarketItem),
    Unaffordable(u32),
    Owned,
    Hidden,
}

fn purchase_offer(
    index: usize,
    state: &mut MarketState,
    effects: &mut MarketEffects,
    session: &mut GameSession,
    build: &mut PlayerBuild,
    vitals: &mut HeroVitals,
    rng: &mut RunRng,
) -> PurchaseOutcome {
    if index >= OFFER_COUNT {
        return PurchaseOutcome::Hidden;
    }
    let item = state.offers[index].item;
    if effects.owns(item) {
        state.marked[index] = None;
        let level = state.level;
        replace_offer(index, state, effects, rng, level);
        return PurchaseOutcome::Owned;
    }

    let price = discounted_cost(item.price(), effects);
    if session.kills < price {
        return PurchaseOutcome::Unaffordable(price - session.kills);
    }

    session.kills -= price;
    item.apply(session, build, vitals, effects);
    state.marked[index] = None;
    let level = state.level;
    replace_offer(index, state, effects, rng, level);
    PurchaseOutcome::Bought(item)
}

fn process_auto_purchases(
    state: &mut MarketState,
    effects: &mut MarketEffects,
    session: &mut GameSession,
    build: &mut PlayerBuild,
    vitals: &mut HeroVitals,
    rng: &mut RunRng,
) -> Vec<MarketItem> {
    let mut bought = Vec::new();
    for index in 0..OFFER_COUNT {
        let Some(marked_item) = state.marked[index] else {
            continue;
        };
        if state.offers[index].item != marked_item {
            state.marked[index] = None;
            continue;
        }
        match purchase_offer(index, state, effects, session, build, vitals, rng) {
            PurchaseOutcome::Bought(item) => bought.push(item),
            PurchaseOutcome::Owned => {}
            PurchaseOutcome::Unaffordable(_) | PurchaseOutcome::Hidden => continue,
        }
    }
    bought
}

fn tick_market_effects(
    time: Res<Time>,
    mut session: ResMut<GameSession>,
    mut effects: ResMut<MarketEffects>,
) {
    if session.paused || session.finished {
        return;
    }
    let delta = time.delta_secs();
    effects.advance(delta);
    if effects.core_regen_per_second > 0.0 {
        session.heal_gate(effects.core_regen_per_second * delta);
    }
}

fn tick_market_notice(time: Res<Time<Real>>, mut state: ResMut<MarketState>) {
    if state.notice_timer <= 0.0 {
        return;
    }
    state.notice_timer = (state.notice_timer - time.delta_secs()).max(0.0);
    if state.notice_timer == 0.0 {
        state.notice.clear();
    }
}

fn close_market(state: &mut MarketState, session: &mut GameSession) {
    state.open = false;
    state.notice.clear();
    if state.paused_by_market {
        if !session.finished {
            session.paused = false;
        }
        state.paused_by_market = false;
    }
}

fn discounted_cost(price: u32, effects: &MarketEffects) -> u32 {
    (price as f32 * (1.0 - effects.market_discount)).ceil() as u32
}

fn reroll_all(state: &mut MarketState, effects: &MarketEffects, rng: &mut RunRng, level: u8) {
    state.marked = [None; OFFER_COUNT];
    let mut selected = [MarketItem::CorePatch; OFFER_COUNT];
    for index in 0..OFFER_COUNT {
        let offer = roll_slot(index, effects, rng, level, &selected[..index]);
        state.offers[index] = offer;
        selected[index] = offer.item;
    }
}

fn replace_offer(
    index: usize,
    state: &mut MarketState,
    effects: &MarketEffects,
    rng: &mut RunRng,
    level: u8,
) {
    let selected = state.offers.map(|offer| offer.item);
    state.offers[index] = roll_slot(index, effects, rng, level, &selected);
    state.marked[index] = None;
}

fn roll_slot(
    index: usize,
    effects: &MarketEffects,
    rng: &mut RunRng,
    level: u8,
    avoid: &[MarketItem],
) -> MarketOffer {
    let rarity = roll_market_quality(level, rng);
    let item = match index {
        0 | 1 => roll_equipment(rarity, effects, rng, avoid),
        2 => roll_consumable(rarity, rng, avoid),
        _ if rng.next_u32().is_multiple_of(4) => roll_consumable(rarity, rng, avoid),
        _ => roll_equipment(rarity, effects, rng, avoid),
    };
    MarketOffer { item }
}

fn roll_consumable(rarity: MarketQuality, rng: &mut RunRng, avoid: &[MarketItem]) -> MarketItem {
    let preferred = CONSUMABLES[rarity.index()];
    if !avoid.contains(&preferred) {
        return preferred;
    }
    let start = rng.next_u32() as usize % CONSUMABLES.len();
    for offset in 0..CONSUMABLES.len() {
        let candidate = CONSUMABLES[(start + offset) % CONSUMABLES.len()];
        if !avoid.contains(&candidate) {
            return candidate;
        }
    }
    preferred
}

fn roll_equipment(
    rarity: MarketQuality,
    effects: &MarketEffects,
    rng: &mut RunRng,
    avoid: &[MarketItem],
) -> MarketItem {
    let pool: &[MarketItem] = match rarity {
        MarketQuality::White => &WHITE_EQUIPMENT,
        MarketQuality::Blue => &BLUE_EQUIPMENT,
        MarketQuality::Purple => &PURPLE_EQUIPMENT,
        MarketQuality::Orange => &ORANGE_EQUIPMENT,
        MarketQuality::Red => &RED_EQUIPMENT,
    };
    for _ in 0..pool.len() * 2 {
        let candidate = pool[rng.next_u32() as usize % pool.len()];
        if !effects.owns(candidate) && !avoid.contains(&candidate) {
            return candidate;
        }
    }
    if let Some(candidate) = ALL_EQUIPMENT
        .iter()
        .find(|candidate| !effects.owns(**candidate) && !avoid.contains(candidate))
    {
        *candidate
    } else {
        roll_consumable(rarity, rng, avoid)
    }
}

fn market_quality_for_roll(level: u8, roll: u8) -> MarketQuality {
    let weights = RARITY_WEIGHTS[(level.clamp(1, MARKET_LEVEL_COUNT) - 1) as usize];
    let mut upper = 0_u8;
    for (rarity, weight) in MarketQuality::ALL.into_iter().zip(weights) {
        upper = upper.saturating_add(weight);
        if roll < upper {
            return rarity;
        }
    }
    MarketQuality::Red
}

fn roll_market_quality(level: u8, rng: &mut RunRng) -> MarketQuality {
    let roll = (rng.next_u32() % 100) as u8;
    market_quality_for_roll(level, roll)
}

pub(crate) fn reset_run(world: &mut World) {
    let effects = MarketEffects::default();
    let mut state = MarketState::default();
    // The new expedition seed is installed before resetting market stock.
    // First unlock must expose genuine offers, without charging for a refresh.
    reroll_all(&mut state, &effects, &mut world.resource_mut::<RunRng>(), 1);
    world.insert_resource(state);
    world.insert_resource(effects);
}

#[cfg(test)]
pub(crate) fn purchased_attribute_equipment_for_test() -> (PlayerBuild, HeroVitals, MarketEffects) {
    let mut state = MarketState::default();
    let mut effects = MarketEffects::default();
    let mut session = GameSession {
        kills: 10000,
        ..default()
    };
    let mut build = PlayerBuild::default();
    let mut vitals = HeroVitals::default();
    let mut rng = RunRng::default();
    for item in [
        MarketItem::SerratedDisc,
        MarketItem::ArcLens,
        MarketItem::WindBoots,
        MarketItem::HardenedPlate,
        MarketItem::BloodContract,
        MarketItem::EmberHeart,
    ] {
        state.offers[0] = MarketOffer { item };
        let balance = session.kills;
        assert_eq!(
            purchase_offer(
                0,
                &mut state,
                &mut effects,
                &mut session,
                &mut build,
                &mut vitals,
                &mut rng
            ),
            PurchaseOutcome::Bought(item)
        );
        assert_eq!(session.kills, balance - item.price());
        state.offers[0] = MarketOffer { item };
        assert_eq!(
            purchase_offer(
                0,
                &mut state,
                &mut effects,
                &mut session,
                &mut build,
                &mut vitals,
                &mut rng
            ),
            PurchaseOutcome::Owned
        );
        assert_eq!(session.kills, balance - item.price());
    }
    (build, vitals, effects)
}

#[cfg(test)]
pub(crate) fn purchased_crafting_materials_for_test() -> (PlayerBuild, HeroVitals, MarketEffects) {
    let mut state = MarketState::default();
    let mut effects = MarketEffects::default();
    let mut session = GameSession {
        kills: 10000,
        ..default()
    };
    let mut build = PlayerBuild::default();
    let mut vitals = HeroVitals::default();
    let mut rng = RunRng::default();
    for item in [
        MarketItem::SerratedDisc,
        MarketItem::BloodContract,
        MarketItem::HardenedPlate,
        MarketItem::WindBoots,
        MarketItem::AscendantCrown,
        MarketItem::ArcLens,
        MarketItem::EchoCore,
        MarketItem::EmberHeart,
        MarketItem::StormCoil,
        MarketItem::PrismaticEngine,
    ] {
        state.offers[0] = MarketOffer { item };
        assert_eq!(
            purchase_offer(
                0,
                &mut state,
                &mut effects,
                &mut session,
                &mut build,
                &mut vitals,
                &mut rng
            ),
            PurchaseOutcome::Bought(item)
        );
    }
    (build, vitals, effects)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn consumed_crafting_material_cannot_be_bought_again_or_reapply_its_stats() {
        let (mut build, mut vitals, mut effects) = purchased_attribute_equipment_for_test();
        assert!(super::CraftingState::default().craft(
            super::super::RecipeId::Bloodreaver,
            &mut effects,
            &mut vitals
        ));
        let mut state = MarketState::default();
        state.offers[0] = MarketOffer {
            item: MarketItem::SerratedDisc,
        };
        let mut session = GameSession {
            kills: 1000,
            ..default()
        };
        let before = build.attack_damage;
        assert_eq!(
            purchase_offer(
                0,
                &mut state,
                &mut effects,
                &mut session,
                &mut build,
                &mut vitals,
                &mut RunRng::default()
            ),
            PurchaseOutcome::Owned
        );
        assert_eq!(session.kills, 1000);
        assert_eq!(build.attack_damage, before);
        assert_eq!(effects.physical_penetration(), 6.0);
        assert!(!effects.equipment().contains(&MarketItem::SerratedDisc));
    }

    #[test]
    fn purchased_equipment_unlocks_real_stats_once_and_bond_runtime_matches_the_sheet() {
        let (build, vitals, effects) = purchased_attribute_equipment_for_test();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<GameSession>()
            .insert_resource(build)
            .insert_resource(vitals)
            .insert_resource(effects)
            .add_plugins(super::super::bonds::BondsPlugin);
        app.update();
        let runtime = app.world().resource::<super::super::bonds::BondRuntime>();
        let snapshot = super::super::hero_stats::HeroStatsSnapshot::capture(
            app.world().resource::<HeroVitals>(),
            app.world().resource::<PlayerBuild>(),
            runtime,
            app.world().resource::<MarketEffects>(),
            &super::super::hero_abilities::HeroAttackSpeedModifier::default(),
        );
        assert_eq!(snapshot.armor, 6.0);
        assert_eq!(snapshot.physical_penetration, 3.0);
        assert!((snapshot.spell_penetration - 0.10).abs() < 0.0001);
        assert!((snapshot.evasion - 0.08).abs() < 0.0001);
        assert!((snapshot.crit_chance - 0.13).abs() < 0.0001);
        assert!((snapshot.life_leech - 0.05).abs() < 0.0001);
        assert!(runtime.evade(0.079));
        assert!(!runtime.evade(0.08));
        assert_eq!(
            super::super::bonds::critical_multiplier(
                runtime,
                false,
                super::super::bonds::DamageProfile::PHYSICAL_ATTACK,
                0.12
            ),
            runtime.critical_damage()
        );
        let mut vitals = app.world().resource::<HeroVitals>().clone();
        let expected = 100.0 * 100.0 / 130.0;
        assert!((vitals.take_physical_damage(100.0) - expected).abs() < 0.001);
        let kind = super::super::HeroKind::StoneWarden;
        vitals.synchronize_level(kind, 10);
        let own = super::super::content::HEROES[kind.index()].armor;
        assert_eq!(vitals.armor, own + 6.0);
    }

    /// Presses a button of the stall.
    fn deal(app: &mut App, wanted: Deal) {
        let world = app.world_mut();
        let button = world
            .query::<(Entity, &Deal)>()
            .iter(world)
            .find_map(|(entity, deal)| (*deal == wanted).then_some(entity))
            .expect("the stall has this button");
        world.entity_mut(button).insert(kit::Tap(true));
        app.update();
        if let Ok(mut button) = app.world_mut().get_entity_mut(button) {
            button.insert(kit::Tap(false));
        }
    }

    fn line(app: &mut App, wanted: stall::Line) -> String {
        let world = app.world_mut();
        world
            .query::<(&stall::Line, &Text)>()
            .iter(world)
            .find_map(|(line, text)| (*line == wanted).then(|| text.0.clone()))
            .expect("the stall has this line")
    }

    /// Somebody has just bought the first thing on offer and has 37 skulls left.
    fn after_a_purchase() -> (App, String) {
        let mut app = test_app(MARKET_UNLOCK_AT + 1.0);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(500),
        ));
        let item = app.world().resource::<MarketState>().offers[0].item;
        assert!(!item.is_consumable());
        app.world_mut().resource_mut::<GameSession>().kills = item.price() + 37;
        tap_b(&mut app);
        deal(&mut app, Deal::Take(0));
        assert!(app.world().resource::<MarketEffects>().owns(item));
        (app, item.name(GameLanguage::English).to_owned())
    }

    #[test]
    fn a_purchase_shows_at_once_what_is_left_and_what_was_bought() {
        let (mut app, name) = after_a_purchase();
        assert_eq!(app.world().resource::<GameSession>().kills, 37);
        assert_eq!(line(&mut app, stall::Line::Purse), "37");
        assert_eq!(line(&mut app, stall::Line::Restock), "New goods in 2:59");
        assert_eq!(
            line(&mut app, stall::Line::Notice),
            format!("Bought: {name}")
        );
        assert!(app.world().resource::<GameSession>().paused);
    }

    #[test]
    fn a_purchase_takes_what_lies_in_the_place_that_was_pressed_at_the_lowered_price() {
        let mut app = test_app(MARKET_UNLOCK_AT + 1.0);
        app.world_mut()
            .resource_mut::<MarketEffects>()
            .market_discount = 0.20;
        app.world_mut().resource_mut::<MarketState>().offers[2].item = MarketItem::HardenedPlate;
        app.world_mut().resource_mut::<GameSession>().kills = 424;
        tap_b(&mut app);
        deal(&mut app, Deal::Take(2));
        assert_eq!(app.world().resource::<GameSession>().kills, 280);
        assert!(
            app.world()
                .resource::<MarketEffects>()
                .owns(MarketItem::HardenedPlate)
        );
        assert_ne!(
            app.world().resource::<MarketState>().offers[2].item,
            MarketItem::HardenedPlate
        );
    }

    #[test]
    fn what_has_just_happened_fades_while_the_battle_stands_still() {
        let (mut app, _) = after_a_purchase();
        app.world_mut()
            .resource_mut::<Time<bevy::time::Virtual>>()
            .pause();
        let stock = app.world().resource::<MarketState>().offers;
        for _ in 0..8 {
            app.update();
        }
        assert_eq!(line(&mut app, stall::Line::Notice), "");
        assert_eq!(line(&mut app, stall::Line::Purse), "37");
        assert_eq!(
            app.world().resource::<GameSession>().elapsed,
            MARKET_UNLOCK_AT + 1.0
        );
        assert!(app.world().resource::<GameSession>().paused);
        assert_eq!(app.world().resource::<MarketState>().offers, stock);
    }

    #[test]
    fn the_stall_speaks_the_language_that_is_chosen_and_keeps_its_goods() {
        let mut app = test_app(MARKET_UNLOCK_AT);
        tap_b(&mut app);
        let offers = app.world().resource::<MarketState>().offers;
        let rng = app.world().resource::<RunRng>().state();
        *app.world_mut().resource_mut::<GameLanguage>() = GameLanguage::SimplifiedChinese;
        app.update();
        assert_eq!(line(&mut app, stall::Line::Restock), "补货倒计时 3:00");
        assert_eq!(app.world().resource::<MarketState>().offers, offers);
        assert_eq!(app.world().resource::<RunRng>().state(), rng);
    }

    #[test]
    fn other_goods_cost_skulls_and_more_every_time() {
        let mut app = test_app(MARKET_UNLOCK_AT);
        app.world_mut().resource_mut::<GameSession>().kills = 150;
        tap_b(&mut app);
        deal(&mut app, Deal::Fresh);
        assert_eq!(app.world().resource::<GameSession>().kills, 90);
        deal(&mut app, Deal::Fresh);
        assert_eq!(app.world().resource::<GameSession>().kills, 10);
        let offers = app.world().resource::<MarketState>().offers;
        deal(&mut app, Deal::Fresh);
        assert_eq!(app.world().resource::<GameSession>().kills, 10);
        assert_eq!(app.world().resource::<MarketState>().offers, offers);
    }

    #[test]
    fn every_market_item_has_distinct_complete_bilingual_copy() {
        let items: Vec<_> = CONSUMABLES.into_iter().chain(ALL_EQUIPMENT).collect();
        assert_eq!(items.len(), 24);
        assert_eq!(items.iter().copied().collect::<HashSet<_>>().len(), 24);

        for item in items {
            let english_name = item.name(GameLanguage::English);
            let chinese_name = item.name(GameLanguage::SimplifiedChinese);
            let english_effect = item.effect_text(GameLanguage::English);
            let chinese_effect = item.effect_text(GameLanguage::SimplifiedChinese);
            assert!(!english_name.is_empty());
            assert!(!chinese_name.is_empty());
            assert!(!english_effect.is_empty());
            assert!(!chinese_effect.is_empty());
            assert_ne!(english_name, chinese_name);
            assert_ne!(english_effect, chinese_effect);
        }
    }

    fn apply_item_for_test(
        item: MarketItem,
    ) -> (GameSession, PlayerBuild, HeroVitals, MarketEffects) {
        let mut session = GameSession::default();
        let mut build = PlayerBuild::default();
        let mut vitals = HeroVitals::default();
        let mut effects = MarketEffects::default();
        item.apply(&mut session, &mut build, &mut vitals, &mut effects);
        (session, build, vitals, effects)
    }

    fn test_app(elapsed: f32) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<GameSession>()
            .init_resource::<PlayerBuild>()
            .init_resource::<HeroVitals>()
            .init_resource::<RunRng>()
            .add_plugins(MarketPlugin);
        app.world_mut().resource_mut::<GameSession>().elapsed = elapsed;
        app.update();
        app
    }

    fn tap_b(app: &mut App) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyB);
        app.update();
        let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        input.release(KeyCode::KeyB);
        input.clear();
    }

    #[test]
    fn five_internal_market_bands_present_the_shared_four_build_tiers() {
        assert_eq!(MarketItem::CorePatch.build_rarity(), BuildRarity::R);
        assert_eq!(MarketItem::SkillTuner.build_rarity(), BuildRarity::Sr);
        assert_eq!(MarketItem::BondCompass.build_rarity(), BuildRarity::Ssr);
        assert_eq!(MarketItem::SlowHourglass.build_rarity(), BuildRarity::Ssr);
        assert_eq!(MarketItem::RevivalSeed.build_rarity(), BuildRarity::Ur);
        assert_eq!(MarketItem::ThreefoldRelic.build_rarity(), BuildRarity::Ssr);
        assert_eq!(MarketItem::AscendantCrown.build_rarity(), BuildRarity::Ssr);
    }

    #[test]
    fn the_stall_stands_only_while_the_market_is_open_and_holds_the_battle() {
        fn stalls(app: &mut App) -> usize {
            let world = app.world_mut();
            world
                .query_filtered::<Entity, With<stall::Stall>>()
                .iter(world)
                .count()
        }
        let mut app = test_app(MARKET_UNLOCK_AT - 1.0);
        tap_b(&mut app);
        assert!(!app.world().resource::<MarketState>().open);
        assert!(!app.world().resource::<GameSession>().paused);
        assert_eq!(stalls(&mut app), 0);

        app.world_mut().resource_mut::<GameSession>().elapsed = MARKET_UNLOCK_AT;
        tap_b(&mut app);
        assert!(app.world().resource::<MarketState>().open);
        assert!(app.world().resource::<GameSession>().paused);
        assert_eq!(stalls(&mut app), 1);

        tap_b(&mut app);
        assert!(!app.world().resource::<MarketState>().open);
        assert!(!app.world().resource::<GameSession>().paused);
        assert_eq!(stalls(&mut app), 0);

        tap_b(&mut app);
        deal(&mut app, Deal::Leave);
        assert!(!app.world().resource::<GameSession>().paused);
        assert_eq!(stalls(&mut app), 0);
    }

    fn expedition_market_app(seed: u64) -> App {
        let mut app = test_app(0.0);
        app.init_resource::<super::super::CampaignProgress>()
            .init_resource::<super::super::CampaignRun>()
            .init_resource::<super::super::RunRequest>()
            .add_plugins(super::super::run_reset::RunResetPlugin);
        app.world_mut().insert_resource(super::super::RunSeed(seed));
        app
    }

    #[test]
    fn real_expedition_reset_has_random_equipment_stock_at_first_unlock() {
        let mut app = expedition_market_app(77);
        super::super::run_reset::reset_run(app.world_mut(), 0);
        let seed = app.world().resource::<super::super::RunSeed>().0;
        assert_eq!(seed, 78);
        let mut expected_rng = RunRng::from_seed(seed);
        let mut expected = MarketState::default();
        reroll_all(
            &mut expected,
            &MarketEffects::default(),
            &mut expected_rng,
            1,
        );
        let initial_offers = app.world().resource::<MarketState>().offers;
        assert_eq!(
            initial_offers, expected.offers,
            "first stock uses the actual new expedition seed"
        );
        assert!(!initial_offers[0].item.is_consumable());
        assert!(!initial_offers[1].item.is_consumable());
        assert_eq!(
            app.world().resource::<RunRng>().state(),
            expected_rng.state()
        );
        app.world_mut().resource_mut::<GameSession>().elapsed = MARKET_UNLOCK_AT;
        app.update();
        let stock = app.world().resource::<MarketState>();
        assert_eq!(
            stock.offers, initial_offers,
            "unlock does not discard the valid first stock"
        );
        assert_eq!(stock.stock_generation, 0);
        assert_eq!(stock.next_stock_at, MARKET_UNLOCK_AT + STOCK_INTERVAL);
        assert_eq!(stock.manual_refreshes, 0);
    }

    #[test]
    fn defeat_retry_discards_old_market_and_rolls_from_the_next_run_seed() {
        let mut app = expedition_market_app(77);
        super::super::run_reset::reset_run(app.world_mut(), 0);
        {
            let mut old = app.world_mut().resource_mut::<MarketState>();
            old.open = true;
            old.paused_by_market = true;
            old.manual_refreshes = 3;
            old.marked[0] = Some(old.offers[0].item);
        }
        app.world_mut()
            .resource_mut::<MarketEffects>()
            .owned_equipment = u32::MAX;
        app.world_mut().resource_mut::<GameSession>().finished = true;
        super::super::run_reset::reset_run(app.world_mut(), 0);
        assert_eq!(
            app.world().resource::<super::super::CampaignRun>().run_id,
            2
        );
        let seed = app.world().resource::<super::super::RunSeed>().0;
        assert_eq!(seed, 80);
        let mut expected = MarketState::default();
        let mut rng = RunRng::from_seed(seed);
        reroll_all(&mut expected, &MarketEffects::default(), &mut rng, 1);
        let stock = app.world().resource::<MarketState>();
        assert_eq!(stock.offers, expected.offers);
        assert!(!stock.open && !stock.paused_by_market);
        assert_eq!(stock.manual_refreshes, 0);
        assert!(stock.marked.iter().all(Option::is_none));
        assert_eq!(app.world().resource::<MarketEffects>().owned_equipment, 0);
        assert!(!app.world().resource::<GameSession>().finished);
        app.world_mut().resource_mut::<GameSession>().elapsed = MARKET_UNLOCK_AT;
        app.update();
        assert_eq!(
            app.world().resource::<MarketState>().offers,
            expected.offers
        );
    }

    #[test]
    fn first_market_stock_is_deterministic_for_the_fresh_seed_not_previous_rng() {
        for seed in [1, 77, 0xA11CE, 0xBEEF] {
            let mut first = expedition_market_app(seed);
            let mut second = expedition_market_app(seed);
            first.world_mut().insert_resource(RunRng::from_seed(111));
            second.world_mut().insert_resource(RunRng::from_seed(999));
            super::super::run_reset::reset_run(first.world_mut(), 0);
            super::super::run_reset::reset_run(second.world_mut(), 0);
            assert_eq!(
                first.world().resource::<MarketState>().offers,
                second.world().resource::<MarketState>().offers
            );
            assert_eq!(
                first.world().resource::<RunRng>().state(),
                second.world().resource::<RunRng>().state()
            );
            assert_ne!(
                first.world().resource::<MarketState>().offers,
                [MarketOffer::PLACEHOLDER; OFFER_COUNT]
            );
        }
    }

    #[test]
    fn stock_is_deterministic_and_refresh_cost_caps() {
        let effects = MarketEffects::default();
        let mut first_state = MarketState::default();
        let mut second_state = MarketState::default();
        let mut first_rng = RunRng::default();
        let mut second_rng = RunRng::default();
        assert_eq!(first_state.refresh_price(&effects), 60);
        reroll_all(&mut first_state, &effects, &mut first_rng, 5);
        reroll_all(&mut second_state, &effects, &mut second_rng, 5);
        assert_eq!(first_state.offers, second_state.offers);
        assert!(!first_state.offers[0].item.is_consumable());
        assert!(!first_state.offers[1].item.is_consumable());
        assert!(first_state.offers[2].item.is_consumable());
        for left in 0..OFFER_COUNT {
            for right in left + 1..OFFER_COUNT {
                assert_ne!(first_state.offers[left], first_state.offers[right]);
            }
        }

        first_state.marked[0] = Some(first_state.offers[0].item);
        reroll_all(&mut first_state, &effects, &mut first_rng, 5);
        assert!(first_state.marked.iter().all(Option::is_none));
        first_state.manual_refreshes = 99;
        assert_eq!(first_state.refresh_price(&effects), 120);
    }

    #[test]
    fn all_five_market_levels_match_public_rarity_probabilities() {
        for (index, expected) in RARITY_WEIGHTS.into_iter().enumerate() {
            let level = index as u8 + 1;
            let mut actual = [0_u8; 5];
            for roll in 0..100 {
                let rarity = market_quality_for_roll(level, roll);
                actual[rarity.index()] += 1;
            }
            assert_eq!(actual, expected, "market level {level}");
        }
    }

    #[test]
    fn market_level_tracks_checkpoint_bosses_and_caps_at_five() {
        assert_eq!(market_level(0), 1);
        assert_eq!(market_level(1), 2);
        assert_eq!(market_level(2), 3);
        assert_eq!(market_level(3), 4);
        assert_eq!(market_level(4), 5);
        assert_eq!(market_level(u8::MAX), 5);
    }

    #[test]
    fn automatic_restock_uses_exact_180_second_boundaries() {
        let mut app = test_app(MARKET_UNLOCK_AT);
        assert_eq!(app.world().resource::<MarketState>().stock_generation, 0);
        assert_eq!(
            app.world().resource::<MarketState>().next_stock_at,
            MARKET_UNLOCK_AT + STOCK_INTERVAL
        );

        let first_item = app.world().resource::<MarketState>().offers[0].item;
        app.world_mut().resource_mut::<MarketState>().marked[0] = Some(first_item);
        app.world_mut().resource_mut::<GameSession>().elapsed =
            MARKET_UNLOCK_AT + STOCK_INTERVAL - 0.01;
        app.update();
        assert_eq!(app.world().resource::<MarketState>().stock_generation, 0);
        assert!(app.world().resource::<MarketState>().marked[0].is_some());

        app.world_mut().resource_mut::<GameSession>().elapsed = MARKET_UNLOCK_AT + STOCK_INTERVAL;
        app.update();
        assert_eq!(app.world().resource::<MarketState>().stock_generation, 1);
        assert_eq!(
            app.world().resource::<MarketState>().next_stock_at,
            MARKET_UNLOCK_AT + STOCK_INTERVAL * 2.0
        );
        assert!(
            app.world()
                .resource::<MarketState>()
                .marked
                .iter()
                .all(Option::is_none)
        );

        app.world_mut().resource_mut::<GameSession>().elapsed =
            MARKET_UNLOCK_AT + STOCK_INTERVAL * 4.0;
        app.update();
        assert_eq!(app.world().resource::<MarketState>().stock_generation, 4);
        assert_eq!(
            app.world().resource::<MarketState>().next_stock_at,
            MARKET_UNLOCK_AT + STOCK_INTERVAL * 5.0
        );
    }

    #[test]
    fn marked_offer_auto_buys_only_after_balance_is_sufficient() {
        let mut app = test_app(MARKET_UNLOCK_AT);
        {
            let mut session = app.world_mut().resource_mut::<GameSession>();
            session.kills = MarketItem::CorePatch.price() - 1;
            session.core_hp = 100.0;
        }
        {
            let mut state = app.world_mut().resource_mut::<MarketState>();
            state.offers[0] = MarketOffer {
                item: MarketItem::CorePatch,
            };
            state.marked[0] = Some(MarketItem::CorePatch);
        }

        app.update();
        assert_eq!(app.world().resource::<GameSession>().core_hp, 100.0);
        assert_eq!(
            app.world().resource::<MarketState>().marked[0],
            Some(MarketItem::CorePatch)
        );

        app.world_mut().resource_mut::<GameSession>().kills += 1;
        app.update();
        assert_eq!(app.world().resource::<GameSession>().kills, 0);
        assert_eq!(app.world().resource::<GameSession>().core_hp, 300.0);
        assert_eq!(app.world().resource::<MarketState>().marked[0], None);
        assert_ne!(
            app.world().resource::<MarketState>().offers[0].item,
            MarketItem::CorePatch
        );
    }

    fn stock_up(app: &mut App, kills: u32) {
        {
            let mut session = app.world_mut().resource_mut::<GameSession>();
            session.kills = kills;
            session.core_hp = session.core_max_hp;
        }
        app.world_mut().resource_mut::<MarketState>().offers = [
            MarketOffer {
                item: MarketItem::CorePatch,
            },
            MarketOffer {
                item: MarketItem::GuardianSeed,
            },
            MarketOffer {
                item: MarketItem::SerratedDisc,
            },
            MarketOffer {
                item: MarketItem::ArcLens,
            },
            MarketOffer {
                item: MarketItem::WorldAnchor,
            },
        ];
    }

    #[test]
    fn the_market_buys_nothing_that_was_not_asked_for() {
        let mut app = test_app(MARKET_UNLOCK_AT);
        stock_up(&mut app, 900);
        let rng_before = app.world().resource::<RunRng>().state();

        app.update();

        assert_eq!(app.world().resource::<GameSession>().kills, 900);
        assert_eq!(app.world().resource::<MarketEffects>().owned_equipment, 0);
        assert_eq!(app.world().resource::<RunRng>().state(), rng_before);
    }

    #[test]
    fn owned_equipment_is_replaced_without_being_bought_again() {
        let mut app = test_app(MARKET_UNLOCK_AT);
        let item = MarketItem::SerratedDisc;
        let equipment_bit = 1 << item.equipment_index().expect("equipment index");
        app.world_mut()
            .resource_mut::<MarketEffects>()
            .owned_equipment |= equipment_bit;
        {
            let mut state = app.world_mut().resource_mut::<MarketState>();
            state.offers[0] = MarketOffer { item };
            state.marked[0] = Some(item);
        }
        app.world_mut().resource_mut::<GameSession>().kills = 1_000;

        app.update();
        assert_eq!(app.world().resource::<GameSession>().kills, 1_000);
        assert_eq!(app.world().resource::<MarketState>().marked[0], None);
        assert_ne!(app.world().resource::<MarketState>().offers[0].item, item);
    }

    #[test]
    fn what_cannot_be_paid_yet_is_set_aside_and_comes_with_the_skulls_for_it() {
        let mut app = test_app(MARKET_UNLOCK_AT);
        let item = MarketItem::CorePatch;
        app.world_mut().resource_mut::<GameSession>().kills = 0;
        app.world_mut().resource_mut::<MarketState>().offers[0] = MarketOffer { item };
        tap_b(&mut app);

        deal(&mut app, Deal::Take(0));
        assert_eq!(app.world().resource::<MarketState>().marked[0], Some(item));
        deal(&mut app, Deal::Take(0));
        assert_eq!(app.world().resource::<MarketState>().marked[0], None);

        deal(&mut app, Deal::Take(0));
        tap_b(&mut app);
        app.world_mut().resource_mut::<GameSession>().kills = item.price() + 5;
        app.update();
        assert_eq!(app.world().resource::<GameSession>().kills, 5);
        assert_eq!(app.world().resource::<MarketState>().marked[0], None);
    }

    #[test]
    fn runtime_purchase_only_spends_kills() {
        let mut app = test_app(MARKET_UNLOCK_AT);
        {
            let mut session = app.world_mut().resource_mut::<GameSession>();
            session.kills = 1_000;
            session.core_hp = 100.0;
        }
        app.world_mut().resource_mut::<MarketState>().offers[0] = MarketOffer {
            item: MarketItem::CorePatch,
        };
        let gold = app.world().resource::<GameSession>().gold;
        let wood = app.world().resource::<GameSession>().wood;

        tap_b(&mut app);
        deal(&mut app, Deal::Take(0));

        let session = app.world().resource::<GameSession>();
        assert_eq!(session.kills, 1_000 - MarketItem::CorePatch.price());
        assert_eq!(session.gold, gold);
        assert_eq!(session.wood, wood);
        assert_eq!(session.core_hp, 300.0);
    }

    #[test]
    fn gate_items_call_the_gate_a_gate_in_both_languages() {
        for item in [MarketItem::CorePatch, MarketItem::GuardianSeed] {
            let english = item.effect_text(GameLanguage::English);
            assert!(english.contains("gate") && !english.contains("core"));
            let chinese = item.effect_text(GameLanguage::SimplifiedChinese);
            assert!(chinese.contains("城门") && !chinese.contains("核心"));
        }
        assert_eq!(
            MarketItem::CorePatch.name(GameLanguage::English),
            "Gate Patch"
        );
        assert_eq!(
            MarketItem::CorePatch.name(GameLanguage::SimplifiedChinese),
            "城门修补包"
        );
    }

    #[test]
    fn hardened_plate_buffs_hero_without_changing_core_or_drifting() {
        let item = MarketItem::HardenedPlate;
        let mut state = MarketState::default();
        state.offers[0] = MarketOffer { item };
        let mut effects = MarketEffects::default();
        let mut session = GameSession {
            kills: 1_000,
            ..default()
        };
        let original_core = (session.core_hp, session.core_max_hp);
        let mut build = PlayerBuild::default();
        let mut vitals = HeroVitals::default();
        let original_max = vitals.max_health;
        vitals.health = original_max * 0.40;
        let mut rng = RunRng::default();

        assert_eq!(
            purchase_offer(
                0,
                &mut state,
                &mut effects,
                &mut session,
                &mut build,
                &mut vitals,
                &mut rng,
            ),
            PurchaseOutcome::Bought(item)
        );
        assert_eq!((session.core_hp, session.core_max_hp), original_core);
        assert!((vitals.max_health - original_max * 1.20).abs() < 0.001);
        assert!((vitals.health / vitals.max_health - 0.40).abs() < 0.001);
        assert!((vitals.command_health_multiplier - 1.20).abs() < 0.001);
        assert!((vitals.armor - 6.0).abs() < 0.001);

        let hero_snapshot = (vitals.health, vitals.max_health, vitals.armor);
        state.offers[0] = MarketOffer { item };
        assert_eq!(
            purchase_offer(
                0,
                &mut state,
                &mut effects,
                &mut session,
                &mut build,
                &mut vitals,
                &mut rng,
            ),
            PurchaseOutcome::Owned
        );
        assert_eq!(
            hero_snapshot,
            (vitals.health, vitals.max_health, vitals.armor)
        );
    }

    #[test]
    fn speed_effects_are_read_only_and_expire_without_drift() {
        let mut effects = MarketEffects::default();
        let mut session = GameSession::default();
        let mut build = PlayerBuild::default();
        let mut vitals = HeroVitals::default();
        MarketItem::SlowHourglass.apply(&mut session, &mut build, &mut vitals, &mut effects);
        MarketItem::WorldAnchor.apply(&mut session, &mut build, &mut vitals, &mut effects);

        let base_speed = 3.0;
        for _ in 0..10 {
            assert!((base_speed * effects.enemy_movement_multiplier(false) - 1.5).abs() < 0.001);
            assert!((base_speed * effects.enemy_movement_multiplier(true) - 1.275).abs() < 0.001);
        }
        assert_eq!(base_speed, 3.0);

        effects.advance(15.0);
        assert_eq!(effects.enemy_movement_multiplier(false), 1.0);
        assert_eq!(effects.enemy_movement_multiplier(true), 0.85);
    }

    #[test]
    fn serrated_disc_sets_thirty_percent_attack_splash() {
        let (_, build, _, effects) = apply_item_for_test(MarketItem::SerratedDisc);
        assert!((build.attack_damage - PlayerBuild::default().attack_damage * 1.22).abs() < 0.001);
        assert!((effects.splash_ratio() - 0.30).abs() < f32::EPSILON);
    }

    #[test]
    fn arc_lens_scales_spell_power_and_spell_area_independently() {
        let (_, _, _, effects) = apply_item_for_test(MarketItem::ArcLens);
        assert!((effects.effective_spell_power(100.0) - 110.0).abs() < 0.001);
        assert!((effects.spell_area_multiplier() - 1.18).abs() < 0.001);
    }

    #[test]
    fn spirit_drum_advances_summon_attack_timers_twenty_five_percent_faster() {
        let (_, _, _, effects) = apply_item_for_test(MarketItem::SpiritDrum);
        assert!((effects.summon_attack_speed_multiplier() - 1.25).abs() < 0.001);
    }

    #[test]
    fn echo_core_stores_twenty_percent_chance_for_forty_five_percent_replays() {
        let (_, _, _, effects) = apply_item_for_test(MarketItem::EchoCore);
        assert!((effects.spell_echo_chance() - 0.20).abs() < f32::EPSILON);
    }

    #[test]
    fn ember_heart_enables_burn_critical_strikes() {
        let (_, _, _, effects) = apply_item_for_test(MarketItem::EmberHeart);
        assert!(effects.burns_can_crit());
    }

    #[test]
    fn storm_coil_triggers_exactly_every_fifth_basic_attack() {
        let (_, _, _, mut effects) = apply_item_for_test(MarketItem::StormCoil);
        for _ in 0..4 {
            assert!(!effects.record_basic_attack());
        }
        assert!(effects.record_basic_attack());
        for _ in 0..4 {
            assert!(!effects.record_basic_attack());
        }
        assert!(effects.record_basic_attack());
    }

    #[test]
    fn frost_mirror_arms_only_the_frozen_death_burst() {
        let (_, _, _, effects) = apply_item_for_test(MarketItem::FrostMirror);
        assert!(effects.frost_mirror_enabled());
        assert!(!MarketEffects::default().frost_mirror_enabled());
    }

    #[test]
    fn threefold_relic_sets_one_twelve_for_attack_spell_and_summon_paths() {
        let (_, _, _, effects) = apply_item_for_test(MarketItem::ThreefoldRelic);
        assert!((effects.threefold_multiplier() - 1.12).abs() < 0.001);
    }

    #[test]
    fn hero_sheet_tracks_equipment_leech_low_health_damage_and_chaos_range() {
        use crate::game::{
            bonds::BondRuntime, hero_abilities::HeroAttackSpeedModifier,
            hero_stats::HeroStatsSnapshot,
        };
        let (_, build, mut vitals, mut effects) = apply_item_for_test(MarketItem::BloodContract);
        let bonds = BondRuntime::default();
        let speed = HeroAttackSpeedModifier::default();
        let full = HeroStatsSnapshot::capture(&vitals, &build, &bonds, &effects, &speed);
        assert_eq!(full.life_leech, 0.05);
        assert_eq!(full.basic_hit_damage, build.attack_damage);
        vitals.health = vitals.max_health * 0.5;
        let low = HeroStatsSnapshot::capture(&vitals, &build, &bonds, &effects, &speed);
        assert!((low.basic_hit_damage - full.basic_hit_damage * 1.4).abs() < 0.001);
        assert_eq!(low.life_leech, full.life_leech);
        effects.chaos_die = true;
        let chaos = HeroStatsSnapshot::capture(&vitals, &build, &bonds, &effects, &speed);
        assert!((chaos.basic_hit_min - low.basic_hit_damage * 0.7).abs() < 0.001);
        assert!((chaos.basic_hit_max - low.basic_hit_damage * 1.8).abs() < 0.001);
        // The sheet reports the owned rate, while the actual heal path still
        // rejects a dead hero and never heals from armor-absorbed damage.
        vitals.alive = false;
        vitals.health = 0.0;
        assert_eq!(vitals.heal(100.0 * chaos.life_leech), 0.0);
    }

    #[test]
    fn blood_contract_uses_half_health_boundary_and_five_percent_leech() {
        let (_, _, mut vitals, effects) = apply_item_for_test(MarketItem::BloodContract);
        vitals.health = vitals.max_health * 0.50;
        assert!((effects.low_health_damage_multiplier(&vitals) - 1.40).abs() < 0.001);
        vitals.health = vitals.max_health * 0.501;
        assert_eq!(effects.low_health_damage_multiplier(&vitals), 1.0);
        assert!((effects.life_leech() - 0.05).abs() < f32::EPSILON);
    }

    #[test]
    fn ascendant_crown_uses_stable_highest_skill_and_thirty_percent_power() {
        let mut session = GameSession::default();
        let mut build = PlayerBuild::default();
        build.skills[2] = 5;
        build.skills[3] = 5;
        let mut vitals = HeroVitals::default();
        let mut effects = MarketEffects::default();
        MarketItem::AscendantCrown.apply(&mut session, &mut build, &mut vitals, &mut effects);
        assert_eq!((build.skills[2], build.skills[3]), (6, 5));
        assert!((effects.top_skill_multiplier(Some(2), &build) - 1.30).abs() < 0.001);
        assert_eq!(effects.top_skill_multiplier(Some(3), &build), 1.0);
        assert_eq!(
            effects.top_skill_multiplier(None, &PlayerBuild::default()),
            1.0
        );
    }

    #[test]
    fn chaos_die_has_three_equal_outcomes_and_consumes_one_roll() {
        assert_eq!(chaos_multiplier_for_roll(0), 0.7);
        assert_eq!(chaos_multiplier_for_roll(1), 1.0);
        assert_eq!(chaos_multiplier_for_roll(2), 1.8);
        assert_eq!(chaos_multiplier_for_roll(3), 0.7);

        let (_, _, _, effects) = apply_item_for_test(MarketItem::ChaosDie);
        let mut expected_rng = RunRng::from_seed(0xCA05);
        let first = roll_chaos_multiplier(&mut expected_rng);
        let expected_state = expected_rng.state();
        let mut actual_rng = RunRng::from_seed(0xCA05);
        assert_eq!(effects.chaos_damage_multiplier(&mut actual_rng), first);
        assert_eq!(actual_rng.state(), expected_state);
    }

    #[test]
    fn world_anchor_slows_only_bosses_and_guards_control_for_one_second() {
        let (_, _, mut vitals, mut effects) = apply_item_for_test(MarketItem::WorldAnchor);
        assert_eq!(effects.enemy_movement_multiplier(false), 1.0);
        assert_eq!(effects.enemy_movement_multiplier(true), 0.85);
        effects.begin_dodge_control_guard();
        assert!(!effects.try_apply_hero_stun(&mut vitals, 1.0));
        effects.advance(0.999);
        assert!(!effects.try_apply_hero_stun(&mut vitals, 1.0));
        effects.advance(0.001);
        assert!(effects.try_apply_hero_stun(&mut vitals, 1.0));
        assert_eq!(vitals.stunned_remaining, 1.0);
    }

    #[test]
    fn legion_standard_adds_one_slot_and_thirty_percent_summon_inheritance() {
        let (_, _, _, effects) = apply_item_for_test(MarketItem::LegionStandard);
        assert_eq!(effects.summon_cap_bonus(), 1);
        assert!((effects.effective_summon_power(100.0) - 130.0).abs() < 0.001);
    }

    #[test]
    fn prismatic_engine_sets_one_eight_damage_and_one_four_area() {
        let (_, _, _, effects) = apply_item_for_test(MarketItem::PrismaticEngine);
        assert!((effects.element_reaction_multiplier() - 1.80).abs() < 0.001);
        assert!((effects.element_reaction_area_multiplier() - 1.40).abs() < 0.001);
    }

    #[test]
    fn guardian_seed_intercepts_once_per_thirty_seconds() {
        let mut effects = MarketEffects::default();
        effects.activate_guardian_seed();

        effects.advance(GUARDIAN_INTERCEPT_COOLDOWN_SECONDS - 0.01);
        assert!(!effects.try_intercept_ordinary_breach());
        effects.advance(0.01);
        assert!(effects.try_intercept_ordinary_breach());
        assert!(!effects.try_intercept_ordinary_breach());
        effects.advance(GUARDIAN_INTERCEPT_COOLDOWN_SECONDS);
        assert!(effects.try_intercept_ordinary_breach());
    }

    #[test]
    fn bond_compass_is_consumed_exactly_once() {
        let mut effects = MarketEffects::default();
        let mut session = GameSession::default();
        let mut build = PlayerBuild::default();
        let mut vitals = HeroVitals::default();
        MarketItem::BondCompass.apply(&mut session, &mut build, &mut vitals, &mut effects);

        assert!(effects.bond_compass_available());
        assert!(effects.consume_bond_compass());
        assert!(!effects.bond_compass_available());
        assert!(!effects.consume_bond_compass());
    }

    #[test]
    fn last_oath_restores_hero_and_stores_eight_second_empowerment() {
        let mut effects = MarketEffects::default();
        let mut session = GameSession::default();
        let mut build = PlayerBuild::default();
        let mut vitals = HeroVitals::default();
        MarketItem::LastOath.apply(&mut session, &mut build, &mut vitals, &mut effects);
        vitals.health = 0.0;

        assert!(effects.intercept_hero_fatal(&mut vitals));
        assert!((vitals.health / vitals.max_health - FATAL_RECOVERY_RATIO).abs() < 0.001);
        assert!(vitals.invulnerable_remaining >= FATAL_INVULNERABILITY_SECONDS);
        assert_eq!(
            effects.last_oath_empowerment_remaining(),
            LAST_OATH_EMPOWERMENT_SECONDS
        );
        assert_eq!(effects.last_oath_damage_multiplier(), 1.50);
        effects.advance(LAST_OATH_EMPOWERMENT_SECONDS - 0.001);
        assert_eq!(effects.last_oath_damage_multiplier(), 1.50);
        effects.advance(0.001);
        assert_eq!(effects.last_oath_damage_multiplier(), 1.0);
        assert!(!effects.intercept_hero_fatal(&mut vitals));
    }
}
