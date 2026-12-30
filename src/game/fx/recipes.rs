//! What blows, spells and falling walls are made of. Every element has one colour and one way to
//! break apart, so that a glance tells who did what.
use super::{Chip, Film, Fx, Mote, Shape, Solid};
use crate::game::{
    audio::Cue,
    bonds::DamageElement,
    stage::{LOOK, RIGHT, UP},
};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The clear colour of an element, linear.
pub fn colour_of(element: DamageElement) -> Vec3 {
    match element {
        DamageElement::Physical => Vec3::new(1.0, 0.78, 0.42),
        DamageElement::Storm => Vec3::new(0.52, 0.42, 1.0),
        DamageElement::Flame => Vec3::new(1.0, 0.30, 0.04),
        DamageElement::Frost => Vec3::new(0.30, 0.78, 1.0),
        DamageElement::Tide => Vec3::new(0.06, 0.72, 0.72),
        DamageElement::Arcane => Vec3::new(0.85, 0.16, 0.90),
        DamageElement::Pure => Vec3::new(1.0, 0.66, 0.10),
    }
}

/// The same colour as light, for things that glow.
pub fn hot(colour: Vec3) -> Vec3 {
    colour * 1.6 + 0.08
}

/// Ground that it hurts to stand on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pool {
    Fire,
    Whirl,
    Poison,
}

pub const DUST: Vec3 = Vec3::new(0.52, 0.40, 0.27);
const STONE: Vec3 = Vec3::new(0.42, 0.36, 0.30);
const GOLD: Vec3 = Vec3::new(1.0, 0.62, 0.10);
const WATER: Vec3 = Vec3::new(0.16, 0.62, 0.72);
const SNOW: Vec3 = Vec3::new(0.70, 0.82, 0.96);
pub const ICE: Vec3 = Vec3::new(0.36, 0.72, 1.0);
const AMETHYST: Vec3 = Vec3::new(0.66, 0.22, 0.95);
/// How far from its middle the road is free of walls.
const FREE: f32 = 4.6;

impl Fx {
    /// A blow lands: `push` is where it drives the body, `power` 0.5 for a scratch, 1 for a blow,
    /// 2 for a crushing one.
    pub fn hit(&mut self, at: Vec3, push: Vec3, element: DamageElement, power: f32) {
        let colour = colour_of(element);
        let push = push.with_y(0.0).normalize_or(Vec3::X);
        self.flash(at, push, 0.85 * power.sqrt(), colour, 0.75);
        self.sparks(
            at,
            push + Vec3::Y * 0.35,
            colour,
            (3.0 + 4.0 * power) as usize,
            power,
        );
        match element {
            DamageElement::Flame => {
                for _ in 0..(1.0 + power) as usize {
                    let to = at + self.anywhere() * 0.25 - Vec3::Y * 0.3;
                    self.flame(to, 0.75 * power.sqrt(), colour, 0.42);
                }
            }
            DamageElement::Frost => self.shards(at, push, (2.0 + 2.0 * power) as usize, 0.26),
            DamageElement::Tide => self.splash(at, 0.55 * power.sqrt(), WATER),
            DamageElement::Storm => {
                for _ in 0..(1.0 + power) as usize {
                    let to = at + self.around(push, 1.0) * self.between(0.5, 1.0) * power.sqrt();
                    self.bolt(at, to, 0.10, colour, 0.12);
                }
            }
            DamageElement::Arcane => self.add(
                Mote::new(Shape::Ring, at, 0.75 * power.sqrt())
                    .colour(colour)
                    .cover(0.5)
                    .how([0.72, 0.25, 0.0, 1.0])
                    .change([0.2, 0.6, 0.3, 0.0])
                    .life(0.26)
                    .grow(0.35)
                    .front(1.5),
            ),
            DamageElement::Physical | DamageElement::Pure => {}
        }
        if power > 1.4 {
            self.shock(at.with_y(0.0), 1.0 * power, colour);
            self.dust(at.with_y(0.0), 0.42 * power, 3);
        }
    }

