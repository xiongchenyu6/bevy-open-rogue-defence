//! The mixing desk. One source that never ends is played by Bevy; everything that is heard is mixed in here.
//!
//! The game puts what it wants into the [`Inbox`]; the device asks for samples and the [`Mixer`] makes them, a block at a
//! time. When no device asks, nothing is kept: after a pause nothing old is played.
use std::{
    num::NonZero,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use bevy::{
    audio::{ChannelCount, Decodable, Sample, SampleRate, Source},
    prelude::*,
};

use super::{
    clip::{Pcm, Reel, Spool, Take},
    cues::{BUSES, Bus, Cue, Mark},
    score::{Conductor, Mood, Score},
};

pub const RATE: u32 = 44_100;
/// Frames that are mixed at once.
const BLOCK: usize = 256;
/// Voices at the same time, over all cues.
pub const VOICES: usize = 40;
/// The loudest sample that leaves the desk, about -2 dB, so that what lies between the samples stays below -1 dB.
const CEILING: f32 = 0.79;
/// Frames by which the limiter sees a peak before it is heard.
const AHEAD: usize = 128;

/// Seconds as frames.
pub fn frames(seconds: f32) -> u64 {
    (f64::from(seconds.max(0.0)) * f64::from(RATE)) as u64
}

pub fn from_db(level: f32) -> f32 {
    10f32.powf(level / 20.0)
}

/// Moves from one strength to another without a click.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ramp {
    now: f32,
    goal: f32,
    step: f32,
}

impl Ramp {
    pub fn to(&mut self, goal: f32, seconds: f32) {
        if goal != self.goal {
            self.goal = goal;
            self.step = (goal - self.now) / (seconds * RATE as f32).max(1.0);
        }
    }

    pub fn next(&mut self) -> f32 {
        let left = self.goal - self.now;
        if left.abs() <= self.step.abs() {
            self.now = self.goal;
        } else {
            self.now += self.step;
        }
        self.now
    }

    pub fn silent(&self) -> bool {
        self.now == 0.0 && self.goal == 0.0
    }
}

/// One sound that is to be heard once.
#[derive(Clone)]
pub struct Shot {
    pub cue: Cue,
    pub take: Take,
    pub gain: f32,
    /// -1 is the left edge of the picture, 1 the right.
    pub pan: f32,
    pub speed: f32,
    /// Seconds of it that are left out, for a blow that comes quicker than its sound.
    pub skip: f32,
}

/// A sound that goes on for as long as it is wished for.
#[derive(Clone)]
pub struct Held {
    pub cue: Cue,
    pub take: Take,
    pub gain: f32,
    pub pan: f32,
}

/// What is to be heard from now on, until the next word.
#[derive(Clone, Default)]
pub struct Wish {
    pub music: f32,
    pub effects: f32,
    /// The battle rests: a page lies over it.
    pub still: bool,
    pub held: Vec<Held>,
    /// The air of the place, and how strong it is.
    pub place: Option<(Reel, f32)>,
    pub score: Option<Arc<Score>>,
    pub mood: Option<Mood>,
}

/// What was heard, for whoever writes it down: every bus for itself, and the frame at which each cue began.
#[derive(Default)]
pub struct Record {
    pub buses: [Vec<[f32; 2]>; BUSES],
    pub cues: Vec<(u64, Cue)>,
}

#[derive(Default)]
struct Inbox {
    shots: Vec<Shot>,
    wish: Option<Wish>,
}

#[derive(Asset, TypePath, Resource, Clone, Default)]
pub struct Desk(Arc<Shared>);

#[derive(Default)]
struct Shared {
    inbox: Mutex<Inbox>,
    mixer: Mutex<Mixer>,
    rendered: AtomicU64,
    asleep: AtomicBool,
}

