use super::*;
use crate::game::{
    CampaignReward, HeroStatsSnapshot, RunRequest,
    pilot::{self, Pilot},
    run_reset::reset_run,
    testing::{press, whole_game, whole_game_with},
};
use bevy::{ecs::component::ComponentId, time::TimeUpdateStrategy};
use std::{collections::BTreeSet, path::PathBuf, time::Duration};

const WINDOW: Vec2 = Vec2::new(1280.0, 720.0);

/// A game that is played by itself, in steps of a thirtieth of a second.
fn played(seed: u64) -> App {
    let mut app = whole_game_with(WINDOW, |app| {
        app.insert_resource(Pilot::new(seed, true))
            .add_plugins(pilot::plugin);
    });
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 30.0,
    )));
    app
}

fn march(app: &mut App, stage: usize) {
    let mut progress = app.world_mut().resource_mut::<CampaignProgress>();
    progress.unlocked = 6;
    progress.upgrades = [4; 6];
    app.world_mut().resource_mut::<RunRequest>().0 = Some(stage);
    app.update();
}

/// Plays until this holds.
fn until(app: &mut App, what: &str, holds: impl Fn(&World) -> bool) {
    for _ in 0..60_000 {
        if holds(app.world()) {
            return;
        }
        app.update();
    }
    panic!("{what} does not come");
}

fn wave(world: &World) -> u32 {
    world.resource::<GameSession>().wave
}

/// An expedition that has just been laid out takes everything over; nothing has moved yet.
fn put_back(world: &mut World, text: &str) {
    let waiting = read(text).unwrap();
    reset_run(world, waiting.head.stage);
    waiting.restore(world);
}

/// The game is opened again, and he goes on with what was written down.
fn go_on(app: &mut App, text: &str) {
    let waiting = read(text).unwrap();
    let stage = waiting.head.stage;
    let mut record = app.world_mut().resource_mut::<RunRecord>();
    (record.waiting, record.resume) = (Some(waiting), true);
    march(app, stage);
}

/// The pause page is open.
fn stands_still(app: &mut App) -> bool {
    app.update();
    app.world().resource::<GameSession>().paused
}

/// What the record does not hold itself but what follows from it.
fn follows(world: &mut World) -> String {
    let mut heroes = world.query::<(&crate::game::HeroIdentity, &crate::game::figures::Figure)>();
    let looks: Vec<_> = heroes
        .iter(world)
        .map(|(who, figure)| format!("{:?} as {}", who.0, figure.look.name))
        .collect();
    format!("{looks:?} {:?}", world.resource::<HeroStatsSnapshot>())
}

/// The last lord is still to come, and he owns what one owns by then.
fn towards_the_end(world: &mut World) {
    let mut session = world.resource_mut::<GameSession>();
    (session.elapsed, session.level, session.bosses_defeated) = (22.8 * 60.0, 45, 4);
    let mut director = world.resource_mut::<SpawnDirector>();
    director.boss_spawned = [true, true, true, true, false];
    let mut build = world.resource_mut::<PlayerBuild>();
    build.skills[..6].fill(5);
    build.owned_bond_cards.fill(true);
}

#[test]
fn a_battle_goes_on_with_everything_that_was_owned_and_can_be_won() {
    let mut app = played(5);
    march(&mut app, 0);
    until(&mut app, "wave 4", |world| wave(world) == 4);
    let mut again = played(5);
    let [_, left] = [false, true].map(|late| {
        if late {
            towards_the_end(app.world_mut());
            until(&mut app, "wave 24", |world| wave(world) == 24);
        }
        let left = write_down(app.world()).unwrap();
        put_back(again.world_mut(), &left);
        assert_eq!(write_down(again.world()).unwrap(), left);
        // one frame, in which the stats follow from what is owned
        for app in [&mut app, &mut again] {
            app.world_mut().resource_mut::<GameSession>().paused = true;
            app.update();
        }
        assert_eq!(follows(again.world_mut()), follows(app.world_mut()));
        app.world_mut().resource_mut::<GameSession>().paused = false;
        left
    });
    drop(app);
    go_on(&mut again, &left);
    assert!(again.world().resource::<GameSession>().total_kills > 50);
    assert!(stands_still(&mut again));
    press(&mut again, KeyCode::Escape);
    assert!(!stands_still(&mut again));
    until(&mut again, "the end", |world| {
        world.resource::<GameSession>().finished
    });
    assert!(again.world().resource::<GameSession>().victory);
}

