//! Numbers over those who are hit. What one of them takes in a row is added up into one number that
//! counts over his head and leaves when he is let alone. Only the heaviest have one: the numbers of
//! a whole horde would hide the horde.
use super::{Fx, Mote, Shape};
use crate::game::stage::{RIGHT, UP};
use bevy::prelude::*;

/// A number is not written before this, so that a volley begins with its sum.
const GATHERS: f32 = 0.13;
/// It leaves after so long without a blow, and after it has counted for so long.
const PATIENCE: f32 = 0.4;
const COUNTS: f32 = 1.2;
/// Seconds in which it rises and fades.
const LEAVES: f32 = 0.45;
/// More of them at once are a snowstorm.
const CROWD: usize = 7;
/// Beside the heaviest number of the last moments one of less than this part of it says nothing.
const WORTH: f32 = 0.08;
/// So much of the heaviest is forgotten in a second.
const FORGETS: f32 = 0.5;
const GOLD: Vec3 = Vec3::new(1.0, 0.62, 0.08);
/// What `tools/fx/books.py` has drawn, in its order, and the width of each as a share of its height.
const FIGURES: [(char, f32); 13] = [
    ('0', 0.52),
    ('1', 0.52),
    ('2', 0.52),
    ('3', 0.52),
    ('4', 0.52),
    ('5', 0.52),
    ('6', 0.52),
    ('7', 0.52),
    ('8', 0.52),
    ('9', 0.52),
    ('.', 0.30),
    ('k', 0.56),
    ('m', 0.82),
];

/// Who is hit, as far as his number is concerned.
#[derive(Clone, Copy, Debug)]
pub struct Struck {
    pub who: Entity,
    /// Over his head.
    pub at: Vec3,
    pub colour: Vec3,
    /// A blow with luck.
    pub great: bool,
    /// He always has a number.
    pub lord: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Toll {
    by: Struck,
    amount: f32,
    age: f32,
    /// Seconds since the last blow.
    quiet: f32,
    /// How far above his head it is written, once it is.
    lift: Option<f32>,
    /// Seconds since it began to leave.
    leaving: Option<f32>,
}

/// At most four characters.
fn short(amount: f32) -> String {
    let whole = amount.round().max(1.0) as u32;
    match whole {
        0..10_000 => whole.to_string(),
        10_000..1_000_000 => format!("{}k", whole / 1_000),
        1_000_000..10_000_000 => format!("{}.{}m", whole / 1_000_000, whole / 100_000 % 10),
        _ => format!("{}m", whole / 1_000_000),
    }
}

impl Toll {
    /// Half its width and height, in metres.
    fn size(&self, scale: f32) -> Vec2 {
        // a hundredfold blow is half as large again
        let weight = 1.0 + 0.22 * self.amount.max(1.0).log10();
        let high = 0.15 * scale * weight * if self.by.great { 1.35 } else { 1.0 };
        let wide: f32 = short(self.amount).chars().map(width).sum();
        Vec2::new(wide * high, high)
    }

    /// Its middle on the painting.
    fn place(&self) -> Vec2 {
        let lift = self.lift.unwrap_or(0.0);
        Vec2::new(self.by.at.dot(RIGHT), self.by.at.dot(UP) + lift)
    }
}

fn width(figure: char) -> f32 {
    FIGURES
        .iter()
        .find(|(known, _)| *known == figure)
        .map_or(0.0, |(_, width)| *width)
}

impl Fx {
    /// `amount` was taken from somebody.
    pub fn number(&mut self, amount: f32, by: Struck) {
        let counting = |toll: &&mut Toll| toll.by.who == by.who && toll.leaving.is_none();
        match self.tolls.iter_mut().find(counting) {
            Some(toll) => {
                toll.amount += amount;
                toll.quiet = 0.0;
                toll.by = Struck {
                    great: toll.by.great || by.great,
                    colour: if by.great || !toll.by.great {
                        by.colour
                    } else {
                        toll.by.colour
                    },
                    ..by
                };
            }
            None => self.tolls.push(Toll {
                by,
                amount,
                age: 0.0,
                quiet: 0.0,
                lift: None,
                leaving: None,
            }),
        }
    }