    /// Needles of light where something is struck, longer along `push` by the share `bias`.
    pub fn flash(&mut self, at: Vec3, push: Vec3, size: f32, colour: Vec3, bias: f32) {
        let seed = self.unit() * 9.0;
        let needles = self.between(5.0, 9.0).round();
        let seen = push - LOOK * push.dot(LOOK);
        let turn = seen.dot(UP).atan2(seen.dot(RIGHT));
        self.add(
            Mote::new(Shape::Burst, at, size)
                .turned(turn)
                .colour(colour)
                .cover(0.6)
                .how([needles, seed, 0.0, bias])
                .change([0.0, 0.0, 1.0, 0.0])
                .life(0.15 + 0.05 * size)
                .grow(1.35)
                .fade(0.0, 0.15)
                .front(1.6),
        );
    }

    pub fn sparks(&mut self, at: Vec3, along: Vec3, colour: Vec3, count: usize, power: f32) {
        for _ in 0..count {
            let going = self.around(along, 0.75) * self.between(4.5, 11.0) * power.sqrt();
            let life = self.between(0.16, 0.34);
            let long = self.between(0.18, 0.42) * power.sqrt();
            self.add(
                Mote::new(Shape::Streak, at, long)
                    .stretched(1.0, 0.15)
                    .colour(colour)
                    .cover(0.55)
                    .going(going, 5.5)
                    .weight(9.0)
                    .life(life)
                    .grow(0.25)
                    .course()
                    .front(1.2),
            );
        }
    }

    /// A thin stroke of light runs outwards over the ground and tears.
    pub fn shock(&mut self, at: Vec3, radius: f32, colour: Vec3) {
        let seed = self.unit();
        self.add(
            Mote::flat(Shape::Ring, at, radius * 0.35)
                .colour(colour)
                .cover(0.5)
                .how([0.72, 0.2, seed, 1.0])
                .change([0.20, 0.75, 0.0, 0.0])
                .life(0.30)
                .grow(1.0 / 0.35)
                .fade(0.0, 0.4),
        );
    }

    pub fn dust(&mut self, at: Vec3, size: f32, count: usize) {
        self.smoke(at, size, count, DUST, 0.75);
    }

