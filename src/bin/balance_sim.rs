//! Plays one whole expedition without drawing it: the game itself, sixty steps a second, with the
//! pilot at the keys. Tells how it went in one line of JSON; `tools/balance.py` runs many of them.
//!
//! balance_sim HERO CHAPTER SEED [shards=N] [health=X] [damage=X] [idle] [coarse]
//!
//! `health` and `damage` multiply those of all foes, to try out other numbers without a new build.
//! `coarse` takes thirty steps a second: half the time for a first look.
//! `shards` are spent on training before the battle, always on the cheapest lesson. With `idle`
//! nobody moves, learns or buys: the commander is sent out and stays where he stands.
use bevy::{
    audio::AudioPlugin,
    ecs::schedule::{ScheduleLabel, SingleThreadedExecutor},
    prelude::*,
    render::RenderPlugin,
    time::TimeUpdateStrategy,
    window::ExitCondition,
    winit::WinitPlugin,
};
use rogue_commander::game::{
    BondId, CampaignMenu, CampaignProgress, CampaignReward, CaptureTarget, ChapterCatalog,
    DamageLedger, GamePlugin, GameSession, HeroFusion, HeroKind, HeroVitals, Needed, PlayerBuild,
    Roster, RunRequest, RunRng, RunSeed,
    content::{HEROES, SKILLS},
    equipment, lead_with,
    pilot::{self, Pilot},
};
use serde_json::{Map, Value, json};
use std::time::{Duration, Instant};

/// Pages stop the clock of the battle, not this one.
const MOST_MINUTES: f64 = 60.0;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [hero, chapter, seed, rest @ ..] = &words[..] else {
        panic!("balance_sim HERO CHAPTER SEED [shards=N] [health=X] [damage=X] [idle] [coarse]");
    };
    let kind = HeroKind::ALL[HEROES
        .iter()
        .position(|known| known.id == hero)
        .unwrap_or_else(|| panic!("nobody is called {hero}"))];
    let chapter: usize = chapter.parse().expect("a chapter from 0 on");
    let seed: u64 = seed.parse().expect("a seed");
    let asked = |wish: &str| rest.iter().any(|word| word == wish);
    let idle = asked("idle");
    let step = if asked("coarse") {
        1.0 / 30.0
    } else {
        1.0 / 60.0
    };
    let number = |name: &str, usual: f32| {
        rest.iter()
            .find_map(|word| word.strip_prefix(name)?.strip_prefix('='))
            .map_or(usual, |value| value.parse().expect("a number"))
    };
    let shards = number("shards", 0.0) as u32;
    let (health, damage) = (number("health", 1.0), number("damage", 1.0));

    let mut app = stage(seed, !idle, step);
    let upgrades = {
        let mut progress = app.world_mut().resource_mut::<CampaignProgress>();
        progress.unlocked = progress.unlocked.max(chapter as u8 + 1);
        train(&mut progress, shards);
        progress.upgrades
    };
    app.world_mut()
        .resource_mut::<ChapterCatalog>()
        .strengthen(health, damage);
    app.world_mut().resource_mut::<CampaignMenu>().0 = false;
    app.world_mut().resource_mut::<RunRequest>().0 = Some(chapter);
    for _ in 0..3 {
        app.update();
    }
    lead_with(app.world_mut(), kind);

    let (mut watch, started, mut steps) = (Watch::default(), Instant::now(), 0);
    while f64::from(steps) * step < MOST_MINUTES * 60.0
        && !app.world().resource::<GameSession>().finished
    {
        app.update();
        watch.look(app.world());
        steps += 1;
    }
    let took = started.elapsed().as_secs_f64();
    for _ in 0..3 {
        app.update();
    }
    let mut told = watch.tell(app.world());
    let run = json!({
        "hero": hero, "chapter": chapter, "seed": seed, "idle": idle,
        "shards": shards, "training": upgrades, "health": health, "damage_of_foes": damage,
        "minutes": f64::from(steps) * step / 60.0,
        "step_ms": took * 1000.0 / f64::from(steps.max(1)),
    });
    told.extend(run.as_object().unwrap().clone());
    println!("{}", Value::Object(told));
}