    /// `scale` makes them larger where the picture is small.
    pub(super) fn call_tolls(&mut self, dt: f32, scale: f32) {
        self.heaviest *= (-FORGETS * dt).exp();
        let mut tolls = std::mem::take(&mut self.tolls);
        tolls.retain_mut(|toll| {
            toll.age += dt;
            toll.quiet += dt;
            if let Some(since) = &mut toll.leaving {
                *since += dt;
                return *since < LEAVES;
            }
            if toll.lift.is_some() && (toll.quiet > PATIENCE || toll.age > COUNTS) {
                toll.leaving = Some(0.0);
            }
            // whoever got no number while he was hit needs none afterwards
            toll.lift.is_some() || toll.quiet <= GATHERS * 1.5
        });
        // the lords first, then whoever took most
        tolls.sort_by(|a, b| {
            let rank = |toll: &Toll| (toll.by.lord, toll.amount);
            let ((a_lord, a), (b_lord, b)) = (rank(a), rank(b));
            b_lord.cmp(&a_lord).then(b.total_cmp(&a))
        });
        let written = |toll: &Toll| toll.lift.is_some() && toll.leaving.is_none();
        let mut count = tolls.iter().filter(|toll| written(toll)).count();
        for i in 0..tolls.len() {
            let toll = tolls[i];
            if toll.lift.is_some() || toll.age < GATHERS {
                continue;
            }
            self.heaviest = self.heaviest.max(toll.amount);
            if !toll.by.lord && (count >= CROWD || toll.amount < self.heaviest * WORTH) {
                continue;
            }
            count += 1;
            tolls[i].lift = Some(0.0);
            // not on top of another one, nor so close beside it that the two are read as one
            let own = toll.size(scale);
            for _ in 0..CROWD {
                let place = tolls[i].place();
                let under = tolls.iter().enumerate().find(|(other, toll)| {
                    let near = (toll.place() - place).abs();
                    let room = toll.size(scale) + own;
                    *other != i && written(toll) && near.x < room.x + own.y && near.y < room.y
                });
                let Some((_, under)) = under else {
                    break;
                };
                let above = under.place().y + under.size(scale).y + own.y + 0.01;
                tolls[i].lift = tolls[i].lift.map(|lift| lift + above - place.y);
            }
        }
        for toll in tolls.iter().filter(|toll| toll.lift.is_some()) {
            self.write_number(toll, scale);
        }
        self.tolls = tolls;
    }