/// A panic elsewhere must not silence the game.
fn open<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Desk {
    pub fn send(&self, shots: &mut Vec<Shot>, wish: Wish) {
        let mut inbox = open(&self.0.inbox);
        inbox.shots.append(shots);
        inbox.wish = Some(wish);
    }

    /// Frames that somebody has asked for so far.
    pub fn rendered(&self) -> u64 {
        self.0.rendered.load(Ordering::Relaxed)
    }

    /// The game lies behind other apps: it is silent, and goes on where it was.
    pub fn sleep(&self, asleep: bool) {
        self.0.asleep.store(asleep, Ordering::Relaxed);
    }

    /// Mixes what comes next.
    pub fn render(&self, out: &mut [[f32; 2]], record: Option<&mut Record>) {
        if self.0.asleep.load(Ordering::Relaxed) {
            out.fill([0.0; 2]);
            return;
        }
        let mut mixer = open(&self.0.mixer);
        {
            let mut inbox = open(&self.0.inbox);
            if let Some(wish) = inbox.wish.take() {
                mixer.wish = wish;
            }
            mixer.fresh.append(&mut inbox.shots);
        }
        mixer.render(out, record);
        self.0
            .rendered
            .fetch_add(out.len() as u64, Ordering::Relaxed);
    }

    /// The cues that are being heard, one entry for each voice that does not have to go.
    #[cfg(test)]
    pub fn heard(&self) -> Vec<Cue> {
        open(&self.0.mixer)
            .voices
            .iter()
            .filter(|voice| voice.gain.goal > 0.0)
            .map(|voice| voice.cue)
            .collect()
    }

    #[cfg(test)]
    pub fn mood(&self) -> Option<Mood> {
        open(&self.0.mixer).conductor.mood()
    }

    /// Nobody listened: what was sent is out of date.
    pub fn forget(&self) {
        open(&self.0.inbox).shots.clear();
    }

    /// The run is over, and all its noise with it.
    pub fn hush(&self) {
        self.forget();
        open(&self.0.mixer).hush = true;
    }
}

impl Decodable for Desk {
    type Decoder = Playing;

    fn decoder(&self) -> Playing {
        Playing {
            desk: self.clone(),
            block: [[0.0; 2]; BLOCK],
            at: BLOCK * 2,
        }
    }
}

/// The desk as the device sees it.
pub struct Playing {
    desk: Desk,
    block: [[f32; 2]; BLOCK],
    at: usize,
}

impl Iterator for Playing {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        if self.at == BLOCK * 2 {
            self.desk.render(&mut self.block, None);
            self.at = 0;
        }
        let sample = self.block[self.at / 2][self.at % 2];
        self.at += 1;
        Some(sample)
    }
}

