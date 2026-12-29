//! What the game sounds like. `docs/audio.md` tells how the sounds are made and how they come together.
//!
//! [`battle`] and [`pages`] listen to what happens and ask [`Sounds`] for cues; [`scene`] says which music and which place
//! it is. At the end of a frame everything goes to the [`desk`], which mixes it for the device.
mod battle;
mod clip;
mod cues;
mod desk;
mod meter;
mod pages;
mod preferences;
mod scene;
mod score;

use bevy::{
    audio::{AddAudioSource, AudioPlugin},
    prelude::*,
    window::AppLifecycle,
};
use std::sync::Arc;

use super::{BattleCamera, Enemy, GameSession, Needed, campaign::PLACES};
use clip::{Clip, ClipLoader, Take};
use cues::Bus;
use desk::{Desk, Held, RATE, Record, Shot, Wish, from_db};
use score::{Mood, Score};

pub(crate) use cues::Cue;
pub use preferences::{AudioPreferences, AudioSaveStatus};

/// Seconds without anybody who listens after which nothing is kept for later.
const DEAF: f32 = 0.25;

pub struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<Clip>()
            .init_asset_loader::<ClipLoader>()
            .init_resource::<Sounds>()
            .add_plugins((
                preferences::plugin,
                battle::plugin,
                pages::plugin,
                scene::plugin,
            ))
            .add_message::<AppLifecycle>()
            .add_systems(PreUpdate, sleep)
            .configure_sets(Last, (Listen, Mix).chain())
            .add_systems(Last, (send, keep_record).chain().in_set(Mix));
    }

    /// The files are fetched only where somebody can hear them.
    fn finish(&self, app: &mut App) {
        let device = app.is_plugin_added::<AudioPlugin>();
        let recorded = app.world().contains_resource::<AudioRecorder>();
        if device || recorded {
            let shelf = Shelf::fetch(app.world().resource::<AssetServer>());
            let files = shelf.files().map(|file| file.clone().untyped()).collect();
            let world = app.world_mut();
            world
                .get_resource_or_init::<Needed>()
                .0
                .insert("sounds", files);
            world.resource_mut::<Sounds>().shelf = Some(shelf);
        }
        if device && !recorded {
            app.add_audio_source::<Desk>();
            let desk = app.world().resource::<Sounds>().desk.clone();
            let desk = app.world_mut().resource_mut::<Assets<Desk>>().add(desk);
            app.world_mut()
                .spawn((Name::new("Mixing desk"), AudioPlayer(desk)));
        }
    }
}

/// Whoever asks for sounds does it here, at the end of the frame, when everything has happened.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Listen;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
struct Mix;

/// The files, by who needs them.
struct Shelf {
    cues: Vec<Handle<Clip>>,
    music: [Vec<Handle<Clip>>; Mood::ALL.len()],
    place: Option<(usize, Handle<Clip>)>,
}

impl Shelf {
    fn fetch(server: &AssetServer) -> Self {
        Self {
            cues: Cue::ALL
                .iter()
                .map(|cue| server.load(format!("audio/{}.ogg", cue.sheet().file)))
                .collect(),
            music: Mood::ALL.map(|mood| {
                let (file, sections) = mood.files();
                (1..=sections)
                    .map(|n| server.load(format!("audio/{file}_{n}.ogg")))
                    .collect()
            }),
            place: None,
        }
    }

    /// What every battle needs.
    fn files(&self) -> impl Iterator<Item = &Handle<Clip>> {
        self.cues.iter().chain(self.music.iter().flatten())
    }
}

/// When it is heard, in seconds from now. For the battle they pass as quickly as the battle does.
#[derive(Clone, Copy, Debug)]
enum When {
    /// It begins then.
    From(f32),
    /// It strikes then.
    Upon(f32),
}

/// A cue somebody has asked for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ask {
    cue: Cue,
    at: Option<Vec3>,
    gain: f32,
    speed: f32,
    when: When,
    by: Option<Entity>,
}

impl Ask {
    /// Where in the world it happens.
    pub(crate) fn at(&mut self, at: Vec3) -> &mut Self {
        self.at = Some(at);
        self
    }

    /// Decibels on top of what the table says.
    pub(crate) fn gain(&mut self, gain: f32) -> &mut Self {
        self.gain = gain;
        self
    }

    fn speed(&mut self, speed: f32) -> &mut Self {
        self.speed = speed;
        self
    }

    fn from(&mut self, seconds: f32) -> &mut Self {
        self.when = When::From(seconds);
        self
    }

    fn upon(&mut self, seconds: f32) -> &mut Self {
        self.when = When::Upon(seconds);
        self
    }

    /// An enemy that has to live until then.
    fn by(&mut self, enemy: Entity) -> &mut Self {
        self.by = Some(enemy);
        self
    }
}

/// What waits for its moment.
struct Later {
    ask: Ask,
    take: usize,
    /// Seconds until then, as the battle counts them.
    left: f32,
    /// Seconds that it needs to get there, as the ear counts them.
    lead: f32,
}

