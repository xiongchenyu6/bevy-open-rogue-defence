#![allow(clippy::too_many_arguments, clippy::type_complexity)]
mod controller_input;
pub use controller_input::{
    ControllerDisabled, ControllerFocus, ControllerInput, ControllerInputSet, ControllerScope,
};

use bevy::prelude::*;

mod onboarding;
pub use onboarding::{OnboardingInputSet, OnboardingPlugin, OnboardingState};
mod asset_readiness;
pub(crate) mod demand_assets;
pub use asset_readiness::{AssetReadiness, AssetReadinessInputSet, AssetReadinessPlugin, Needed};
pub mod air;
mod archive;
mod arena;
mod attributes;
mod audio;
mod basic_attack_details;
mod basic_attacks;
mod basic_relics;
mod encounter_bosses;
pub use basic_attacks::{ClassBasicStats, Ricochet, class_basic_stats};
pub use basic_relics::BasicRelics;
pub use encounter_bosses::{
    ADVENTURE_BATTLE_SECONDS, ADVENTURE_BOSSES, ADVENTURE_LANDING_SITES, ADVENTURE_OFFER_TIMES,
    ADVENTURE_SITES, AdventureAbility, AdventureBossChoice, AdventureBossDef, AdventureBossState,
    AdventureCampRequest, AdventureDanger, AdventureDangerShape, AdventureImpactCue,
    AdventurePhaseCue, AdventureSkillClock, CampArrival, EncounterBoss, EncounterGuard,
};
mod bond_catalog;
mod bonds;
mod bosses;
mod campaign;
mod campaign_progress;
pub(crate) mod campaign_ui;
mod camps;
mod cast_lock;
mod combat;
mod commander;
mod components;
pub mod content;
mod control_scheme;
mod crafting;
mod cultivation;
#[cfg(any(debug_assertions, feature = "dev-tools"))]
mod debug_menu;
mod deeds;
mod drama;
mod encounters;
pub mod figures;
mod finale;
pub mod fx;
mod gate_feedback;
mod hero;
mod hero_abilities;
mod hero_fusion;
pub mod hero_stats;
mod hit_feedback;
mod hud;
mod kit;
mod localization;
mod market;
mod mips;
mod missiles;
mod mobile_input;
mod moods;
mod omens;
pub mod pilot;
mod progression;
mod resources;
mod road_collision;
mod roster;
mod run_record;
mod run_reset;
mod settings;
mod sheet;
mod skill_details;
pub mod skill_evolution;
mod skills;
pub mod stage;
mod storage;
pub(crate) mod summon_movement;
mod trial;
pub mod ur_evolution;
mod waves;

#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

pub use archive::{ArchiveOutcome, ArchiveState};
pub use arena::{BattleCamera, battle_view};
pub use audio::{AudioPreferences, AudioRecorder, AudioSaveStatus};
pub use bonds::DamageElement;
pub use bosses::{BossAction, BossActionStage, BossDangerShape, BossPhaseCue, BossTelegraph};
pub use campaign::{CHAPTER_COUNT, CampaignRun, ChapterCatalog, RunRequest};
pub use campaign_progress::{
    CampaignProgress, CampaignReward, MAX_UPGRADE_LEVEL, RunReward, UPGRADE_PER_LEVEL,
};
pub use campaign_ui::CampaignMenu;
pub use combat::{
    EliteAffix, EliteAffixKind, ElitePressure, EnemyPressure, EnemyPressureSettings, RaidWarning,
    YELLOW_SIGN_RADIUS,
};
pub use components::*;
pub use control_scheme::ControlScheme;
pub use crafting::{CraftingState, RecipeId};
pub use encounters::{EncounterId, EncounterState};
pub use hero::lead_with;
pub use hero_abilities::BasicAttackCounter;
pub use hero_fusion::HeroFusion;
pub use hero_stats::HeroStatsSnapshot;
pub use localization::{GameLanguage, LocalizationPlugin};
pub use market::equipment;
pub use moods::Plight;
pub use progression::{
    SkillEconomy, available_bond_cards, available_bond_cards_at, bond_cost, skill_cost,
};
pub use resources::*;
pub use roster::Roster;
pub use settings::SettingsInputSet;
pub use skills::SkillCastTelemetry;
pub use skills::tidal_wave::TidalWave;

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        hero_stats::install(app);
        app.insert_resource(ClearColor(Color::srgb(0.015, 0.025, 0.045)))
            .init_resource::<CraftingState>()
            .init_resource::<GameSession>()
            .init_resource::<PlayerBuild>()
            .init_resource::<SpawnDirector>()
            .init_resource::<AttackClock>()
            .init_resource::<MoveIntent>()
            .init_resource::<ActiveSkill>()
            .init_resource::<SelectedHero>()
            .init_resource::<HeroVitals>()
            .init_resource::<DodgeState>()
            .init_resource::<TrialState>()
            .init_resource::<GoldChallengeState>()
            .init_resource::<DraftState>()
            .init_resource::<RunSeed>()
            .init_resource::<RunRng>()
            .add_plugins(campaign::CampaignPlugin)
            .add_plugins(campaign_progress::CampaignProgressPlugin)
            .add_plugins((campaign_ui::plugin, run_record::plugin))
            .add_plugins(localization::LocalizationPlugin)
            .add_plugins(settings::plugin)
            .add_plugins(controller_input::ControllerInputPlugin)
            .add_plugins((figures::plugin, stage::plugin, fx::plugin, air::plugin))
            .add_plugins((
                roster::plugin,
                deeds::plugin,
                cast_lock::plugin,
                drama::plugin,
                missiles::plugin,
                moods::plugin,
                omens::plugin,
            ))
            .add_plugins(basic_relics::BasicRelicsPlugin)
            .add_plugins(encounter_bosses::EncounterBossesPlugin)
            .add_plugins((camps::plugin, finale::plugin))
            .add_plugins(cultivation::CultivationPlugin)
            .add_plugins(hero_fusion::HeroFusionPlugin)
            .add_plugins(hit_feedback::HitFeedbackPlugin)
            .add_plugins(gate_feedback::GateFeedbackPlugin)
            .add_plugins((
                arena::ArenaPlugin,
                hero::HeroPlugin,
                hero_abilities::HeroAbilitiesPlugin,
                mobile_input::MobileInputPlugin,
                audio::GameAudioPlugin,
                combat::CombatPlugin,
                encounters::EncountersPlugin,
                bonds::BondsPlugin,
                bosses::BossesPlugin,
                archive::ArchivePlugin,
                skills::SkillsPlugin,
                progression::ProgressionPlugin,
                trial::TrialPlugin,
                market::MarketPlugin,
            ))
            .add_plugins((kit::plugin, hud::plugin, commander::plugin));
        #[cfg(any(debug_assertions, feature = "dev-tools"))]
        app.add_plugins(debug_menu::DebugMenuPlugin);
    }
}

pub use skill_evolution::UrEvolutionPath;