    fn write_number(&mut self, toll: &Toll, scale: f32) {
        let gone = toll.leaving.map_or(0.0, |since| since / LEAVES);
        // it jumps when it comes and with every blow
        let jump = 0.30 * (-(toll.age - GATHERS) * 14.0).exp() + 0.18 * (-toll.quiet * 16.0).exp();
        let size = toll.size(scale) * (1.0 + jump);
        let rise = 0.9 * scale * (1.0 - (1.0 - gone) * (1.0 - gone));
        let middle = toll.by.at + UP * (toll.lift.unwrap_or(0.0) + rise);
        let colour = if toll.by.great {
            GOLD
        } else {
            Vec3::ONE.lerp(toll.by.colour, 0.35)
        };
        let mut aside = -size.x;
        for figure in short(toll.amount).chars() {
            let half = width(figure) * size.y;
            let which = FIGURES.iter().position(|(known, _)| *known == figure);
            self.show(
                Mote::new(Shape::Digit, middle + RIGHT * (aside + half), size.y)
                    .colour(colour)
                    .cover(1.0)
                    .alpha(1.0 - gone * gone)
                    .how([which.unwrap_or(0) as f32, 0.0, 0.0, 0.0])
                    .front(4.0),
            );
            aside += half * 2.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::image::{CompressedImageFormats, ImageType};

    fn struck(who: u32, great: bool) -> Struck {
        Struck {
            who: Entity::from_raw_u32(who).unwrap(),
            at: RIGHT * who as f32 * 3.0,
            colour: Vec3::ONE,
            great,
            lord: false,
        }
    }

    /// The figures that this frame shows, from left to right for each number.
    fn figures(fx: &mut Fx) -> Vec<Mote> {
        std::mem::take(&mut fx.brief)
    }

    fn words(fx: &mut Fx) -> String {
        figures(fx)
            .iter()
            .map(|mote| FIGURES[mote.how.x as usize].0)
            .collect()
    }

    #[test]
    fn a_volley_becomes_one_number() {
        let mut fx = Fx::default();
        fx.number(40.4, struck(7, false));
        fx.call_tolls(0.05, 1.0);
        fx.number(60.2, struck(7, true));
        assert!(figures(&mut fx).is_empty(), "it is still being added up");
        fx.call_tolls(0.1, 1.0);
        let figures = figures(&mut fx);
        let which: Vec<f32> = figures.iter().map(|mote| mote.how.x).collect();
        assert_eq!(which, [1.0, 0.0, 1.0]);
        assert_eq!(figures[0].colour, GOLD);
        assert!(figures[0].at.dot(RIGHT) < figures[2].at.dot(RIGHT));
    }

    #[test]
    fn what_somebody_takes_in_a_row_stays_one_number_until_he_is_let_alone() {
        let mut fx = Fx::default();
        for blow in 1..=10 {
            fx.number(10.0, struck(1, false));
            fx.call_tolls(0.1, 1.0);
            let expected = if blow == 1 {
                String::new()
            } else {
                (blow * 10).to_string()
            };
            assert_eq!(words(&mut fx), expected);
        }
        let mut shown = 0.0;
        while !fx.tolls.is_empty() {
            fx.call_tolls(0.05, 1.0);
            fx.brief.clear();
            shown += 0.05;
        }
        assert!(shown > PATIENCE && shown < 1.2, "{shown}");
    }

    #[test]
    fn a_horde_under_fire_shows_only_its_heaviest_wounds_and_its_lord() {
        let mut fx = Fx::default();
        for who in 1..=200 {
            fx.number(1_000.0 + who as f32, struck(who, false));
        }
        fx.number(
            300.0,
            Struck {
                lord: true,
                ..struck(300, false)
            },
        );
        fx.call_tolls(GATHERS, 1.0);
        let words = words(&mut fx);
        assert!(words.starts_with("300"), "the lord first: {words}");
        assert_eq!(words.len(), 3 + (CROWD - 1) * 4, "{words}");
        assert!(words.contains("1200") && !words.contains("1100"), "{words}");
    }

    #[test]
    fn a_scratch_beside_a_heavy_blow_says_nothing() {
        let mut fx = Fx::default();
        fx.number(50_000.0, struck(1, false));
        fx.number(300.0, struck(2, false));
        fx.call_tolls(GATHERS, 1.0);
        assert_eq!(words(&mut fx), "50k");
        // some time later it is worth telling again
        for _ in 0..2 {
            fx.call_tolls(6.0, 1.0);
        }
        fx.brief.clear();
        fx.number(300.0, struck(2, false));
        fx.call_tolls(GATHERS, 1.0);
        assert_eq!(words(&mut fx), "300");
    }

    #[test]
    fn numbers_neither_lie_on_each_other_nor_run_together() {
        let mut fx = Fx::default();
        for who in 1..=5 {
            let together = Struck {
                at: RIGHT * 0.3 * who as f32,
                ..struck(who, who == 3)
            };
            fx.number(12_345.0 * who as f32, together);
        }
        fx.call_tolls(GATHERS, 1.0);
        let boxes: Vec<(Vec2, Vec2)> = fx
            .tolls
            .iter()
            .map(|toll| (toll.place(), toll.size(1.0)))
            .collect();
        assert_eq!(boxes.len(), 5);
        for (i, (a, half)) in boxes.iter().enumerate() {
            for (b, other) in &boxes[..i] {
                let near = (*a - *b).abs();
                let room = *half + *other;
                let apart = room.x + half.y.min(other.y);
                assert!(near.x >= apart || near.y >= room.y, "{a} on {b}");
            }
        }
    }

    #[test]
    fn a_number_is_short() {
        for (amount, text) in [
            (0.2, "1"),
            (9_999.4, "9999"),
            (12_345.0, "12k"),
            (999_999.0, "999k"),
            (1_260_000.0, "1.2m"),
            (34_000_000.0, "34m"),
        ] {
            assert_eq!(short(amount), text);
        }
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
        for (which, (figure, _)) in (0..).zip(FIGURES) {
            let ink = (0..64 * 64)
                .filter(|i| alpha(1024 + which * 64 + i % 64, 3072 + i / 64) > 0.5)
                .count();
            assert!(ink > 150, "{figure} has {ink} points");
        }
    }
}