#[derive(Resource)]
pub(crate) struct Sounds {
    desk: Desk,
    shelf: Option<Shelf>,
    asked: Vec<Ask>,
    /// What goes on in this frame: cue, decibels on top, where.
    held: Vec<(Cue, f32, Option<Vec3>)>,
    later: Vec<Later>,
    mood: Option<Mood>,
    /// What was played last of every cue.
    takes: [usize; Cue::COUNT],
    dice: u32,
    score: Arc<Score>,
    /// What the device had asked for a frame ago, and for how long it has not asked.
    rendered: u64,
    deaf: f32,
}

impl Default for Sounds {
    fn default() -> Self {
        Self {
            desk: Desk::default(),
            shelf: None,
            asked: Vec::new(),
            held: Vec::new(),
            later: Vec::new(),
            mood: None,
            takes: [0; Cue::COUNT],
            dice: 0x2545_F491,
            score: Arc::default(),
            rendered: 0,
            deaf: 0.0,
        }
    }
}

impl Sounds {
    /// Plays a cue now, unless the returned [`Ask`] is told something else.
    pub(crate) fn play(&mut self, cue: Cue) -> &mut Ask {
        self.asked.push(Ask {
            cue,
            at: None,
            gain: 0.0,
            speed: 1.0,
            when: When::From(0.0),
            by: None,
        });
        self.asked.last_mut().expect("it has just been put there")
    }

    /// Goes on for as long as it is asked for in every frame.
    fn hold(&mut self, cue: Cue, gain: f32, at: Option<Vec3>) {
        match self.held.iter_mut().find(|held| held.0 == cue) {
            // two of a kind are one, a little louder
            Some(held) => held.1 += 1.5,
            None => self.held.push((cue, gain, at)),
        }
    }