/// The game without a window, a graphics card or ears, and with everybody who can appear in it.
fn stage(seed: u64, plays: bool, step: f64) -> App {
    let root = std::env::var("ROGUE_SIM_ASSET_ROOT")
        .unwrap_or_else(|_| format!("{}/assets", env!("CARGO_MANIFEST_DIR")));
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: root,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    resolution: (1280, 720).into(),
                    ..default()
                }),
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(bevy::log::LogPlugin {
                filter: "error".into(),
                ..default()
            })
            .disable::<RenderPlugin>()
            .disable::<WinitPlugin>()
            .disable::<AudioPlugin>()
            .disable::<bevy::core_pipeline::CorePipelinePlugin>()
            .disable::<bevy::post_process::PostProcessPlugin>()
            .disable::<bevy::anti_alias::AntiAliasPlugin>()
            .disable::<bevy::sprite_render::SpriteRenderPlugin>()
            .disable::<bevy::ui_render::UiRenderPlugin>()
            .disable::<bevy::pbr::PbrPlugin>()
            .disable::<bevy::gizmos_render::GizmoRenderPlugin>()
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>(),
    )
    .init_asset::<StandardMaterial>()
    .init_asset::<bevy::audio::AudioSource>()
    .init_asset_loader::<bevy::audio::AudioLoader>()
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
    .insert_resource(RunSeed(seed))
    .insert_resource(RunRng::from_seed(seed))
    // nothing of this is written into the player's own save
    .insert_resource(CaptureTarget(default()))
    .insert_resource(Pilot::new(seed, plays))
    .add_plugins((GamePlugin, pilot::plugin));
    // the same order at every run
    for label in [
        First.intern(),
        PreUpdate.intern(),
        Update.intern(),
        PostUpdate.intern(),
        Last.intern(),
    ] {
        app.edit_schedule(label, |schedule| {
            schedule.set_executor(SingleThreadedExecutor::new());
        });
    }
    app.finish();
    app.cleanup();
    let started = Instant::now();
    loop {
        app.update();
        let world = app.world();
        let files = world.resource::<AssetServer>();
        let figures = &world.resource::<Needed>().0["figures"];
        if world.contains_resource::<ChapterCatalog>()
            && (figures.iter()).all(|file| files.is_loaded_with_dependencies(file.id()))
        {
            break;
        }
        assert!(started.elapsed().as_secs() < 90, "the figures do not load");
        std::thread::sleep(Duration::from_millis(5));
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        step,
    )));
    app
}

fn train(progress: &mut CampaignProgress, shards: u32) {
    progress.currency = shards;
    let cheapest = |progress: &CampaignProgress| {
        (0..progress.upgrades.len())
            .filter_map(|lesson| Some((progress.upgrade_cost(lesson)?, lesson)))
            .min()
    };
    while let Some((_, lesson)) = cheapest(progress)
        && progress.purchase(lesson)
    {}
    progress.currency = 0;
}

/// What is worth telling afterwards.
#[derive(Default)]
struct Watch {
    gate_falls: Vec<f32>,
    deaths: Vec<f32>,
    lords_fell: Vec<f32>,
    gate_down: bool,
    minute: Minute,
    minutes: Vec<Value>,
}

/// One minute of the battle.
struct Minute {
    /// the lowest share of life and gate in it
    life: f32,
    gate: f32,
    most_foes: usize,
    /// what the ledger said when it began
    damage: f32,
    thrown: f32,
    kills: u32,
}

impl Default for Minute {
    fn default() -> Self {
        Self {
            life: 1.0,
            gate: 1.0,
            most_foes: 0,
            damage: 0.0,
            thrown: 0.0,
            kills: 0,
        }
    }
}

