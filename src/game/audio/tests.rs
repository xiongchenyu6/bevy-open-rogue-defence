use super::{cues::Sheet, *};
use crate::game::{
    CampaignMenu, EncounterBoss, EnemyArchetype, EnemyAttackCue, EnemyAttackKind, HeroKind,
    HeroVitals, RaidWarning,
    figures::{Figure, cast},
    gate_feedback::GateImpact,
    hero_abilities::UltimateCues,
    kit::{Asleep, Press, Tap},
    pilot::{self, Pilot},
    testing::whole_game_with,
};
use bevy::{
    ecs::system::RunSystemOnce,
    platform::collections::{HashMap, HashSet},
};
use std::{fs, path::Path};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/audio");
const WINDOW: Vec2 = Vec2::new(1280.0, 720.0);

/// Every sound file, by its name below `assets/audio` without the ending.
fn files() -> Vec<(String, Vec<u8>)> {
    fn walk(folder: &Path, files: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, files);
            } else if path.extension().is_some_and(|ending| ending == "ogg") {
                let name = path.strip_prefix(ROOT).unwrap().with_extension("");
                let name = name.to_str().unwrap().replace('\\', "/");
                files.push((name, fs::read(&path).unwrap()));
            }
        }
    }
    let mut files = Vec::new();
    walk(Path::new(ROOT), &mut files);
    files.sort();
    files
}

fn clip(name: &str, bytes: Vec<u8>) -> Clip {
    clip::unpack(&format!("audio/{name}.ogg"), bytes).unwrap()
}

/// Every file, unpacked.
fn clips() -> Vec<(String, Clip)> {
    std::thread::scope(|scope| {
        let works: Vec<_> = files()
            .into_iter()
            .map(|(name, bytes)| scope.spawn(move || (clip(&name, bytes), name)))
            .collect();
        works
            .into_iter()
            .map(|work| work.join().unwrap())
            .map(|(clip, name)| (name, clip))
            .collect()
    })
}

/// A long recording as one channel for each ear.
fn ears(reel: &clip::Reel) -> [Vec<f32>; 2] {
    let mut spool = reel.play();
    let mut ears = [Vec::new(), Vec::new()];
    while let Some(frame) = spool.next() {
        ears[0].push(frame[0]);
        ears[1].push(frame[1]);
    }
    ears
}

fn plain(take: &Take) -> Vec<f32> {
    take.pcm.iter().map(|y| f32::from(*y) / 32768.0).collect()
}

/// The highest point of the curve through the samples, at four times their rate as BS.1770 has it.
fn true_peak(sound: &[f32]) -> f32 {
    const REACH: isize = 12;
    let kernels = [0.25f32, 0.5, 0.75].map(|part| {
        std::array::from_fn::<f32, { 2 * REACH as usize }, _>(|i| {
            let x = std::f32::consts::PI * (i as f32 - REACH as f32 + 1.0 - part);
            x.sin() / x * (0.5 + 0.5 * (x / REACH as f32).cos())
        })
    });
    let mut most = 0.0f32;
    for (i, y) in sound.iter().enumerate() {
        most = most.max(y.abs());
        // it does not rise far above its samples
        if y.abs() > 0.4 {
            for kernel in &kernels {
                let between: f32 = kernel
                    .iter()
                    .enumerate()
                    .map(|(j, k)| {
                        let at = i as isize + j as isize - REACH + 1;
                        k * sound.get(at as usize).copied().unwrap_or(0.0)
                    })
                    .sum();
                most = most.max(between.abs());
            }
        }
    }
    most
}

/// How much the end differs from the beginning, against the steps inside.
fn seam(sound: &[f32]) -> f32 {
    let mut steps: Vec<f32> = sound
        .windows(2)
        .map(|two| (two[1] - two[0]).abs())
        .collect();
    let jump = (sound[0] - sound[sound.len() - 1]).abs();
    let place = steps.len() * 99 / 100;
    let usual = *steps.select_nth_unstable_by(place, f32::total_cmp).1;
    jump / usual.max(1e-5)
}

#[test]
fn every_cue_has_its_file_and_every_file_is_heard() {
    let mut named: Vec<_> = Cue::ALL
        .iter()
        .map(|cue| cue.sheet().file.to_owned())
        .chain(Mood::ALL.into_iter().flat_map(|mood| {
            let (file, sections) = mood.files();
            (1..=sections).map(move |n| format!("{file}_{n}"))
        }))
        .chain(PLACES.map(|place| format!("places/{place}")))
        .collect();
    named.sort();
    let files = files();
    let there: Vec<_> = files.iter().map(|(name, _)| name.clone()).collect();
    assert_eq!(there, named);
    let bytes: usize = files.iter().map(|(_, bytes)| bytes.len()).sum();
    assert!(bytes < 7_000_000, "{bytes} bytes are too much for the web");
}

