//! The music. One tempo and one key for everything, cut into sections that may follow each other in any order: what is played
//! changes on the bar, and nothing has to stop for it.
use std::sync::Arc;

use super::{
    clip::{Reel, Spool},
    desk::{Ramp, from_db},
};

/// Frames of a bar: four beats at 112.5 a minute.
pub const BAR: u64 = 94_080;
/// Bars of a section. What its file holds beyond them is the sound that dies away below the next one.
pub const SECTION: u64 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood {
    Menu,
    Calm,
    Fight,
    Boss,
    Victory,
    Defeat,
}

impl Mood {
    pub const ALL: [Self; 6] = [
        Self::Menu,
        Self::Calm,
        Self::Fight,
        Self::Boss,
        Self::Victory,
        Self::Defeat,
    ];

    /// The files of its sections, without their number, and how many there are.
    pub const fn files(self) -> (&'static str, usize) {
        match self {
            Self::Menu => ("music/menu", 3),
            Self::Calm => ("music/calm", 3),
            Self::Fight => ("music/fight", 4),
            Self::Boss => ("music/boss", 3),
            Self::Victory => ("music/victory", 1),
            Self::Defeat => ("music/defeat", 1),
        }
    }

    /// Decibels against the loudness at which all music is stored (-20 LUFS).
    const fn level(self) -> f32 {
        match self {
            Self::Menu => -3.0,
            Self::Calm => -6.0,
            Self::Fight => -3.0,
            Self::Boss => -1.5,
            Self::Victory | Self::Defeat => -1.0,
        }
    }

    /// Played once, and at once.
    const fn ends(self) -> bool {
        matches!(self, Self::Victory | Self::Defeat)
    }
}

/// All sections, by mood.
#[derive(Default)]
pub struct Score(pub [Vec<Reel>; Mood::ALL.len()]);

#[derive(Default)]
pub struct Conductor {
    score: Option<Arc<Score>>,
    wish: Option<Mood>,
    mood: Option<Mood>,
    voices: Vec<(Spool, Ramp)>,
    /// Frames since the section began.
    clock: u64,
    /// The section that comes next, for each mood.
    turns: [usize; Mood::ALL.len()],
}

impl Conductor {
    pub fn follow(&mut self, score: Option<&Arc<Score>>, wish: Option<Mood>) {
        // more of it may have arrived
        let same = matches!((&self.score, score), (Some(a), Some(b)) if Arc::ptr_eq(a, b));
        if !same {
            self.score = score.cloned();
        }
        self.wish = wish;
    }

    #[cfg(test)]
    pub fn mood(&self) -> Option<Mood> {
        self.mood
    }

    /// Whether the wish can be fulfilled now: its music is there, and a bar begins.
    fn may_change(&self) -> bool {
        let there = |mood: Mood| {
            let score = self.score.as_ref();
            score.is_some_and(|score| !score.0[mood as usize].is_empty())
        };
        if !self.wish.is_none_or(there) {
            return false;
        }
        match (self.mood, self.wish) {
            (None, _) => true,
            (_, Some(wish)) if wish.ends() => self.clock.is_multiple_of(BAR / 4),
            (Some(mood), _) => mood.ends() || self.clock.is_multiple_of(BAR),
        }
    }

    fn begin(&mut self, mood: Mood) {
        self.clock = 0;
        let Some(sections) = self.score.as_ref().map(|score| &score.0[mood as usize]) else {
            return;
        };
        let turn = &mut self.turns[mood as usize];
        let section = &sections[*turn % sections.len()];
        *turn += 1;
        let mut gain = Ramp::default();
        gain.to(from_db(mood.level()), 0.004);
        self.voices.push((section.play(), gain));
    }

    pub fn play(&mut self, out: &mut [[f32; 2]]) {
        for frame in out {
            if self.wish != self.mood && self.may_change() {
                for (_, gain) in &mut self.voices {
                    gain.to(0.0, if self.wish.is_none() { 1.5 } else { 0.7 });
                }
                self.mood = self.wish;
                if let Some(mood) = self.mood {
                    self.begin(mood);
                }
            } else if let Some(mood) = self.mood
                && !mood.ends()
                && self.clock == BAR * SECTION
            {
                self.begin(mood);
            }
            self.clock += 1;
            self.voices.retain_mut(|(spool, gain)| {
                let Some(y) = spool.next() else {
                    return false;
                };
                let g = gain.next();
                frame[0] += y[0] * g;
                frame[1] += y[1] * g;
                !gain.silent()
            });
        }
    }
}
