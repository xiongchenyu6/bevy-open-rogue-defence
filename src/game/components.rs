use bevy::prelude::*;

#[derive(Component)]
pub struct Hero;

/// Marks everybody who fights for the player, whoever called them.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerSummon;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum HeroKind {
    StormSavant,
    EmberRanger,
    StoneWarden,
    SpiritKeeper,
    TideWalker,
    StarWagerer,
    FrostOracle,
    IronBerserker,
    RiftDancer,
    GroveArtificer,
    SolarVanguard,
    VoidReaper,
}

impl HeroKind {
    pub const COUNT: usize = 12;
    pub const ALL: [Self; Self::COUNT] = [
        Self::StormSavant,
        Self::EmberRanger,
        Self::StoneWarden,
        Self::SpiritKeeper,
        Self::TideWalker,
        Self::StarWagerer,
        Self::FrostOracle,
        Self::IronBerserker,
        Self::RiftDancer,
        Self::GroveArtificer,
        Self::SolarVanguard,
        Self::VoidReaper,
    ];

    pub const fn from_index(index: usize) -> Self {
        let clamped = if index < Self::ALL.len() {
            index
        } else {
            Self::ALL.len() - 1
        };
        Self::ALL[clamped]
    }

    pub const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeroIdentity(pub HeroKind);

#[derive(Component)]
pub struct Core;

#[derive(Component)]
pub struct ArenaEntity;

#[derive(Component)]
#[require(super::combat::Assault)]
pub struct Enemy {
    pub hp: f32,
    pub max_hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub xp: u32,
    pub wood: u32,
    pub gold: u32,
    pub kill_credit: u32,
    pub elite: bool,
}

#[derive(Component)]
pub struct EnemyArchetype(pub u8);

/// It comes up the road under the ground. A blow that finds it there drives it out.
#[derive(Component, Debug, Clone, Copy)]
pub struct Burrowed {
    /// What it had when it dug itself in.
    pub hp: f32,
}

#[derive(Component)]
pub struct BossEnemy {
    pub index: u8,
}

#[derive(Component)]
pub struct TrialEnemy {
    pub level: u8,
    pub reward: u32,
    pub kind: ChallengeKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChallengeKind {
    Tower,
    Gold,
}

#[derive(Component)]
pub struct Projectile {
    pub velocity: Vec3,
    pub damage: f32,
    pub radius: f32,
    pub remaining_hits: u8,
    pub lifetime: f32,
}

#[derive(Component)]
pub struct TimerText;

#[derive(Component)]
pub struct LevelText;

#[derive(Component)]
pub struct CoreBar;

#[derive(Component)]
pub struct XpBar;

#[derive(Component)]
pub struct DodgeButton;

#[derive(Component)]
pub struct DodgeButtonLabel;

#[derive(Component)]
pub struct BondDrawButton;

#[derive(Component)]
pub struct BondButtonLabel;

#[derive(Component)]
pub struct SkillDrawButton;

#[derive(Component)]
pub struct SkillDrawLabel;

#[derive(Component)]
pub struct EncounterButton;

#[derive(Component)]
pub struct EncounterButtonLabel;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrialAction {
    StartTower,
    StartGold,
    ToggleTowerAuto,
    ToggleGoldAuto,
    CancelAll,
}

#[derive(Component)]
pub struct TrialButton(pub TrialAction);

#[derive(Component)]
pub struct TrialStatusText;

#[derive(Component)]
pub struct GoldChallengeStatusText;

#[derive(Component)]
pub struct DraftRoot;

#[derive(Component)]
pub struct DraftButton(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftAction {
    Refresh,
    Abandon,
    Later,
}

#[derive(Component)]
pub struct DraftActionButton(pub DraftAction);

/// An enemy begins a blow. The rules decide what comes of it when it lands; whoever shows it lets
/// the arm come down at that moment.
#[derive(Message, Clone, Copy, Debug)]
pub struct EnemyAttackCue {
    pub source: Entity,
    pub origin: Vec3,
    pub target: Vec3,
    pub kind: EnemyAttackKind,
    /// Seconds until it lands.
    pub contact: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyAttackKind {
    Shot,
    Slash,
    Slam,
    Beam,
    Burst,
    Heal,
}
