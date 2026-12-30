//! The battle that waits. At the start of every wave everything that belongs to the expedition is written down, so a
//! page that was closed, a phone that wanted its memory back or a game that was quit costs at most a minute of it.
//! The wave then begins again: who stood on the road at that moment is not part of the record.
use super::{
    BasicAttackCounter, BasicRelics, CampaignProgress, CraftingState, DamageLedger, DraftState,
    EncounterState, GameLanguage, GameSession, GoldChallengeState, HeroFusion, HeroKind,
    HeroVitals, PlayerBuild, RecruitmentProgress, RunRng, RunSeed, SelectedHero, SkillEconomy,
    SpawnDirector, TrialState,
    bonds::BondRuntime,
    campaign::CampaignRun,
    campaign_progress::AppliedPermanentBonus,
    campaign_ui::CampaignMenu,
    encounter_bosses::AdventureBossState,
    hero::HeroState,
    hero_abilities::{HeroAbilityRuntime, HeroAttackSpeedModifier},
    localization::{chapter_name, hero_name},
    market::{MarketEffects, MarketState},
    progression::{BondEconomy, DraftAntiDrought, DraftContinuation},
    resources::ActiveSkill,
    skill_evolution::SkillEvolution,
    skills::{EvolutionClock, SkillRuntime, ur_evolutions::BranchClock},
    storage::{Storage, checksum},
};
use bevy::prelude::*;
use serde::{Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;

/// How a record begins, before the sum of the rest. What can no longer be read gets another number.
const MARK: &str = "ROGUE-RUN-1";

/// What the road and the start page tell of the battle.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Head {
    pub(crate) stage: usize,
    pub(crate) wave: u32,
    pub(crate) hero: HeroKind,
    pub(crate) level: u32,
    /// Gate, wave and commander in the words of each language: the start page knows no names.
    told: BTreeMap<String, String>,
}

impl Head {
    fn of(world: &World) -> Self {
        let session = world.resource::<GameSession>();
        let stage = world.resource::<CampaignRun>().stage;
        let hero = world.resource::<SelectedHero>().kind;
        let told = GameLanguage::ALL.map(|language| {
            let (gate, wave) = (chapter_name(language, stage), session.wave);
            let who = hero_name(language, hero);
            let text = if language.is_chinese() {
                format!("{gate} · 第 {wave} 波 · {who}")
            } else {
                format!("{gate} · wave {wave} · {who}")
            };
            (language.query_code().to_owned(), text)
        });
        Self {
            stage,
            wave: session.wave,
            hero,
            level: session.level,
            told: told.into(),
        }
    }
}

/// A battle that was read and can go on.
pub(crate) struct Waiting {
    pub(crate) head: Head,
    parts: Vec<Part>,
}

/// A value that was read, on its way into the world.
type Part = Box<dyn FnOnce(&mut World) + Send + Sync>;

#[derive(Resource, Default)]
pub(crate) struct RunRecord {
    storage: Storage,
    /// the battle of an earlier evening
    waiting: Option<Waiting>,
    /// the player goes on with it, as soon as its gate is there
    pub(crate) resume: bool,
    /// he has said so before the game began
    pub(crate) at_once: bool,
    /// there was one, and it could not be read
    pub(crate) lost: bool,
    /// the expedition and its wave that were written down last
    written: Option<(u64, u32)>,
}

impl RunRecord {
    pub(crate) fn head(&self) -> Option<&Head> {
        self.waiting.as_ref().map(|battle| &battle.head)
    }

    /// At the start of which wave the battle would go on that is fought now.
    pub(crate) fn wave(&self) -> Option<u32> {
        self.written.map(|(_, wave)| wave)
    }

    /// Whether a battle waits. One that cannot go on is dropped, and the road says so.
    fn look(&mut self, progress: &CampaignProgress) {
        let found = match self.storage.read() {
            Ok(None) => return,
            Ok(Some(text)) => read(&text),
            Err(error) => Err(error),
        };
        match found {
            Ok(battle) if progress.can_play(battle.head.stage) => self.waiting = Some(battle),
            found => {
                let error = found.err().unwrap_or_else(|| "Its gate is closed".into());
                warn!("The battle that waited cannot go on: {error}");
                self.lost = true;
                if let Err(error) = self.storage.remove() {
                    warn!("{error}");
                }
            }
        }
    }
}