impl Watch {
    fn look(&mut self, world: &World) {
        let session = world.resource::<GameSession>();
        let vitals = world.resource::<HeroVitals>();
        let build = world.resource::<PlayerBuild>();
        let foes = world.resource::<Roster>().foes();
        let gate = session.core_hp / session.core_max_hp.max(1.0);
        if gate <= 0.0 && !self.gate_down {
            self.gate_falls.push(session.elapsed);
        }
        self.gate_down = gate <= 0.0;
        while self.deaths.len() < vitals.deaths as usize {
            self.deaths.push(session.elapsed);
        }
        while self.lords_fell.len() < session.bosses_defeated as usize {
            self.lords_fell.push(session.elapsed);
        }
        let minute = &mut self.minute;
        minute.gate = minute.gate.min(gate);
        minute.life = minute.life.min(vitals.health / vitals.max_health.max(1.0));
        minute.most_foes = minute.most_foes.max(foes);
        if session.elapsed >= 60.0 * (self.minutes.len() + 1) as f32 {
            let ledger = world.resource::<DamageLedger>();
            let (damage, thrown) = (ledger.whole(), ledger.thrown);
            self.minutes.push(json!({
                "level": session.level,
                "life": two(minute.life),
                "gate": two(minute.gate),
                "foes": minute.most_foes,
                "dps": ((damage - minute.damage) / 60.0).round(),
                "thrown": ((thrown - minute.thrown) / 60.0).round(),
                "kills": session.total_kills - minute.kills,
                "max_life": vitals.max_health.round(),
                "strength": vitals.strength.round(),
                "agility": vitals.agility.round(),
                "intelligence": vitals.intelligence.round(),
                "spell_power": vitals.spell_power().round(),
                "attack": build.attack_damage.round(),
                "attacks_a_second": two(build.attacks_per_second),
                "armor": vitals.armor.round(),
            }));
            self.minute = Minute {
                damage,
                thrown,
                kills: session.total_kills,
                ..default()
            };
        }
    }

    fn tell(self, world: &World) -> Map<String, Value> {
        let session = world.resource::<GameSession>();
        let build = world.resource::<PlayerBuild>();
        let ledger = world.resource::<DamageLedger>();
        let fusion = world.resource::<HeroFusion>();
        let reward = world.resource::<CampaignReward>();
        let whole = ledger.whole().max(1.0);
        let mut damage = Map::new();
        for (what, done) in [
            ("weapon", ledger.weapon),
            ("ultimate", ledger.ultimate),
            ("bonds", ledger.bonds),
            ("equipment", ledger.equipment),
        ] {
            damage.insert(what.into(), json!(two(done / whole)));
        }
        let mut skills = Map::new();
        for ((skill, rank), done) in SKILLS.iter().zip(build.skills).zip(ledger.skills) {
            if rank > 0 {
                skills.insert(skill.id.into(), json!([rank, two(done / whole)]));
            }
        }
        let bonds: Vec<_> = BondId::ALL
            .iter()
            .filter(|family| build.bond_complete(**family))
            .map(|family| family.definition().id)
            .collect();
        let commanders: Vec<_> = HeroKind::ALL
            .iter()
            .filter(|kind| fusion.has(**kind))
            .map(|kind| HEROES[kind.index()].id)
            .collect();
        let told = json!({
            "victory": session.victory,
            "finished": session.finished,
            "seconds": session.elapsed.round(),
            "level": session.level,
            "kills": session.total_kills,
            "lords_fell": rounded(&self.lords_fell),
            "deaths": rounded(&self.deaths),
            "gate_falls": rounded(&self.gate_falls),
            "reward": reward.last.as_ref().map(|gain| gain.reward),
            "damage": damage,
            "skills": skills,
            "bonds": bonds,
            "commanders": commanders,
            "equipment": equipment(world),
            "curve": self.minutes,
        });
        let Value::Object(told) = told else {
            unreachable!()
        };
        told
    }
}

fn two(share: f32) -> f64 {
    (f64::from(share) * 100.0).round() / 100.0
}

fn rounded(times: &[f32]) -> Vec<f32> {
    times.iter().map(|time| time.round()).collect()
}