    /// 0 to 1.
    fn chance(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Never the same take twice in a row.
    fn turn(&mut self, cue: Cue) -> usize {
        let takes = cue.sheet().takes;
        if takes > 1 {
            let step = 1 + (self.chance() * (takes - 1) as f32) as usize;
            self.takes[cue as usize] = (self.takes[cue as usize] + step) % takes;
        }
        self.takes[cue as usize]
    }

    fn shot(&mut self, ask: &Ask, take: &Take, skip: f32, pan: f32) -> Shot {
        let sheet = ask.cue.sheet();
        let bend = (self.chance() * 2.0 - 1.0) * sheet.spread;
        let level = sheet.loud - take.loud + ask.gain + self.chance() - 0.5;
        Shot {
            cue: ask.cue,
            take: take.clone(),
            gain: from_db(level),
            pan,
            speed: ask.speed * (1.0 + bend),
            skip,
        }
    }
}

/// Where in the picture something is: -1 is its left edge, 1 its right.
fn side(view: &Query<(&Camera, &GlobalTransform), With<BattleCamera>>, at: Option<Vec3>) -> f32 {
    at.zip(view.single().ok())
        .and_then(|(at, (camera, eye))| camera.world_to_ndc(eye, at))
        .map_or(0.0, |place| place.x.clamp(-1.0, 1.0))
}

/// A telephone puts the game to sleep when another app is opened. It has one frame left then.
fn sleep(mut changes: MessageReader<AppLifecycle>, sounds: Res<Sounds>) {
    for change in changes.read() {
        let asleep = matches!(change, AppLifecycle::WillSuspend | AppLifecycle::Suspended);
        sounds.desk.sleep(asleep);
    }
}

/// Everything that was asked for in this frame goes to the desk.
fn send(
    mut sounds: ResMut<Sounds>,
    clips: Res<Assets<Clip>>,
    preferences: Res<AudioPreferences>,
    session: Res<GameSession>,
    time: Res<Time>,
    real: Res<Time<Real>>,
    view: Query<(&Camera, &GlobalTransform), With<BattleCamera>>,
    enemies: Query<(), With<Enemy>>,
) {
    let sounds = &mut *sounds;
    let asked = std::mem::take(&mut sounds.asked);
    let held = std::mem::take(&mut sounds.held);
    let Some(shelf) = sounds.shelf.take() else {
        return;
    };
    let rendered = sounds.desk.rendered();
    sounds.deaf = if rendered == sounds.rendered {
        sounds.deaf + real.delta_secs()
    } else {
        0.0
    };
    sounds.rendered = rendered;
    let takes = |cue: Cue| match clips.get(&shelf.cues[cue as usize]) {
        Some(Clip::Takes(takes)) => Some(takes),
        _ => None,
    };
    let still = session.still();
    let passed = real.delta_secs();
    // battle seconds in a second of the ear
    let pace = if still || passed <= 0.0 {
        0.0
    } else {
        time.delta_secs() / passed
    };
    let mut later = std::mem::take(&mut sounds.later);
    for one in &mut later {
        one.left -= passed
            * if one.ask.cue.sheet().bus == Bus::Pages {
                1.0
            } else {
                pace
            };
    }
    later.retain(|one| one.ask.by.is_none_or(|enemy| enemies.contains(enemy)));
    for ask in asked {
        if let Some(takes) = takes(ask.cue) {
            let take = sounds.turn(ask.cue);
            let (left, lead) = match ask.when {
                When::From(seconds) => (seconds, 0.0),
                When::Upon(seconds) => (seconds, takes[take].lead),
            };
            later.push(Later {
                ask,
                take,
                left,
                lead,
            });
        }
    }
    let mut shots = Vec::new();
    for one in later {
        let pace = if one.ask.cue.sheet().bus == Bus::Pages {
            1.0
        } else {
            pace
        };
        let late = one.lead * pace - one.left;
        if late < 0.0 || (pace == 0.0 && one.lead > 0.0) {
            sounds.later.push(one);
        } else if let Some(takes) = takes(one.ask.cue) {
            let skip = if one.lead > 0.0 { late / pace } else { 0.0 };
            let pan = side(&view, one.ask.at);
            shots.push(sounds.shot(&one.ask, &takes[one.take], skip, pan));
        }
    }
    if sounds.deaf > DEAF {
        shots.clear();
        sounds.desk.forget();
    }
    let reel = |file: &Handle<Clip>| match clips.get(file) {
        Some(Clip::Reel(reel)) => Some(reel.clone()),
        _ => None,
    };
    let sections = Mood::ALL.map(|mood| {
        let files = &shelf.music[mood as usize];
        files.iter().filter(|file| clips.contains(*file)).count()
    });
    let known = sounds.score.0.each_ref().map(Vec::len);
    if sections != known {
        sounds.score = Arc::new(Score(Mood::ALL.map(|mood| {
            let files = &shelf.music[mood as usize];
            files.iter().filter_map(reel).collect()
        })));
    }
    let [music, effects] = preferences.strengths();
    let place = shelf.place.as_ref().filter(|_| {
        // at the page before the road there is no road
        sounds.mood.is_some_and(|mood| mood != Mood::Menu)
    });
    let wish = Wish {
        music,
        effects,
        still,
        held: held
            .into_iter()
            .filter_map(|(cue, gain, at)| {
                let take = takes(cue)?.first()?.clone();
                Some(Held {
                    cue,
                    gain: from_db(cue.sheet().loud - take.loud + gain),
                    take,
                    pan: side(&view, at),
                })
            })
            .collect(),
        place: place
            .and_then(|(_, file)| reel(file))
            .map(|reel| (reel, from_db(scene::AIR))),
        score: Some(sounds.score.clone()),
        mood: sounds.mood,
    };
    sounds.desk.send(&mut shots, wish);
    sounds.shelf = Some(shelf);
}

/// For whoever has nothing but commands at hand.
pub(crate) fn play(commands: &mut Commands, cue: Cue) {
    commands.queue(move |world: &mut World| {
        if let Some(mut sounds) = world.get_resource_mut::<Sounds>() {
            sounds.play(cue);
        }
    });
}

pub(crate) fn reset_run(world: &mut World) {
    if let Some(mut sounds) = world.get_resource_mut::<Sounds>() {
        sounds.asked.clear();
        sounds.later.clear();
        sounds.desk.hush();
    }
    battle::reset_run(world);
    pages::reset_run(world);
}

/// Keeps what the game sounds like, without any device. It has to be there before the game is finished building.
#[derive(Resource, Default)]
pub struct AudioRecorder {
    /// Set while something is to be kept.
    pub running: bool,
    /// At 44.1 kHz.
    pub mix: Vec<[f32; 2]>,
    record: Record,
    /// Part of a frame that is still to be played.
    rest: f64,
}

impl AudioRecorder {
    pub const RATE: u32 = RATE;

    /// Every bus for itself, with its name.
    pub fn buses(&self) -> impl Iterator<Item = (&'static str, &[[f32; 2]])> {
        Bus::NAMES
            .into_iter()
            .zip(self.record.buses.iter().map(Vec::as_slice))
    }

    /// What began, and how many seconds after the first.
    pub fn cues(&self) -> impl Iterator<Item = (f32, &'static str)> {
        let first = self.record.cues.first().map_or(0, |(frame, _)| *frame);
        self.record.cues.iter().map(move |(frame, cue)| {
            let seconds = (frame - first) as f32 / RATE as f32;
            (seconds, cue.sheet().file)
        })
    }
}

fn keep_record(
    sounds: Res<Sounds>,
    real: Res<Time<Real>>,
    recorder: Option<ResMut<AudioRecorder>>,
) {
    let Some(mut recorder) = recorder else {
        return;
    };
    let recorder = &mut *recorder;
    recorder.rest += real.delta_secs_f64() * f64::from(RATE);
    let mut part = vec![[0.0; 2]; recorder.rest as usize];
    recorder.rest -= part.len() as f64;
    let record = recorder.running.then_some(&mut recorder.record);
    sounds.desk.render(&mut part, record);
    if recorder.running {
        recorder.mix.append(&mut part);
    }
}

#[cfg(test)]
mod tests;