#[cfg(test)]
impl RunRecord {
    /// A battle was broken off at this gate.
    pub(crate) fn at(stage: usize, wave: u32) -> Self {
        let head = Head {
            stage,
            wave,
            hero: HeroKind::StoneWarden,
            level: 12,
            told: BTreeMap::new(),
        };
        Self {
            waiting: Some(Waiting {
                head,
                parts: Vec::new(),
            }),
            ..default()
        }
    }
}

/// One thing that is written down.
struct Leaf {
    name: &'static str,
    write: fn(&World) -> serde_json::Result<String>,
    read: fn(&str) -> serde_json::Result<Part>,
}

const fn leaf<T: Resource + Serialize + DeserializeOwned>(name: &'static str) -> Leaf {
    Leaf {
        name,
        write: |world| serde_json::to_string(world.resource::<T>()),
        read: |text| {
            let value: T = serde_json::from_str(text)?;
            Ok(Box::new(move |world: &mut World| {
                world.insert_resource(value);
            }))
        },
    }
}

/// Everything an expedition owns and that lasts longer than a wave. The names stay for good: whoever plays while a new
/// version comes out goes on with what the old one has written, and what is new in it begins fresh.
const LEAVES: &[Leaf] = &[
    leaf::<GameSession>("session"),
    Leaf {
        write: |world| serde_json::to_string(&world.resource::<HeroVitals>().rested()),
        ..leaf::<HeroVitals>("vitals")
    },
    leaf::<PlayerBuild>("build"),
    leaf::<SelectedHero>("commander"),
    leaf::<HeroState>("offers"),
    leaf::<HeroFusion>("absorbed"),
    leaf::<RecruitmentProgress>("recruitment"),
    leaf::<HeroAbilityRuntime>("abilities"),
    leaf::<HeroAttackSpeedModifier>("haste"),
    leaf::<BasicAttackCounter>("blows"),
    leaf::<ActiveSkill>("active"),
    leaf::<SkillRuntime>("skills"),
    leaf::<SkillEvolution>("evolution"),
    leaf::<EvolutionClock>("evolution clock"),
    leaf::<BranchClock>("branch clock"),
    leaf::<SkillEconomy>("skill draws"),
    leaf::<BondEconomy>("bond draws"),
    leaf::<DraftAntiDrought>("luck"),
    leaf::<DraftContinuation>("draws in a row"),
    leaf::<DraftState>("hands"),
    leaf::<BondRuntime>("bonds"),
    leaf::<BasicRelics>("relics"),
    leaf::<CraftingState>("forge"),
    leaf::<MarketState>("market"),
    leaf::<MarketEffects>("equipment"),
    leaf::<TrialState>("tower"),
    leaf::<GoldChallengeState>("gold challenge"),
    leaf::<EncounterState>("events"),
    Leaf {
        write: |world| serde_json::to_string(&world.resource::<AdventureBossState>().rested()),
        ..leaf::<AdventureBossState>("lairs")
    },
    leaf::<SpawnDirector>("elites"),
    leaf::<DamageLedger>("damage"),
    leaf::<AppliedPermanentBonus>("training"),
    leaf::<RunSeed>("seed"),
    leaf::<RunRng>("dice"),
];

/// The first line vouches for the rest, the second is the head, and every other one is a leaf.
fn write_down(world: &World) -> Result<String, String> {
    let head = serde_json::to_string(&Head::of(world)).map_err(|error| error.to_string())?;
    let mut body = head + "\n";
    for leaf in LEAVES {
        let value = (leaf.write)(world).map_err(|error| format!("{}: {error}", leaf.name))?;
        body += &format!("{}\t{value}\n", leaf.name);
    }
    Ok(format!("{MARK} {:016x}\n{body}", checksum(&body)))
}