#[test]
fn no_file_clips_and_none_has_to_be_blown_up() {
    let mut wrong = Vec::new();
    for (name, clip) in clips() {
        match (&clip, Cue::of_path(&format!("audio/{name}.ogg"))) {
            (Clip::Takes(takes), Some(cue)) => {
                assert_eq!(takes.len(), cue.sheet().takes, "{name}");
                for take in takes.iter() {
                    let peak = true_peak(&plain(take));
                    let gain = cue.sheet().loud - take.loud;
                    if peak > from_db(-1.0) || gain > 6.0 || peak * from_db(gain) > 1.0 {
                        wrong.push(format!(
                            "{name}: peak {peak:.2}, {:.1} LUFS, played {gain:.1} dB louder",
                            take.loud
                        ));
                    }
                }
            }
            (Clip::Reel(reel), None) => {
                let ears = ears(reel);
                let peak = ears
                    .each_ref()
                    .map(|ear| true_peak(ear))
                    .into_iter()
                    .fold(0.0, f32::max);
                // both ears add up
                let loud = 10.0
                    * ears
                        .each_ref()
                        .map(|ear| 10f32.powf(meter::whole(ear) / 10.0))
                        .iter()
                        .sum::<f32>()
                        .log10();
                if peak > from_db(-1.0) || !(-23.5..-17.0).contains(&loud) {
                    wrong.push(format!("{name}: peak {peak:.2}, {loud:.1} LUFS"));
                }
            }
            _ => wrong.push(format!("{name} is neither an effect nor a long piece")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn what_goes_round_has_no_seam() {
    let mut rounds = 0;
    for (name, clip) in clips() {
        let ears = match &clip {
            Clip::Takes(takes)
                if Cue::of_path(&format!("audio/{name}.ogg"))
                    .unwrap()
                    .sheet()
                    .round() =>
            {
                vec![plain(&takes[0])]
            }
            Clip::Reel(reel) if name.starts_with("places/") => ears(reel).into(),
            _ => continue,
        };
        rounds += 1;
        for ear in ears {
            let seam = seam(&ear);
            assert!(
                seam < 2.0,
                "{name} jumps {seam:.1} times as far as it usually goes"
            );
        }
    }
    assert_eq!(rounds, 15);
}

#[test]
fn every_commander_and_every_great_enemy_has_a_voice_of_its_own() {
    let voices: HashSet<Cue> = HeroKind::ALL
        .into_iter()
        .flat_map(|kind| [Cue::weapon(kind), Cue::ultimate(kind)])
        .collect();
    assert_eq!(voices.len(), HeroKind::ALL.len() * 2);
}

#[test]
fn what_must_be_noticed_is_louder_than_the_crowd() {
    let loudness = |wanted: fn(&Sheet) -> bool| {
        Cue::ALL
            .iter()
            .map(|cue| cue.sheet())
            .filter(move |sheet| wanted(sheet))
            .map(|sheet| sheet.loud)
    };
    let alarm = loudness(|sheet| sheet.mark == Some(cues::Mark::Alarm)).fold(0.0, f32::min);
    let crowd = loudness(|sheet| sheet.bus == Bus::Crowd).fold(-60.0, f32::max);
    assert!(alarm >= crowd + 3.0, "{alarm} LUFS over {crowd} LUFS");
}

/// All music there is.
fn score() -> Arc<Score> {
    let mut reels: HashMap<String, clip::Reel> = clips()
        .into_iter()
        .filter_map(|(name, clip)| match clip {
            Clip::Reel(reel) => Some((name, reel)),
            Clip::Takes(_) => None,
        })
        .collect();
    Arc::new(Score(Mood::ALL.map(|mood| {
        let (file, sections) = mood.files();
        (1..=sections)
            .map(|n| reels.remove(&format!("{file}_{n}")).unwrap())
            .collect()
    })))
}

fn play(desk: &Desk, wish: Wish, seconds: f32, record: &mut Record) -> Vec<[f32; 2]> {
    desk.send(&mut Vec::new(), wish);
    let mut out = vec![[0.0; 2]; desk::frames(seconds) as usize];
    desk.render(&mut out, Some(record));
    out
}

/// Decibels of the mean square.
fn strength(sound: &[[f32; 2]]) -> f32 {
    let sum: f32 = sound.iter().map(|[l, r]| l * l + r * r).sum();
    10.0 * (sum / sound.len() as f32 + 1e-12).log10()
}

#[test]
fn music_changes_on_the_bar_and_never_stops() {
    let score = score();
    let desk = Desk::default();
    let mut record = Record::default();
    let mut goes_on = |mood, seconds| {
        let wish = Wish {
            music: 1.0,
            effects: 1.0,
            score: Some(score.clone()),
            mood: Some(mood),
            ..default()
        };
        play(&desk, wish, seconds, &mut record);
        desk.mood()
    };
    // a bar lasts 2.13 seconds
    assert_eq!(goes_on(Mood::Calm, 3.0), Some(Mood::Calm));
    assert_eq!(goes_on(Mood::Fight, 1.2), Some(Mood::Calm));
    assert_eq!(goes_on(Mood::Fight, 0.2), Some(Mood::Fight));
    assert_eq!(goes_on(Mood::Boss, 2.0), Some(Mood::Fight));
    assert_eq!(goes_on(Mood::Boss, 20.0), Some(Mood::Boss));
    // the end does not wait for the bar
    assert_eq!(goes_on(Mood::Victory, 0.6), Some(Mood::Victory));
    let music = &record.buses[Bus::Music as usize];
    for (i, part) in music.chunks(RATE as usize / 4).enumerate().skip(1) {
        assert!(strength(part) > -55.0, "silence after {} s", i as f32 / 4.0);
    }
}

#[test]
fn a_page_stops_the_battle_and_lets_the_music_go_on_more_quietly() {
    let score = score();
    let dig = clip(
        "foes/dig_loop",
        fs::read(format!("{ROOT}/foes/dig_loop.ogg")).unwrap(),
    );
    let Clip::Takes(takes) = dig else { panic!() };
    let desk = Desk::default();
    let mut record = Record::default();
    let mut goes_on = |still| {
        let wish = Wish {
            music: 1.0,
            effects: 1.0,
            still,
            held: vec![Held {
                cue: Cue::DigLoop,
                take: takes[0].clone(),
                gain: 1.0,
                pan: 0.0,
            }],
            score: Some(score.clone()),
            mood: Some(Mood::Fight),
            ..default()
        };
        play(&desk, wish, 3.0, &mut record)
    };
    goes_on(false);
    assert_eq!(desk.heard(), [Cue::DigLoop]);
    goes_on(true);
    assert!(desk.heard().is_empty());
    let quiet = strength(&goes_on(true));
    assert!((-60.0..-26.0).contains(&quiet), "{quiet} dB");
    goes_on(false);
    assert_eq!(desk.heard(), [Cue::DigLoop]);
}

/// The whole game, and everything it says is kept.
fn heard_game() -> App {
    whole_game_with(WINDOW, |app| {
        app.init_resource::<AudioRecorder>();
    })
}

fn sounds(app: &mut App) -> Mut<'_, Sounds> {
    app.world_mut().resource_mut::<Sounds>()
}

#[test]
fn a_horde_never_has_more_voices_than_the_table_allows_at_any_speed() {
    let mut app = heard_game();
    app.world_mut().resource_mut::<AudioRecorder>().running = true;
    let crowd: Vec<_> = Cue::ALL
        .iter()
        .copied()
        .filter(|cue| !cue.sheet().round())
        .collect();
    for speed in [1.0, 4.0, 32.0] {
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_relative_speed(speed);
        for frame in 0..90 {
            for i in 0..40 {
                let cue = crowd[(frame * 7 + i * i) % crowd.len()];
                sounds(&mut app).play(cue).at(Vec3::X * i as f32 * 0.2);
                sounds(&mut app).play(Cue::HitFlesh);
            }
            app.update();
            let heard = sounds(&mut app).desk.heard();
            assert!(heard.len() <= desk::VOICES);
            for cue in &heard {
                let voices = heard.iter().filter(|other| *other == cue).count();
                assert!(voices <= cue.sheet().most, "{voices} times {cue:?}");
            }
        }
    }
    let mix = &app.world().resource::<AudioRecorder>().mix;
    for side in 0..2 {
        let ear: Vec<f32> = mix.iter().map(|frame| frame[side]).collect();
        let peak = true_peak(&ear);
        assert!(peak < from_db(-1.0), "the worst noise reaches {peak:.2}");
    }
}

#[test]
fn what_nobody_hears_is_not_kept_for_later() {
    let mut app = heard_game();
    // the device is gone
    app.world_mut().remove_resource::<AudioRecorder>();
    for _ in 0..60 {
        sounds(&mut app).play(Cue::Crit);
        sounds(&mut app).play(Cue::GateFall);
        app.update();
    }
    // and here it is again
    app.init_resource::<AudioRecorder>();
    app.update();
    app.update();
    let desk = sounds(&mut app).desk.clone();
    assert!(desk.heard().is_empty(), "{:?}", desk.heard());
    assert!(desk.mood().is_some(), "the music goes on");
    sounds(&mut app).play(Cue::Crit);
    app.update();
    app.update();
    assert_eq!(desk.heard(), [Cue::Crit]);
}

#[test]
fn a_blow_strikes_when_it_lands_at_any_speed_of_the_battle() {
    let mut app = heard_game();
    let enemy = app
        .world_mut()
        .spawn(Enemy {
            hp: 1e6,
            max_hp: 1e6,
            speed: 0.0,
            damage: 0.0,
            xp: 0,
            wood: 0,
            gold: 0,
            kill_credit: 0,
            elite: false,
        })
        .id();
    let ghost = app.world_mut().spawn_empty().id();
    for speed in [1.0, 2.0] {
        app.world_mut().resource_mut::<GameSession>().paused = false;
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_relative_speed(speed);
        app.world_mut().insert_resource(AudioRecorder {
            running: true,
            ..default()
        });
        sounds(&mut app).play(Cue::Weight).upon(1.0).by(enemy);
        sounds(&mut app).play(Cue::Smash).upon(1.0).by(ghost);
        for _ in 0..90 {
            app.world_mut().resource_mut::<GameSession>().paused = false;
            app.update();
        }
        let recorder = app.world().resource::<AudioRecorder>();
        assert!(recorder.cues().all(|(_, cue)| cue != "foes/smash"));
        let key = &recorder.record.buses[Bus::Key as usize];
        let hop = RATE as usize / 200;
        let strengths: Vec<_> = key.chunks(hop).map(strength).collect();
        let most = strengths.iter().copied().fold(-120.0, f32::max);
        let strikes = strengths.iter().position(|hop| *hop > most - 6.0);
        let at = strikes.unwrap() as f32 / 200.0;
        assert!((at - 1.0 / speed).abs() < 0.05, "{at} s at speed {speed}");
    }
}

/// Everything a listener needs, and nothing else.
fn stage_for_listeners() -> World {
    let mut world = World::new();
    world.init_resource::<Sounds>();
    world.init_resource::<GameSession>();
    world.init_resource::<GateImpact>();
    world.init_resource::<UltimateCues>();
    world.init_resource::<RaidWarning>();
    world.init_resource::<HeroVitals>();
    world.init_resource::<Messages<EnemyAttackCue>>();
    battle::reset_run(&mut world);
    pages::reset_run(&mut world);
    world
}

fn asked(world: &mut World) -> Vec<Cue> {
    let mut sounds = world.resource_mut::<Sounds>();
    let asked = std::mem::take(&mut sounds.asked);
    asked.into_iter().map(|ask| ask.cue).collect()
}

#[test]
fn the_gate_is_heard_only_when_it_changes() {
    let mut world = stage_for_listeners();
    let full = world.resource::<GameSession>().core_max_hp;
    let mut at = |part: f32| {
        world.resource_mut::<GameSession>().core_hp = full * part;
        let mut heard = Vec::new();
        for _ in 0..3 {
            world.run_system_once(battle::gate).unwrap();
            heard.extend(asked(&mut world));
        }
        heard
    };
    assert_eq!(at(1.0), []);
    assert_eq!(at(0.6), [Cue::GateCrack1]);
    assert_eq!(at(0.3), [Cue::GateCrack2]);
    assert_eq!(at(0.6), []);
    assert_eq!(at(0.0), [Cue::GateFall]);
    assert_eq!(at(1.0), [Cue::GateRebuild]);
}

#[test]
fn a_horde_and_an_ultimate_are_announced_once() {
    let mut world = stage_for_listeners();
    world.run_system_once(battle::great_moments).unwrap();
    asked(&mut world);
    world.resource_mut::<RaidWarning>().remaining_secs = 5.0;
    world.resource_mut::<UltimateCues>().serial += 1;
    world.resource_mut::<UltimateCues>().last_cast =
        Some((HeroKind::FrostOracle, Vec3::ZERO, Vec3::X));
    for _ in 0..5 {
        world.run_system_once(battle::great_moments).unwrap();
    }
    assert_eq!(
        asked(&mut world),
        [Cue::RaidCall, Cue::Horde, Cue::UltimateFrost]
    );
}

#[test]
fn an_enemy_growls_when_it_draws_back_and_strikes_when_it_hits() {
    let mut world = stage_for_listeners();
    for (body, archetype, kind, expected) in [
        (
            "rift_sapper",
            Some(0),
            EnemyAttackKind::Slash,
            vec![Cue::ReadyImp, Cue::Claw],
        ),
        (
            "iron_colossus",
            Some(6),
            EnemyAttackKind::Slam,
            vec![Cue::ReadyStone, Cue::Smash],
        ),
        (
            "void_caster",
            Some(3),
            EnemyAttackKind::Shot,
            vec![Cue::ReadyCult],
        ),
        (
            "null_eye",
            Some(10),
            EnemyAttackKind::Beam,
            vec![Cue::ReadyEye, Cue::Beam],
        ),
        (
            "tidehorn",
            None,
            EnemyAttackKind::Burst,
            vec![Cue::TidehornReady, Cue::Weight],
        ),
        // somebody on trial wears the body of a boss, and is none
        (
            "dread_veil",
            None,
            EnemyAttackKind::Slam,
            vec![Cue::ReadyCult, Cue::Smash],
        ),
    ] {
        let source = world.spawn(Figure::new(cast::look(body))).id();
        if body == "tidehorn" {
            world.entity_mut(source).insert(EncounterBoss { index: 1 });
        }
        if let Some(archetype) = archetype {
            world.entity_mut(source).insert(EnemyArchetype(archetype));
        }
        world.write_message(EnemyAttackCue {
            source,
            origin: Vec3::X,
            target: Vec3::ZERO,
            kind,
            contact: 0.5,
        });
        world.run_system_once(battle::foes_strike).unwrap();
        assert_eq!(asked(&mut world), expected, "{body}");
        world.resource_mut::<Messages<EnemyAttackCue>>().clear();
    }
}

#[test]
fn a_button_answers_and_one_that_sleeps_refuses() {
    let mut world = stage_for_listeners();
    world.spawn((Press::Plain, Tap(true), Interaction::None));
    world.spawn((Press::Gold, Tap(true), Interaction::None));
    world.spawn((Press::Gold, Tap(false), Interaction::Hovered));
    world.run_system_once(pages::buttons).unwrap();
    assert_eq!(asked(&mut world), [Cue::Tap, Cue::TapGold]);
    world.spawn((Press::Plain, Tap(false), Interaction::Pressed, Asleep));
    world.run_system_once(pages::buttons).unwrap();
    assert!(asked(&mut world).contains(&Cue::Deny));
}

#[test]
fn a_whole_fight_is_heard_and_nothing_in_it_clips() {
    let mut app = whole_game_with(WINDOW, |app| {
        app.insert_resource(AudioRecorder {
            running: true,
            ..default()
        })
        .insert_resource(Pilot::new(7, true))
        .add_plugins(pilot::plugin);
    });
    assert!(!app.world().resource::<CampaignMenu>().0);
    let mut moods = Vec::new();
    for _ in 0..60 * 75 {
        app.update();
        let mood = sounds(&mut app).desk.mood();
        if moods.last() != Some(&mood) {
            moods.push(mood);
        }
    }
    let recorder = app.world().resource::<AudioRecorder>();
    let mut times: HashMap<&str, usize> = HashMap::default();
    for (_, cue) in recorder.cues() {
        *times.entry(cue.split_once('/').unwrap().0).or_default() += 1;
    }
    for family in ["weapons", "hits", "foes", "hero", "pages"] {
        assert!(times.contains_key(family), "no {family} in {times:?}");
    }
    assert!(
        moods.contains(&Some(Mood::Calm)) && moods.contains(&Some(Mood::Fight)),
        "{moods:?}"
    );
    for side in 0..2 {
        let ear: Vec<f32> = recorder.mix.iter().map(|frame| frame[side]).collect();
        assert!(true_peak(&ear) < from_db(-1.0));
        let loud = meter::whole(&ear);
        assert!(
            (-34.0..-17.0).contains(&loud),
            "{loud:.1} LUFS in ear {side}"
        );
    }
}