impl Source for Playing {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        const { NonZero::new(2).unwrap() }
    }

    fn sample_rate(&self) -> SampleRate {
        const { NonZero::new(RATE).unwrap() }
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

struct Voice {
    cue: Cue,
    pcm: Pcm,
    /// Frames of the sound that lie behind.
    at: f64,
    speed: f64,
    gain: Ramp,
    sides: [f32; 2],
    /// Frames since it began.
    age: u64,
    /// It is held by the game and runs in a circle.
    held: bool,
}

/// Left and right for a place in the picture, at equal power.
fn sides(pan: f32) -> [f32; 2] {
    let angle = (pan.clamp(-1.0, 1.0) * 0.6 + 1.0) * std::f32::consts::FRAC_PI_4;
    [angle.cos(), angle.sin()]
}

impl Voice {
    /// The sound between its samples, along a curve through four of them.
    fn sample(&mut self) -> f32 {
        let whole = self.at as usize;
        let part = (self.at - whole as f64) as f32;
        let long = self.pcm.len();
        let of = |i: usize| -> f32 {
            let i = if self.held { i % long } else { i };
            self.pcm.get(i).map_or(0.0, |s| f32::from(*s))
        };
        let before = if whole > 0 {
            of(whole - 1)
        } else if self.held {
            of(long - 1)
        } else {
            0.0
        };
        let (a, b, c) = (of(whole), of(whole + 1), of(whole + 2));
        self.at += self.speed;
        if self.held && self.at >= long as f64 {
            self.at -= long as f64;
        }
        let bend = a - b;
        let y = a + 0.5
            * part
            * (b - before
                + part * (2.0 * before - 5.0 * a + 4.0 * b - c + part * (3.0 * bend + c - before)));
        y / 32768.0
    }

    fn over(&self) -> bool {
        (!self.held && self.at >= self.pcm.len() as f64) || self.gain.silent()
    }
}

/// How one bus stands back behind something more important.
#[derive(Clone, Copy)]
struct Duck {
    now: f32,
    /// Decibels at full depth.
    depth: f32,
}

impl Bus {
    /// Decibels by which a bus makes room for something important.
    const fn depth(self) -> f32 {
        match self {
            Bus::Music => -5.0,
            Bus::Crowd => -6.0,
            Bus::Skills => -4.0,
            Bus::Air => -9.0,
            Bus::Key | Bus::Pages => 0.0,
        }
    }
}

struct Mixer {
    fresh: Vec<Shot>,
    wish: Wish,
    voices: Vec<Voice>,
    /// The frame at which each cue was started last.
    last: [Option<u64>; Cue::COUNT],
    clock: u64,
    music: Ramp,
    effects: Ramp,
    ducks: [Duck; BUSES],
    /// 1 right after something important, falling to 0.
    alarm: f32,
    alarm_until: u64,
    /// How loud the battle is, over about a second.
    battle: f32,
    /// How loud crowd and skills are, over a few hundredths.
    crowd: f32,
    skills: f32,
    places: Vec<(Spool, Ramp)>,
    conductor: Conductor,
    /// The battle music under a page.
    under: Ramp,
    limiter: Limiter,
    hush: bool,
}

impl Default for Mixer {
    fn default() -> Self {
        Self {
            fresh: Vec::new(),
            wish: Wish::default(),
            voices: Vec::with_capacity(VOICES * 2),
            last: [None; Cue::COUNT],
            clock: 0,
            music: Ramp::default(),
            effects: Ramp::default(),
            ducks: Bus::ALL.map(|bus| Duck {
                now: 1.0,
                depth: bus.depth(),
            }),
            alarm: 0.0,
            alarm_until: 0,
            battle: 0.0,
            crowd: 0.0,
            skills: 0.0,
            places: Vec::new(),
            conductor: Conductor::default(),
            under: Ramp::default(),
            limiter: Limiter::default(),
            hush: false,
        }
    }
}

/// Seconds in which a voice that has to go fades.
const STEAL: f32 = 0.008;

impl Mixer {
    fn render(&mut self, out: &mut [[f32; 2]], mut record: Option<&mut Record>) {
        for block in out.chunks_mut(BLOCK) {
            self.obey(record.as_deref_mut());
            self.block(block, record.as_deref_mut());
        }
    }

    /// Takes over what the game has asked for since the last block.
    fn obey(&mut self, mut record: Option<&mut Record>) {
        if std::mem::take(&mut self.hush) {
            for voice in &mut self.voices {
                voice.gain.to(0.0, 0.2);
            }
        }
        for shot in std::mem::take(&mut self.fresh) {
            let cue = shot.cue;
            if self.start(shot)
                && let Some(record) = &mut record
            {
                record.cues.push((self.clock, cue));
            }
        }
        for voice in self.voices.iter_mut().filter(|voice| voice.held) {
            let wished = self.wish.held.iter().find(|held| held.cue == voice.cue);
            let goal = wished
                .filter(|_| !self.wish.still)
                .map_or(0.0, |held| held.gain);
            voice.gain.to(goal, if goal > 0.0 { 0.2 } else { 0.45 });
            if let Some(held) = wished {
                voice.sides = sides(held.pan);
            }
        }
        if !self.wish.still {
            for held in &self.wish.held {
                if held.take.pcm.is_empty()
                    || self.voices.iter().any(|v| v.held && v.cue == held.cue)
                {
                    continue;
                }
                let mut gain = Ramp::default();
                gain.to(held.gain, 0.2);
                self.voices.push(Voice {
                    cue: held.cue,
                    pcm: held.take.pcm.clone(),
                    at: 0.0,
                    speed: 1.0,
                    gain,
                    sides: sides(held.pan),
                    age: 0,
                    held: true,
                });
            }
        }
        let place = self.wish.place.as_ref();
        for (spool, gain) in &mut self.places {
            let wished = place.filter(|(wished, _)| spool.plays(wished));
            gain.to(wished.map_or(0.0, |(_, gain)| *gain), 1.5);
        }
        self.places.retain(|(_, gain)| !gain.silent());
        if let Some((reel, gain)) = place
            && !self.places.iter().any(|(spool, _)| spool.plays(reel))
        {
            let mut ramp = Ramp::default();
            ramp.to(*gain, 1.5);
            self.places.push((reel.play(), ramp));
        }
        self.conductor
            .follow(self.wish.score.as_ref(), self.wish.mood);
        self.under
            .to(if self.wish.still { from_db(-8.0) } else { 1.0 }, 0.6);
        self.music.to(self.wish.music, 0.03);
        self.effects.to(self.wish.effects, 0.03);
    }

    /// A cue is let in if it does not come too soon after itself. The oldest of its kind makes room.
    fn start(&mut self, shot: Shot) -> bool {
        let sheet = shot.cue.sheet();
        let last = self.last[shot.cue as usize];
        if shot.take.pcm.is_empty()
            || last.is_some_and(|last| self.clock - last < frames(sheet.gap))
        {
            return false;
        }
        let same =
            |voice: &&mut Voice| !voice.held && voice.cue == shot.cue && voice.gain.goal > 0.0;
        if self.voices.iter_mut().filter(same).count() >= sheet.most
            && let Some(oldest) = self
                .voices
                .iter_mut()
                .filter(same)
                .max_by_key(|voice| voice.age)
        {
            oldest.gain.to(0.0, STEAL);
        }
        if self.voices.len() >= VOICES {
            // what lies in the crowd goes first, then what is nearly over
            let Some(least) = self
                .voices
                .iter_mut()
                .filter(|voice| !voice.held && voice.gain.goal > 0.0)
                .max_by_key(|voice| (voice.cue.sheet().bus.expendable(), voice.age))
            else {
                return false;
            };
            if least.cue.sheet().bus.expendable() < sheet.bus.expendable() {
                return false;
            }
            least.gain.to(0.0, STEAL);
        }
        self.last[shot.cue as usize] = Some(self.clock);
        if sheet.mark == Some(Mark::Alarm) {
            self.alarm_until = self.alarm_until.max(self.clock + frames(0.32));
        }
        let mut gain = Ramp::default();
        gain.to(shot.gain, if shot.skip > 0.0 { 0.003 } else { 0.0 });
        self.voices.push(Voice {
            cue: shot.cue,
            pcm: shot.take.pcm,
            at: frames(shot.skip) as f64,
            speed: f64::from(shot.speed.clamp(0.25, 4.0)),
            gain,
            sides: sides(shot.pan),
            age: 0,
            held: false,
        });
        true
    }

    fn block(&mut self, out: &mut [[f32; 2]], record: Option<&mut Record>) {
        let long = out.len();
        let mut buses = [[[0.0f32; 2]; BLOCK]; BUSES];
        for voice in &mut self.voices {
            for frame in &mut buses[voice.cue.sheet().bus as usize][..long] {
                let y = voice.sample() * voice.gain.next();
                frame[0] += y * voice.sides[0];
                frame[1] += y * voice.sides[1];
            }
            voice.age += long as u64;
        }
        self.voices.retain(|voice| !voice.over());
        for (spool, gain) in &mut self.places {
            for frame in &mut buses[Bus::Air as usize][..long] {
                let g = gain.next();
                let y = spool.next_in_circle();
                frame[0] += y[0] * g;
                frame[1] += y[1] * g;
            }
        }
        self.conductor.play(&mut buses[Bus::Music as usize][..long]);
        self.blend(&mut buses, out);
        self.clock += long as u64;
        if let Some(record) = record {
            for (stem, bus) in record.buses.iter_mut().zip(&buses) {
                stem.extend_from_slice(&bus[..long]);
            }
        }
    }

    /// Weighs the buses against each other and adds them up.
    fn blend(&mut self, buses: &mut [[[f32; 2]; BLOCK]; BUSES], out: &mut [[f32; 2]]) {
        let long = out.len();
        let seconds = long as f32 / RATE as f32;
        let power = |bus: Bus, buses: &[[[f32; 2]; BLOCK]; BUSES]| -> f32 {
            let sum: f32 = buses[bus as usize][..long]
                .iter()
                .map(|[l, r]| l * l + r * r)
                .sum();
            sum / long as f32
        };
        let crowd = power(Bus::Crowd, buses);
        let skills = power(Bus::Skills, buses);
        let battle = crowd + skills + power(Bus::Key, buses);
        let follow = |now: &mut f32, goal: f32, up: f32, down: f32| {
            let time = if goal > *now { up } else { down };
            *now += (goal - *now) * (1.0 - (-seconds / time).exp());
        };
        follow(&mut self.crowd, crowd, 0.03, 0.25);
        follow(&mut self.skills, skills, 0.03, 0.25);
        follow(&mut self.battle, battle, 0.4, 1.8);
        let alarm = if self.clock < self.alarm_until {
            1.0
        } else {
            0.0
        };
        follow(&mut self.alarm, alarm, 0.012, 0.35);

        // the air goes down behind a loud battle
        let loud = ((10.0 * (self.battle + 1e-9).log10() + 42.0) / 18.0).clamp(0.0, 1.0);
        let mut gains = [[1.0f32; 2]; BUSES];
        for bus in Bus::ALL {
            let duck = &mut self.ducks[bus as usize];
            let mut goal = from_db(duck.depth * self.alarm);
            match bus {
                Bus::Crowd => goal *= press(self.crowd, -27.0, 3.0),
                Bus::Skills => goal *= press(self.skills, -22.0, 2.0),
                Bus::Air => goal *= from_db(-9.0 * loud),
                _ => {}
            }
            gains[bus as usize] = [duck.now, goal];
            duck.now = goal;
        }
        for i in 0..long {
            let t = (i + 1) as f32 / long as f32;
            let music = self.music.next() * self.under.next();
            let effects = self.effects.next();
            let mut sum = [0.0f32; 2];
            for bus in Bus::ALL {
                let [from, to] = gains[bus as usize];
                let channel = if bus == Bus::Music { music } else { effects };
                let gain = (from + (to - from) * t) * channel;
                let frame = &mut buses[bus as usize][i];
                for side in 0..2 {
                    frame[side] *= gain;
                    sum[side] += frame[side];
                }
            }
            out[i] = self.limiter.next(sum);
        }
    }
}

/// The more there is at once, the quieter each: what comes over `limit` decibels grows by one part in `parts` only.
fn press(power: f32, limit: f32, parts: f32) -> f32 {
    let over = power / from_db(limit).powi(2);
    over.max(1.0).powf((1.0 / parts - 1.0) / 2.0)
}

/// Turns everything down for as long as a peak would go over the edge, and begins shortly before it.
struct Limiter {
    line: [[f32; 2]; AHEAD],
    at: usize,
    /// The strongest peak that is still on its way, with the frames until it is out.
    peaks: std::collections::VecDeque<(f32, u64)>,
    clock: u64,
    gain: f32,
}

impl Default for Limiter {
    fn default() -> Self {
        Self {
            line: [[0.0; 2]; AHEAD],
            at: 0,
            peaks: std::collections::VecDeque::with_capacity(AHEAD + 1),
            clock: 0,
            gain: 1.0,
        }
    }
}

impl Limiter {
    fn next(&mut self, frame: [f32; 2]) -> [f32; 2] {
        let peak = frame[0].abs().max(frame[1].abs());
        while self.peaks.back().is_some_and(|(other, _)| *other <= peak) {
            self.peaks.pop_back();
        }
        self.peaks.push_back((peak, self.clock + AHEAD as u64));
        while self
            .peaks
            .front()
            .is_some_and(|(_, until)| *until < self.clock)
        {
            self.peaks.pop_front();
        }
        self.clock += 1;
        let highest = self.peaks.front().map_or(0.0, |(peak, _)| *peak);
        let goal = if highest > CEILING {
            CEILING / highest
        } else {
            1.0
        };
        if goal < self.gain {
            // it is down before the peak leaves the line
            self.gain += (goal - self.gain) * 0.06;
        } else {
            self.gain += (goal - self.gain) * 0.0004;
        }
        let late = std::mem::replace(&mut self.line[self.at], frame);
        self.at = (self.at + 1) % AHEAD;
        late.map(|y| (y * self.gain).clamp(-CEILING, CEILING))
    }
}