/// Reads everything before anything of it is used.
fn read(text: &str) -> Result<Waiting, String> {
    let (first, body) = text.split_once('\n').ok_or("It has no lines")?;
    if first != format!("{MARK} {:016x}", checksum(body)) {
        return Err("It is damaged, or another version has written it".into());
    }
    let mut lines = body.lines();
    let head = serde_json::from_str(lines.next().unwrap_or_default())
        .map_err(|error| format!("head: {error}"))?;
    let values: BTreeMap<&str, &str> = lines.filter_map(|line| line.split_once('\t')).collect();
    let mut parts = Vec::new();
    for leaf in LEAVES {
        if let Some(value) = values.get(leaf.name) {
            parts.push((leaf.read)(value).map_err(|error| format!("{}: {error}", leaf.name))?);
        }
    }
    Ok(Waiting { head, parts })
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<RunRecord>()
        .add_systems(Startup, load.after(super::campaign_progress::load))
        .add_systems(
            Last,
            (
                keep.run_if(due),
                forget.run_if(|session: Res<GameSession>, record: Res<RunRecord>| {
                    session.finished && record.written.is_some()
                }),
            )
                .after(super::campaign_progress::settle_finished_run),
        );
}

fn load(
    mut record: ResMut<RunRecord>,
    progress: Res<CampaignProgress>,
    capture: Option<Res<super::CaptureTarget>>,
) {
    match Storage::run(capture.is_some()) {
        Ok(storage) => record.storage = storage,
        Err(error) => {
            warn!("No battle is written down: {error}");
            return;
        }
    }
    record.look(&progress);
    record.at_once = record.waiting.is_some() && asked_to_go_on();
}

/// The start page has a button for it.
fn asked_to_go_on() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|window| js_sys::Reflect::get(window.as_ref(), &"rogueContinue".into()).ok())
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
    }
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// A wave has begun, or a commander has just been chosen.
fn due(
    record: Res<RunRecord>,
    run: Res<CampaignRun>,
    session: Res<GameSession>,
    selected: Res<SelectedHero>,
    menu: Res<CampaignMenu>,
) -> bool {
    !record.storage.is_memory()
        && !menu.0
        && selected.locked
        && !session.finished
        && record.written != Some((run.run_id, session.wave))
}

fn keep(world: &mut World) {
    let now = (
        world.resource::<CampaignRun>().run_id,
        world.resource::<GameSession>().wave,
    );
    let text = write_down(world);
    let mut record = world.resource_mut::<RunRecord>();
    if let Err(error) = text.and_then(|text| record.storage.write(&text)) {
        warn!("The battle is not written down: {error}");
    }
    record.written = Some(now);
}

/// Nothing waits any more: the battle is over, or another one has begun.
pub(crate) fn forget(world: &mut World) {
    let Some(mut record) = world.get_resource_mut::<RunRecord>() else {
        return;
    };
    if let Err(error) = record.storage.remove() {
        warn!("{error}");
    }
    *record = RunRecord {
        storage: std::mem::take(&mut record.storage),
        ..default()
    };
}

/// The battle that waits at this gate, if the player goes on with it.
pub(crate) fn take(world: &mut World, stage: usize) -> Option<Waiting> {
    let mut record = world.get_resource_mut::<RunRecord>()?;
    if !std::mem::take(&mut record.resume) {
        return None;
    }
    record
        .waiting
        .take_if(|waiting| waiting.head.stage == stage)
}

impl Waiting {
    /// Puts everything back into an expedition that has just been laid out.
    pub(crate) fn restore(self, world: &mut World) {
        for part in self.parts {
            part(world);
        }
        // a lord who still stood on the road comes again
        let fallen = world.resource::<GameSession>().bosses_defeated;
        let mut director = world.resource_mut::<SpawnDirector>();
        for (index, spawned) in director.boss_spawned.iter_mut().enumerate() {
            *spawned = index < fallen as usize;
        }
        super::hero::take_shape(world);
    }
}

#[cfg(test)]
#[path = "run_record/tests.rs"]
mod tests;
