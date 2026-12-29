//! Loudness as the ear weighs it (ITU-R BS.1770), in LUFS.
use super::desk::RATE;

/// Two filters: the head in the sound, and the deaf ear for the lowest notes. Good for 44.1 kHz only.
struct Ear {
    head: [f64; 4],
    deaf: [f64; 4],
}

impl Ear {
    fn weigh(&mut self, x: f64) -> f64 {
        fn step(s: &mut [f64; 4], x: f64, b: [f64; 3], a: [f64; 2]) -> f64 {
            let y = b[0] * x + b[1] * s[0] + b[2] * s[1] - a[0] * s[2] - a[1] * s[3];
            *s = [x, s[0], y, s[2]];
            y
        }
        let y = step(
            &mut self.head,
            x,
            [1.530_909_59, -2.651_169_03, 1.169_166_86],
            [-1.663_637_94, 0.712_595_43],
        );
        step(
            &mut self.deaf,
            y,
            [1.0, -2.0, 1.0],
            [-1.989_169_67, 0.989_194_16],
        )
    }
}

const HOP: usize = RATE as usize / 100;

fn lufs(power: f64) -> f32 {
    (-0.691 + 10.0 * (power + 1e-12).log10()) as f32
}

/// The power of every hundredth of a second.
fn hops(sound: &[f32]) -> Vec<f64> {
    let mut ear = Ear {
        head: [0.0; 4],
        deaf: [0.0; 4],
    };
    sound
        .chunks(HOP)
        .map(|hop| {
            hop.iter()
                .map(|y| ear.weigh(f64::from(*y)).powi(2))
                .sum::<f64>()
                / HOP as f64
        })
        .collect()
}

/// The loudest four tenths of a second.
pub fn loudest(sound: &[f32]) -> f32 {
    let hops = hops(sound);
    let mut most = 0.0f64;
    let mut window = 0.0;
    for (i, hop) in hops.iter().enumerate() {
        window += hop;
        if i >= 40 {
            window -= hops[i - 40];
        }
        most = most.max(window);
    }
    lufs(most / 40.0)
}

/// All of it, evenly.
pub fn whole(sound: &[f32]) -> f32 {
    let hops = hops(sound);
    lufs(hops.iter().sum::<f64>() / hops.len().max(1) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hertz: f32, seconds: f32, peak: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize)
            .map(|i| (std::f32::consts::TAU * hertz * i as f32 / RATE as f32).sin() * peak)
            .collect()
    }

    #[test]
    fn a_full_tone_of_1_khz_is_three_lufs_below_zero() {
        // the calibration of BS.1770: 997 Hz at full scale in one channel reads -3.01
        assert!((loudest(&tone(997.0, 1.0, 1.0)) + 3.01).abs() < 0.05);
        assert!((whole(&tone(997.0, 2.0, 0.1)) + 23.01).abs() < 0.1);
    }

    #[test]
    fn a_short_sound_counts_less_and_a_low_one_too() {
        let long = loudest(&tone(1000.0, 1.0, 0.5));
        assert!((loudest(&tone(1000.0, 0.1, 0.5)) - (long - 6.02)).abs() < 0.2);
        assert!(loudest(&tone(40.0, 1.0, 0.5)) < long - 4.0);
    }
}