#[test]
fn every_gate_can_be_taken_up_again_from_its_first_wave() {
    let mut app = played(11);
    let mut again = played(12);
    for stage in 0..crate::game::CHAPTER_COUNT {
        march(&mut app, stage);
        until(&mut app, "a commander", |world| {
            world.resource::<SelectedHero>().locked
        });
        let left = write_down(app.world()).unwrap();
        put_back(again.world_mut(), &left);
        assert_eq!(write_down(again.world()).unwrap(), left, "gate {stage}");
        go_on(&mut again, &left);
        assert_eq!(again.world().resource::<CampaignRun>().stage, stage);
        let hero = again.world().resource::<SelectedHero>();
        assert!(hero.locked && hero.kind == app.world().resource::<SelectedHero>().kind);
        let duration = again.world().resource::<GameSession>().duration;
        assert_eq!(duration, app.world().resource::<GameSession>().duration);
    }
}

/// The resources that were touched since the trackers were cleared.
fn touched(world: &World) -> BTreeSet<ComponentId> {
    world
        .iter_resources()
        .map(|(info, _)| info.id())
        .filter(|id| world.is_resource_changed_by_id(*id))
        .collect()
}

/// How many things a new expedition renews that the record does not hold: a moment of the battle, as the clocks of the
/// blows, the figures of a wave and the marks on the ground, or something that belongs to the game and not to the
/// expedition, as its lessons. A new resource in a `reset_run` makes the number wrong: does it belong into the record?
const FRESH: usize = 42;

#[test]
fn everything_an_expedition_renews_is_written_down_or_begins_fresh() {
    let mut app = whole_game(WINDOW);
    let world = app.world_mut();
    let left = write_down(world).unwrap();
    world.clear_trackers();
    reset_run(world, 0);
    let renewed = touched(world);
    world.clear_trackers();
    read(&left).unwrap().restore(world);
    let kept = touched(world);
    assert_eq!(kept.len(), LEAVES.len());
    assert!(
        kept.is_subset(&renewed),
        "something is kept that nobody renews"
    );
    assert_eq!(renewed.len() - kept.len(), FRESH);
}

fn place(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("rogue-run-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder.join("campaign.run")
}

#[test]
fn the_record_follows_the_waves_and_goes_with_the_end() {
    let path = place("waves");
    let told = |path: &PathBuf| read(&std::fs::read_to_string(path).unwrap()).unwrap().head;
    let mut app = played(3);
    app.insert_resource(RunRecord {
        storage: Storage::File(path.clone()),
        ..default()
    });
    march(&mut app, 1);
    assert!(!path.exists(), "nobody has the command yet");
    until(&mut app, "a commander", |world| {
        world.resource::<SelectedHero>().locked
    });
    app.update();
    let head = told(&path);
    assert_eq!((head.stage, head.wave), (1, 1));
    until(&mut app, "wave 3", |world| wave(world) == 3);
    app.update();
    assert_eq!(told(&path).wave, 3);
    // won or lost
    app.world_mut().resource_mut::<GameSession>().finished = true;
    app.update();
    assert!(app.world().resource::<CampaignReward>().last.is_some());
    assert!(!path.exists());
    // left
    march(&mut app, 0);
    until(&mut app, "the next record", |_| path.exists());
    crate::game::campaign_ui::open_chapters(app.world_mut());
    app.update();
    assert!(!path.exists());
}

#[test]
fn a_record_that_cannot_be_read_is_dropped() {
    let mut app = whole_game(WINDOW);
    let world = app.world_mut();
    let good = write_down(world).unwrap();
    let closed = {
        world.resource_mut::<CampaignRun>().stage = 4;
        write_down(world).unwrap()
    };
    let resealed = |text: &str, from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        let body = text.split_once('\n').unwrap().1.replace(from, to);
        format!("{MARK} {:016x}\n{body}", checksum(&body))
    };
    let path = place("broken");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    for (text, reads) in [
        (good.clone(), true),
        (closed, false),
        (String::new(), false),
        ("RUN".into(), false),
        (good.replace("session\t", "session\t "), false),
        (good.replace(MARK, "ROGUE-RUN-0"), false),
        (good[..good.len() / 2].to_owned(), false),
        (resealed(&good, "\"wave\":1", "\"wave\":\"one\""), false),
        (resealed(&good, "build\t{", "build\t["), false),
        // what a newer version knows and an older one does not
        (resealed(&good, "relics\t", "something else\t"), true),
        (resealed(&good, "\"total_kills\":0,", ""), true),
    ] {
        std::fs::write(&path, &text).unwrap();
        let mut record = RunRecord {
            storage: Storage::File(path.clone()),
            ..default()
        };
        record.look(&CampaignProgress::default());
        assert_eq!(record.waiting.is_some(), reads, "{text}");
        assert_eq!(record.lost, !reads);
        assert_eq!(path.exists(), reads, "it is asked for once");
    }
}