    /// Clouds that roll outwards, rise a little and tear apart.
    pub fn smoke(&mut self, at: Vec3, size: f32, count: usize, colour: Vec3, alpha: f32) {
        let start = self.unit() * TAU;
        for i in 0..count {
            let turn = start + i as f32 / count as f32 * TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin()) * f32::from(count > 1);
            let scale = size * self.between(0.7, 1.15);
            let speed = self.between(0.6, 1.5) * size;
            let life = self.between(0.55, 0.9);
            let mirror = if self.unit() < 0.5 { -1.0 } else { 1.0 };
            self.add(
                Mote::film(Film::Puff, at + out * size * 0.35, scale, life)
                    .stretched(mirror, 1.0)
                    .colour(colour)
                    .alpha(alpha)
                    .going(out * speed, 3.0)
                    .fade(0.0, 0.5),
            );
        }
    }

    /// One tongue of fire on the ground; before what stands beside it, or a wall would cut it.
    pub fn flame(&mut self, at: Vec3, size: f32, colour: Vec3, life: f32) {
        let life = life * self.between(0.8, 1.2);
        let mirror = if self.unit() < 0.5 { -1.0 } else { 1.0 };
        let mut mote = Mote::film(Film::Fire, at, size, life)
            .stretched(mirror, 1.0)
            .colour(colour)
            .grow(0.8);
        mote.front += 0.4;
        mote.how.x = self.unit();
        self.add(mote);
    }

    /// Ice breaks off.
    pub fn shards(&mut self, at: Vec3, push: Vec3, count: usize, size: f32) {
        for _ in 0..count {
            let going = self.around(push + Vec3::Y * 0.6, 0.8) * self.between(2.5, 6.0);
            let mut chip = Chip::new(Solid::Shard, at, size * self.between(0.6, 1.2));
            chip.turn = Quat::from_rotation_arc(Vec3::Z, going.normalize_or(Vec3::Z));
            chip.colour = ICE;
            chip.glow = 0.15;
            chip.going = going;
            chip.spin = self.anywhere() * 12.0;
            chip.life = self.between(0.4, 0.75);
            self.drop(chip);
        }
    }

    /// Ice or a crystal shoots up out of the road, stands for a moment and shrinks away.
    pub fn spike(&mut self, at: Vec3, lean: Vec3, tall: f32, wait: f32, colour: Vec3) {
        if at.z.abs() > FREE {
            return;
        }
        let up = Vec3::Y + lean * self.between(0.1, 0.55);
        let mut ice = Chip::new(Solid::Shard, at.with_y(tall * 0.3), 1.0).flying(up);
        ice.size = Vec3::new(0.62, 0.62, 1.0) * tall;
        ice.colour = colour;
        ice.glow = 0.12;
        ice.wait = wait;
        ice.rises = 0.09;
        ice.life = self.between(0.8, 1.3);
        self.drop(ice);
    }

    /// The ground is covered with ice, which melts from its rim.
    pub fn freeze(&mut self, at: Vec3, radius: f32, life: f32) {
        self.add(
            Mote::flat(Shape::Frozen, at.with_y(0.0), radius)
                .colour(ICE)
                .cover(1.0)
                .how([1.05, 0.0, 0.0, 0.0])
                .change([-0.45, 0.0, 0.0, 0.0])
                .life(life)
                .fade(0.03, 0.45),
        );
    }

    /// The ground is black, and its cracks glow until it has cooled.
    pub fn burn(&mut self, at: Vec3, radius: f32, colour: Vec3, life: f32) {
        self.add(
            Mote::flat(Shape::Burnt, at.with_y(0.0), radius)
                .colour(colour)
                .cover(1.0)
                .how([1.0, 0.0, 0.0, 0.0])
                .change([-1.4, 0.0, 0.0, 0.0])
                .life(life)
                .fade(0.02, 0.5),
        );
    }

    /// Water jumps up: a crown and drops.
    pub fn splash(&mut self, at: Vec3, size: f32, colour: Vec3) {
        let mirror = if self.unit() < 0.5 { -1.0 } else { 1.0 };
        self.add(
            Mote::film(Film::Splash, at.with_y(at.y.min(0.1)), size, 0.62)
                .stretched(mirror, 1.0)
                .colour(colour)
                .fade(0.0, 0.25),
        );
        for _ in 0..(size * 6.0) as usize {
            let going = self.around(Vec3::Y, 0.9) * self.between(2.5, 5.5) * size.sqrt();
            let drop = self.between(0.05, 0.10);
            self.add(
                Mote::new(Shape::Streak, at, drop * 2.0)
                    .stretched(1.0, 0.35)
                    .colour(colour * 1.2)
                    .cover(0.9)
                    .going(going, 0.4)
                    .weight(14.0)
                    .life(0.42)
                    .grow(0.5)
                    .course()
                    .front(0.8),
            );
        }
    }

    /// Lightning: jumps sideways on its way, with twigs, for a moment.
    pub fn bolt(&mut self, from: Vec3, to: Vec3, width: f32, colour: Vec3, life: f32) {
        let way = to - from;
        let length = way.length().max(0.01);
        let steps = ((length / 0.7).ceil() as usize).clamp(2, 14);
        let side = LOOK.cross(way).normalize_or(UP);
        let seed = self.unit() * 7.0;
        let mut last = from;
        for i in 1..=steps {
            let u = i as f32 / steps as f32;
            let bow = if i == steps { 0.0 } else { 1.0 };
            let off = side * self.between(-0.24, 0.24) * bow * length.sqrt().min(1.8);
            let next = from + way * u + off;
            // pieces overlap a little, or their joints show
            let more = (next - last) * 0.04;
            self.add(
                Mote::band(Shape::Bolt, last - more, next + more, width * 3.0)
                    .colour(colour)
                    .cover(0.5)
                    .how([(i - 1) as f32 * 0.31, i as f32 * 0.31, seed, 0.0])
                    .life(life)
                    .fade(0.0, 0.7)
                    .front(1.0),
            );
            if i < steps && self.unit() < 0.3 {
                let twig = next + self.around(way.normalize(), 0.9) * self.between(0.35, 0.9);
                self.add(
                    Mote::band(Shape::Bolt, next, twig, width * 1.6)
                        .colour(colour)
                        .cover(0.4)
                        .how([0.0, 0.4, seed + u, 0.0])
                        .life(life * 0.7)
                        .fade(0.0, 0.7)
                        .front(1.0),
                );
            }
            last = next;
        }
    }

    /// Everything within `radius` is hit: a flash, and what the element drives over the ground.
    pub fn blast(&mut self, at: Vec3, radius: f32, element: DamageElement) {
        let colour = colour_of(element);
        let ground = at.with_y(0.0);
        self.sound(Cue::blast(element), ground);
        self.flash(ground + Vec3::Y * 0.6, Vec3::Y, radius * 0.7, colour, 0.3);
        self.sparks(
            ground + Vec3::Y * 0.5,
            Vec3::Y * 0.8,
            colour,
            10,
            radius.sqrt(),
        );
        let start = self.unit() * TAU;
        let mirror = if start < PI { -1.0 } else { 1.0 };
        match element {
            DamageElement::Flame | DamageElement::Physical | DamageElement::Pure => {
                if element == DamageElement::Physical {
                    self.rubble(ground, Vec3::Y, 7, 0.24, STONE);
                } else if self.catches_fire(ground) {
                    if element == DamageElement::Flame {
                        self.burn(ground, radius, colour, 1.3);
                    }
                    // the ball of fire goes out before it is a ball of soot
                    self.add(
                        Mote::film(Film::Burst, ground, radius * 0.42, 0.42)
                            .stretched(mirror, 1.0)
                            .colour(colour)
                            .change([0.62, 0.0, 0.0, 0.0])
                            .fade(0.0, 0.45),
                    );
                }
                self.ring_of_dust(ground, radius * 1.15, DUST);
            }
            DamageElement::Frost => {
                for i in 0..10 {
                    let turn = i as f32 / 10.0 * TAU + start;
                    let out = Vec3::new(turn.cos(), 0.0, turn.sin());
                    let far = radius * self.between(0.35, 0.95);
                    let tall = self.between(0.45, 0.75) * radius.sqrt();
                    self.spike(ground + out * far, out, tall, far * 0.03, ICE);
                    self.shards(ground + out * far + Vec3::Y * 0.2, out, 1, 0.3);
                }
                self.freeze(ground, radius, 1.4);
                self.ring_of_dust(ground, radius * 1.15, SNOW);
            }
            DamageElement::Tide => {
                self.splash(ground, radius * 0.85, WATER);
                self.swell(ground, radius * 1.1, WATER);
            }
            DamageElement::Storm => {
                self.shock(ground, radius, colour);
                for i in 0..6 {
                    let turn = i as f32 / 6.0 * TAU + start;
                    let out = Vec3::new(turn.cos(), 0.12, turn.sin()) * radius;
                    self.bolt(ground + Vec3::Y * 0.3, ground + out, 0.12, colour, 0.2);
                }
            }
            DamageElement::Arcane => {
                self.sign(ground, radius, colour, 0.5);
                for i in 0..7 {
                    let turn = i as f32 / 7.0 * TAU + start;
                    let out = Vec3::new(turn.cos(), 0.0, turn.sin());
                    let far = radius * self.between(0.12, 0.5);
                    let tall = self.between(0.45, 0.8) * radius.sqrt();
                    self.spike(ground + out * far, out * 1.6, tall, far * 0.04, AMETHYST);
                }
            }
        }
    }

    /// Dust or snow is driven outwards over the ground until `radius`.
    pub fn ring_of_dust(&mut self, at: Vec3, radius: f32, colour: Vec3) {
        const DRAG: f32 = 4.5;
        let count = (7.0 + radius * 2.4).min(26.0) as usize;
        let start = self.unit() * TAU;
        for i in 0..count {
            let turn = start + (i as f32 + self.between(-0.35, 0.35)) / count as f32 * TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            let life = self.between(0.45, 0.85);
            let from = radius * self.between(0.10, 0.45);
            let way = radius * self.between(0.70, 1.0) - from;
            let speed = way * DRAG / (1.0 - (-DRAG * life).exp());
            let size = (0.50 + 0.18 * radius) * self.between(0.55, 1.2);
            let mirror = if self.unit() < 0.5 { -1.0 } else { 1.0 };
            self.add(
                Mote::film(Film::Puff, at.with_y(0.0) + out * from, size, life)
                    .stretched(mirror, 1.0)
                    .colour(colour)
                    .alpha(0.65)
                    .going(out * speed, DRAG)
                    .fade(0.0, 0.35),
            );
        }
    }

    /// A low wave of water runs outwards over the ground.
    pub fn swell(&mut self, at: Vec3, radius: f32, colour: Vec3) {
        let life = 0.30 + 0.07 * radius;
        let mut wave = Chip::new(Solid::Swell, at.with_y(0.0), 1.0).flying(Vec3::Z);
        wave.size = Vec3::new(0.14 + 0.06 * radius, 0.24 + 0.09 * radius, radius * 0.25);
        wave.grows = Vec3::Z * radius * 0.75 / life;
        wave.colour = colour;
        wave.life = life;
        self.drop(wave);
    }

    /// A circle of signs writes itself on the ground.
    pub fn sign(&mut self, at: Vec3, radius: f32, colour: Vec3, life: f32) {
        self.add(
            Mote::flat(Shape::Rune, at, radius)
                .colour(colour)
                .cover(0.35)
                .how([0.0, 0.2, 5.0, 0.0])
                .change([0.12, 2.6, 0.0, 0.0])
                .life(life)
                .grow(1.08)
                .fade(0.1, 0.35),
        );
    }

    /// Stones fly, bounce and lie about for a moment.
    pub fn rubble(&mut self, at: Vec3, along: Vec3, count: usize, size: f32, colour: Vec3) {
        for _ in 0..count {
            let big = size * self.between(0.4, 1.2);
            let mut chip = Chip::new(Solid::Stone, at + self.anywhere() * size, big);
            chip.size *= Vec3::new(1.0, self.between(0.6, 1.0), self.between(0.7, 1.3));
            chip.colour = colour * self.between(0.75, 1.25);
            chip.going = self.around(along, 0.8) * self.between(2.5, 7.0);
            chip.spin = self.anywhere() * 14.0;
            chip.life = self.between(0.9, 2.2);
            self.drop(chip);
        }
    }

    /// Coins jump out, land and fly to the hero.
    pub fn coins(&mut self, at: Vec3, count: usize) {
        for _ in 0..count {
            let mut chip = Chip::new(Solid::Coin, at + Vec3::Y * 0.5, self.between(0.2, 0.28));
            chip.colour = GOLD;
            chip.glow = 0.35;
            chip.going = self.around(Vec3::Y, 0.55) * self.between(3.5, 6.5);
            chip.spin = self.anywhere() * 16.0;
            chip.home = Some(self.between(0.5, 0.95));
            self.drop(chip);
        }
        let seed = self.unit() * PI;
        self.add(
            Mote::new(Shape::Star, at + Vec3::Y * 0.9, 0.55)
                .turned(seed)
                .colour(GOLD)
                .cover(0.4)
                .life(0.24)
                .spin(3.0)
                .grow(0.4)
                .front(1.5),
        );
    }

    /// Coins that are carried off: they fly back up the road and come to nobody.
    pub fn lost_coins(&mut self, at: Vec3, count: usize) {
        for _ in 0..count {
            let aside = Vec3::Z * self.between(-3.5, 3.5);
            let mut chip = Chip::new(Solid::Coin, at + aside, self.between(0.2, 0.3));
            chip.colour = GOLD;
            chip.glow = 0.35;
            chip.going = self.around(Vec3::new(1.0, 0.8, 0.0), 0.35) * self.between(6.0, 11.0);
            chip.spin = self.anywhere() * 16.0;
            chip.life = self.between(0.9, 1.6);
            self.drop(chip);
        }
    }

    /// What somebody leaves behind: coins and blue splinters of experience, more for the great.
    pub fn loot(&mut self, at: Vec3, gold: u32, experience: u32, great: bool) {
        let few = |amount: u32, one: u32| (amount.div_ceil(one) as usize).min(4);
        if gold > 0 {
            self.coins(at, if great { 16 } else { few(gold, 8) });
        }
        let splinters = if great { 12 } else { few(experience, 16) };
        for _ in 0..if experience > 0 { splinters } else { 0 } {
            let mut chip = Chip::new(Solid::Shard, at + Vec3::Y * 0.6, self.between(0.2, 0.3));
            chip.colour = Vec3::new(0.10, 0.42, 1.0);
            chip.glow = 0.9;
            chip.going = self.around(Vec3::Y, 0.6) * self.between(3.0, 6.0);
            chip.spin = self.anywhere() * 9.0;
            chip.home = Some(self.between(0.45, 0.9));
            self.drop(chip);
        }
    }

    /// A ray of light from one place to another.
    pub fn ray(&mut self, from: Vec3, to: Vec3, width: f32, colour: Vec3, life: f32) {
        let seed = self.unit() * 5.0;
        let long = from.distance(to);
        for (wide, tone, front) in [
            (1.0, colour, 0.9),
            (0.34, Vec3::ONE.lerp(colour, 0.25) * 1.5, 1.0),
        ] {
            self.add(
                Mote::band(Shape::Beam, from, to, width * wide)
                    .colour(tone)
                    .cover(0.4)
                    .how([long, 6.0, seed, 0.0])
                    .life(life)
                    .fade(0.05, 0.6)
                    .front(front),
            );
        }
    }

    /// A cut through the air in the plane of the ground, `turns` of a circle around `at`, from the
    /// right hand to the left of `along`; the other way round when `turns` is negative.
    pub fn slash(
        &mut self,
        at: Vec3,
        along: Vec3,
        reach: f32,
        turns: f32,
        colour: Vec3,
        life: f32,
    ) {
        let along = along.with_y(0.0).normalize_or(Vec3::X);
        // the plane leans towards the viewer, or it would be a mere line
        let lean = Quat::from_axis_angle(along, 0.35 * turns.signum());
        let left = lean * Vec3::Y.cross(along);
        let from = 1.0 - turns.abs() * 0.5;
        let seed = self.unit();
        self.add(
            Mote::plane(Shape::Cut, at, along * reach, left * reach * turns.signum())
                .colour(colour)
                .cover(0.6)
                .how([0.55, seed, from, turns.abs()])
                .life(life)
                .fade(0.0, 0.2)
                .front(0.8),
        );
    }

    /// Something green and good rises around somebody.
    pub fn mend(&mut self, at: Vec3, size: f32, count: usize) {
        let colour = Vec3::new(0.28, 1.0, 0.34);
        for _ in 0..count {
            let turn = self.unit() * TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin()) * size * self.between(0.3, 0.8);
            let rise = self.between(1.2, 2.6);
            let wait = self.between(0.0, 0.35);
            let dot = self.between(0.09, 0.17);
            self.add(
                Mote::new(Shape::Star, at + out + Vec3::Y * 0.2, dot)
                    .colour(colour)
                    .cover(0.4)
                    .going(Vec3::Y * rise, 0.6)
                    .wait(wait)
                    .life(0.65)
                    .spin(2.0)
                    .fade(0.15, 0.5)
                    .front(1.0),
            );
        }
        self.add(
            Mote::flat(Shape::Ring, at, size)
                .colour(colour)
                .cover(0.4)
                .how([0.86, 0.0, 0.0, 1.0])
                .change([0.1, 0.4, 0.2, 0.0])
                .life(0.5)
                .grow(0.75)
                .fade(0.1, 0.5),
        );
    }

    /// Leaves whirl up.
    pub fn leaves(&mut self, at: Vec3, count: usize, colour: Vec3) {
        for _ in 0..count {
            let going = self.around(Vec3::Y, 1.0) * self.between(1.0, 3.0);
            let turn = self.unit() * TAU;
            let spin = self.between(-7.0, 7.0);
            let (fold, tone) = (self.between(-1.0, 1.0), self.unit());
            let size = self.between(0.10, 0.2);
            let life = self.between(0.7, 1.3);
            self.add(
                Mote::new(Shape::Leaf, at, size)
                    .turned(turn)
                    .colour(colour)
                    .cover(1.0)
                    .how([fold, tone, 0.0, 0.0])
                    .change([-fold * 2.0, 0.0, 0.0, 0.0])
                    .going(going, 1.6)
                    .weight(1.6)
                    .life(life)
                    .spin(spin)
                    .fade(0.0, 0.3)
                    .front(1.0),
            );
        }
    }

    /// Where it hurts to stand, for as long as it does; `left` fades it out in the end.
    pub fn pool(&mut self, at: Vec3, radius: f32, pool: Pool, colour: Vec3, left: f32, dt: f32) {
        let at = at.with_y(0.0);
        let ground = match pool {
            Pool::Fire => Some(Shape::Burnt),
            Pool::Poison => Some(Shape::Slime),
            Pool::Whirl => None,
        };
        if let Some(shape) = ground {
            self.show(
                Mote::flat(shape, at, radius * 1.08)
                    .colour(colour)
                    .cover(1.0)
                    .alpha(left)
                    .how([1.0, 0.0, 0.0, 0.0]),
            );
        }
        // the rim of every danger, over a ground that shows what it is
        self.show(
            Mote::flat(Shape::Danger, at, radius)
                .colour(Vec3::ONE)
                .cover(1.0)
                .alpha(0.5 * left),
        );
        if pool == Pool::Whirl {
            let mut rim = Chip::new(Solid::Swell, at, 1.0).flying(Vec3::Z);
            rim.size = Vec3::new(0.24, 0.42 * left, radius * 0.86);
            rim.colour = colour;
            self.show_chip(rim);
        }
        if self.unit() > dt * radius * 11.0 {
            return;
        }
        let turn = self.unit() * TAU;
        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
        let far = self.unit().sqrt() * 0.92;
        let spot = at + out * radius * far;
        match pool {
            // it burns highest in the middle
            Pool::Fire => {
                let size = self.between(0.8, 1.2) * (1.55 - 0.75 * far);
                self.flame(spot, size, colour, 0.7);
            }
            Pool::Whirl => {
                // the water turns around the middle, within the rim that is always there
                let round = Vec3::Y.cross(out);
                let mirror = if self.unit() < 0.5 { -1.0 } else { 1.0 };
                self.add(
                    Mote::film(Film::Wisp, spot, 0.8, 0.7)
                        .stretched(mirror, 1.0)
                        .colour(colour)
                        .going(round * 3.2 - out * 1.2, 0.0)
                        .fade(0.15, 0.4),
                );
            }
            Pool::Poison => {
                self.smoke(spot, 0.9, 1, colour * 0.42, 0.55);
                self.leaves(spot, 1, colour * 0.8);
            }
        }
    }

    /// A wave that rolls along the road, with a torn crest that falls over its front. The walls
    /// hold it, however wide it hits.
    pub fn surge(&mut self, front: Vec3, along: Vec3, half_width: f32, colour: Vec3, dt: f32) {
        const HIGH: f32 = 1.75;
        const WALL: f32 = 4.75;
        let front = front.with_y(0.0);
        let across = Vec3::Y.cross(along).normalize_or(Vec3::Z);
        let [mut from, mut to] = [-half_width, half_width];
        if across.z.abs() > 0.2 {
            let [a, b] = [-WALL, WALL].map(|wall| (wall - front.z) / across.z);
            (from, to) = (from.max(a.min(b)), to.min(a.max(b)));
        }
        if to - from < 1.0 {
            return;
        }
        let mut wave = Chip::new(Solid::Breaker, front + across * (from + to) * 0.5, 1.0);
        wave.turn = Quat::from_rotation_arc(Vec3::X, along);
        wave.size = Vec3::new(HIGH, HIGH, to - from);
        wave.colour = colour;
        self.show_chip(wave);
        let foam = colour.lerp(Vec3::ONE, 0.55);
        for _ in 0..2 {
            if self.unit() > dt * 26.0 {
                continue;
            }
            let foot = front + across * self.between(from * 0.92, to * 0.92);
            let size = self.between(0.35, 0.6);
            self.add(
                Mote::film(Film::Splash, foot + along * 0.55, size, 0.55)
                    .colour(foam)
                    .going(along * 5.0, 1.2),
            );
            self.sparks(
                foot + Vec3::Y * HIGH * 0.9,
                along * 1.5 + Vec3::Y,
                foam,
                2,
                0.7,
            );
        }
    }

    /// Bloody ground: here it will hurt, when the filling reaches the rim.
    pub fn warn(&mut self, at: Vec3, radius: f32, filled: f32) {
        self.show(warning(
            Mote::flat(Shape::Danger, at.with_y(0.0), radius),
            filled,
            1.0,
        ));
    }

    pub fn warn_strip(&mut self, from: Vec3, to: Vec3, half_width: f32, filled: f32) {
        let along = ((to - from) * 0.5).with_y(0.0);
        let left = Vec3::Y.cross(along).normalize_or(Vec3::Z) * half_width;
        let mut mote = Mote::flat(Shape::Strip, from.with_y(0.0) + along, 1.0);
        (mote.wide, mote.high) = (along, left);
        self.show(warning(mote, filled, along.length() / half_width));
    }

    pub fn warn_cone(&mut self, from: Vec3, along: Vec3, reach: f32, half_angle: f32, filled: f32) {
        let along = along.with_y(0.0).normalize_or(Vec3::X) * reach * 0.5;
        let half_width = reach * half_angle.min(FRAC_PI_2).sin();
        let left = Vec3::Y.cross(along).normalize_or(Vec3::Z) * half_width;
        let mut mote = Mote::flat(Shape::Cone, from.with_y(0.0) + along, 1.0);
        (mote.wide, mote.high) = (along, left);
        self.show(warning(mote, filled, half_angle));
    }
}

fn warning(mote: Mote, filled: f32, form: f32) -> Mote {
    let flash = ((filled - 0.9) / 0.1).clamp(0.0, 1.0) * 0.5;
    mote.colour(Vec3::ONE)
        .cover(1.0)
        .alpha((filled * 8.0).clamp(0.35, 1.0))
        .how([filled, form, flash, 0.0])
}
