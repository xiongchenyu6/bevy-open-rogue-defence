//! Sound files in memory. What is short is unpacked at once, with all its takes; what is long is unpacked while it plays.
use std::{
    io::{Error, ErrorKind},
    sync::Arc,
};

use bevy::{
    asset::{AssetLoader, LoadContext, io::Reader},
    audio::{Decodable, Source},
    prelude::*,
};

use super::{cues::Cue, desk::RATE, meter};

/// Samples of one channel at [`RATE`].
pub type Pcm = Arc<[i16]>;

/// One recording of a sound.
#[derive(Clone, Default)]
pub struct Take {
    pub pcm: Pcm,
    /// LUFS.
    pub loud: f32,
    /// Seconds from its start until it comes to its full strength: there the blade hits.
    pub lead: f32,
}

impl Take {
    pub fn of(sound: &[f32], round: bool) -> Self {
        const HOP: usize = RATE as usize / 200;
        let strengths: Vec<f32> = sound
            .chunks(HOP)
            .map(|hop| hop.iter().map(|y| y * y).sum())
            .collect();
        let most = strengths.iter().copied().fold(0.0, f32::max);
        // 6 dB below its strongest moment: a low sound swings about there for a while
        let strikes = strengths.iter().position(|hop| *hop >= most * 0.25);
        Self {
            loud: if round {
                meter::whole(sound)
            } else {
                meter::loudest(sound)
            },
            lead: strikes.unwrap_or(0) as f32 / 200.0,
            pcm: sound
                .iter()
                .map(|y| (y.clamp(-1.0, 1.0) * 32767.0) as i16)
                .collect(),
        }
    }
}

#[derive(Asset, TypePath)]
pub enum Clip {
    /// The takes of a cue.
    Takes(Arc<[Take]>),
    /// Music, or the air of a place, in stereo.
    Reel(Reel),
}

/// A long recording, still packed.
#[derive(Clone)]
pub struct Reel {
    file: AudioSource,
    frames: u64,
}

impl Reel {
    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.file.bytes, &other.file.bytes)
    }

    pub fn play(&self) -> Spool {
        Spool {
            unpack: self.file.decoder(),
            reel: self.clone(),
            at: 0,
        }
    }
}

/// A long recording that is being played.
pub struct Spool {
    unpack: <AudioSource as Decodable>::Decoder,
    reel: Reel,
    at: u64,
}

impl Spool {
    pub fn plays(&self, reel: &Reel) -> bool {
        self.reel.same(reel)
    }

    pub fn next(&mut self) -> Option<[f32; 2]> {
        if self.at == self.reel.frames {
            return None;
        }
        self.at += 1;
        Some([
            self.unpack.next().unwrap_or(0.0),
            self.unpack.next().unwrap_or(0.0),
        ])
    }

    /// The end leads into the beginning.
    pub fn next_in_circle(&mut self) -> [f32; 2] {
        if self.at == self.reel.frames {
            *self = self.reel.play();
        }
        self.next().unwrap_or_default()
    }
}

#[derive(Default, TypePath)]
pub struct ClipLoader;

impl AssetLoader for ClipLoader {
    type Asset = Clip;
    type Settings = ();
    type Error = Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        context: &mut LoadContext<'_>,
    ) -> Result<Clip, Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        unpack(&context.path().to_string(), bytes)
    }

    fn extensions(&self) -> &[&str] {
        &["ogg"]
    }
}

/// How many frames an Ogg file says it has: a decoder may give more than that.
fn frames_of(bytes: &[u8]) -> Option<u64> {
    let page = bytes.windows(4).rposition(|four| four == b"OggS")?;
    let count = bytes.get(page + 6..page + 14)?;
    Some(u64::from_le_bytes(count.try_into().ok()?))
}

/// Reads a file of `assets/audio`. How many takes it holds stands in the table of cues.
pub fn unpack(path: &str, bytes: Vec<u8>) -> Result<Clip, Error> {
    let wrong = |what: &str| Error::new(ErrorKind::InvalidData, format!("{path} {what}"));
    // Bevy's decoder panics at anything else, and a broken download must not end the game
    if !bytes.starts_with(b"OggS") || bytes.get(28..35) != Some(b"\x01vorbis") {
        return Err(wrong("is no Ogg Vorbis file"));
    }
    let frames = frames_of(&bytes).ok_or_else(|| wrong("has no last page"))?;
    let file = AudioSource {
        bytes: bytes.into(),
    };
    let sound = file.decoder();
    if sound.sample_rate().get() != RATE {
        return Err(wrong("is not at 44.1 kHz"));
    }
    let Some(cue) = Cue::of_path(path) else {
        return if sound.channels().get() == 2 {
            Ok(Clip::Reel(Reel { file, frames }))
        } else {
            Err(wrong("is long and not in stereo"))
        };
    };
    if sound.channels().get() != 1 {
        return Err(wrong("is an effect and not mono"));
    }
    let samples: Vec<f32> = sound.take(frames as usize).collect();
    let sheet = cue.sheet();
    let slot = samples.len() / sheet.takes;
    if slot == 0 {
        return Err(wrong("is empty"));
    }
    let takes = samples
        .chunks_exact(slot)
        .take(sheet.takes)
        .map(|take| {
            let end = if sheet.round() {
                slot
            } else {
                take.iter()
                    .rposition(|y| y.abs() > 2e-4)
                    .map_or(1, |last| last + 1)
            };
            Take::of(&take[..end], sheet.round())
        })
        .collect();
    Ok(Clip::Takes(takes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_file_is_an_error_and_not_the_end_of_the_game() {
        for bytes in [
            &b""[..],
            b"RIFF",
            b"OggS and then nothing that makes sense at all",
        ] {
            let error = unpack("audio/hits/crit.ogg", bytes.to_vec()).err().unwrap();
            assert!(error.to_string().contains("audio/hits/crit.ogg"), "{error}");
        }
    }

    #[test]
    fn a_take_knows_when_it_strikes() {
        let mut sound = vec![0.01; RATE as usize / 2];
        sound[11_025..11_200].fill(0.6);
        assert!((Take::of(&sound, false).lead - 0.25).abs() < 0.01);
    }
}
