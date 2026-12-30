//! Numbers over the one who was hit. What falls on somebody within a moment is added up, so that a
//! volley is one number that can be read and not ten that cannot.
use super::{Fx, Mote, Shape};
use crate::game::stage::{RIGHT, UP};
use bevy::prelude::*;

/// Blows this close together are one number.
const GATHERS: f32 = 0.13;
/// More figures than this at once are a snowstorm; the small blows go without.
const CROWD: usize = 40;
/// From one figure to the next, as a share of their height.
const STEP: f32 = 0.52;
const GOLD: Vec3 = Vec3::new(1.0, 0.62, 0.08);

#[derive(Clone, Copy, Debug)]
pub(super) struct Toll {
    who: Entity,
    at: Vec3,
    amount: f32,
    colour: Vec3,
    great: bool,
    age: f32,
}

impl Fx {
    /// `amount` was taken from somebody whose head is at `at`.
    pub fn number(&mut self, who: Entity, at: Vec3, amount: f32, colour: Vec3, great: bool) {
        match self.tolls.iter_mut().find(|toll| toll.who == who) {
            Some(toll) => {
                toll.at = at;
                toll.amount += amount;
                if great || !toll.great {
                    toll.colour = colour;
                }
                toll.great |= great;
            }
            None => self.tolls.push(Toll {
                who,
                at,
                amount,
                colour,
                great,
                age: 0.0,
            }),
        }
    }

    pub(super) fn call_tolls(&mut self, dt: f32) {
        let mut tolls = std::mem::take(&mut self.tolls);
        let is_figure = |mote: &&Mote| mote.shape == Shape::Digit;
        let mut written = self.motes.iter().filter(is_figure).count();
        tolls.retain_mut(|toll| {
            toll.age += dt;
            let waits = toll.age < GATHERS;
            if !waits && (toll.great || written < CROWD) {
                self.write_number(toll);
                written += 3;
            }
            waits
        });
        self.tolls = tolls;
    }

    fn write_number(&mut self, toll: &Toll) {
        let value = toll.amount.round().max(1.0) as u32;
        let text = value.to_string();
        // a hundredfold blow is twice as large
        let weight = 1.0 + 0.5 * (value as f32).log10().max(0.0) * 0.5;
        let high = 0.17 * weight * if toll.great { 1.45 } else { 1.0 };
        let colour = if toll.great {
            GOLD
        } else {
            Vec3::ONE.lerp(toll.colour, 0.35)
        };
        let aside = self.between(-0.22, 0.22);
        let start = toll.at + RIGHT * aside;
        let half = (text.len() as f32 - 1.0) * 0.5;
        let rise = if toll.great { 1.5 } else { 1.9 };
        for (i, figure) in text.bytes().enumerate() {
            let offset = (i as f32 - half) * high * 2.0 * STEP;
            self.add(
                Mote::new(Shape::Digit, start + RIGHT * offset, high)
                    .colour(colour)
                    .cover(1.0)
                    .how([f32::from(figure - b'0'), 0.0, 0.0, 0.0])
                    .going(UP * rise, 3.2)
                    .life(if toll.great { 0.95 } else { 0.62 })
                    .fade(0.0, 0.35)
                    .front(4.0),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::image::{CompressedImageFormats, ImageType};

    #[test]
    fn a_volley_becomes_one_number() {
        let mut fx = Fx::default();
        let who = Entity::from_raw_u32(7).unwrap();
        fx.number(who, Vec3::ZERO, 40.4, Vec3::ONE, false);
        fx.call_tolls(0.05);
        fx.number(who, Vec3::ZERO, 60.2, Vec3::ONE, true);
        assert!(fx.motes.is_empty(), "it is still being added up");
        fx.call_tolls(0.1);
        let figures: Vec<f32> = fx.motes.iter().map(|mote| mote.how.x).collect();
        assert_eq!(figures, [1.0, 0.0, 1.0]);
        assert!(fx.tolls.is_empty());
        assert!(fx.motes[0].at.dot(RIGHT) < fx.motes[2].at.dot(RIGHT));
    }

    #[test]
    fn a_great_blow_is_read_even_in_a_storm_of_small_ones() {
        let mut fx = Fx::default();
        for i in 0..200 {
            let who = Entity::from_raw_u32(i + 1).unwrap();
            fx.number(who, Vec3::ZERO, 111.0, Vec3::ONE, false);
        }
        let who = Entity::from_raw_u32(999).unwrap();
        fx.number(who, Vec3::ZERO, 9_000.0, Vec3::ONE, true);
        fx.call_tolls(1.0);
        assert!(fx.motes.len() < CROWD + 8, "{}", fx.motes.len());
        assert_eq!(fx.motes.last().unwrap().colour, GOLD);
    }

    #[test]
    fn every_figure_is_drawn_on_the_sheet() {
        let bytes = std::fs::read("assets/fx/books.webp").unwrap();
        let sheet = Image::from_buffer(
            &bytes,
            ImageType::Extension("webp"),
            CompressedImageFormats::NONE,
            false,
            default(),
            default(),
        )
        .unwrap();
        let alpha = |x, y| sheet.get_color_at(x, y).unwrap().alpha();
        for figure in 0..10 {
            let ink = (0..64 * 64)
                .filter(|i| alpha(1024 + figure * 64 + i % 64, 2048 + i / 64) > 0.5)
                .count();
            assert!(ink > 300, "{figure} has {ink} points");
        }
    }
}
