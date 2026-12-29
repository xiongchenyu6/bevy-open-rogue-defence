//! What the commanders' own powers look like: small signs for the ones that work by themselves,
//! and a great one for each ultimate.
use super::super::{
    HeroKind,
    audio::Cue,
    bonds::DamageElement,
    fx::{DUST, Film, Fx, Mote, Shape, hot},
    hero::colour,
};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// The latest ultimates, for whoever hears or feels them.
#[derive(Resource, Default)]
pub(crate) struct UltimateCues {
    pub(crate) serial: u64,
    /// Whose it was, where it started and where it went.
    pub(crate) last_cast: Option<(HeroKind, Vec3, Vec3)>,
}

impl UltimateCues {
    pub(super) fn cast(&mut self, fx: &mut Fx, kind: HeroKind, from: Vec3, to: Vec3) {
        self.serial = self.serial.wrapping_add(1);
        self.last_cast = Some((kind, from, to));
        cast(fx, kind, from.with_y(0.0), to.with_y(0.0));
    }
}

/// A gift that nobody asked for: healing, gold, full stacks.
pub(super) fn sign(fx: &mut Fx, kind: HeroKind, at: Vec3) {
    let ground = at.with_y(0.0);
    let colour = colour(kind);
    match kind {
        HeroKind::EmberRanger => {
            for i in 0..5 {
                let out = around(i as f32 / 5.0) * 0.6;
                fx.flame(ground + out, 0.7, colour, 0.5);
            }
            fx.shock(ground, 1.1, colour);
        }
        HeroKind::StormSavant => {
            let high = ground + Vec3::new(0.4, 7.0, 0.0);
            fx.bolt(high, ground, 0.20, colour, 0.16);
            fx.hit(ground + Vec3::Y * 0.7, Vec3::X, DamageElement::Storm, 1.5);
        }
        HeroKind::TideWalker => fx.splash(ground, 1.0, colour),
        HeroKind::StarWagerer => fx.coins(ground, 5),
        HeroKind::StoneWarden | HeroKind::GroveArtificer | HeroKind::SolarVanguard => {
            // at the foot of the wall, where it can be seen
            let door = Vec3::new(ground.x + 1.2, 0.0, ground.z);
            fx.mend(door, 1.3, 9);
            fx.sound(Cue::Heal, door);
        }
        _ => {
            fx.mend(ground, 0.9, 6);
            fx.sound(Cue::Heal, ground);
        }
    }
}

/// Everything within `radius` is hit by a power of `kind`.
pub(super) fn burst(fx: &mut Fx, kind: HeroKind, at: Vec3, radius: f32) {
    let ground = at.with_y(0.0);
    match kind {
        HeroKind::FrostOracle => fx.blast(ground, radius, DamageElement::Frost),
        HeroKind::TideWalker => fx.blast(ground, radius, DamageElement::Tide),
        _ => fx.blast(ground, radius, DamageElement::Arcane),
    }
}

fn around(turns: f32) -> Vec3 {
    let angle = turns * TAU;
    Vec3::new(angle.cos(), 0.0, angle.sin())
}

/// The moment it breaks loose. What follows is drawn by [`pulse`].
fn cast(fx: &mut Fx, kind: HeroKind, from: Vec3, to: Vec3) {
    let colour = colour(kind);
    match kind {
        HeroKind::StormSavant => {
            // the sky answers around him
            for i in 0..4 {
                let foot = from + around(i as f32 / 4.0 + 0.1) * 1.7;
                fx.bolt(foot + Vec3::Y * 7.5, foot, 0.16, colour, 0.22);
            }
            fx.sign(to, 2.5, colour, 0.8);
        }
        HeroKind::EmberRanger => {
            for i in 0..9 {
                let foot = from + around(i as f32 / 9.0) * 1.2;
                fx.flame(foot, 1.0, colour, 0.7);
            }
        }
        HeroKind::StoneWarden => {
            // the ground closes around the feet of everybody near him
            fx.shock(from, 7.5, colour);
            fx.ring_of_dust(from, 7.5, DUST);
            for i in 0..16 {
                let out = around(i as f32 / 16.0 + 0.02);
                let far = fx.between(2.2, 6.8);
                fx.rubble(
                    from + out * far,
                    Vec3::Y,
                    2,
                    0.34,
                    Vec3::new(0.46, 0.38, 0.30),
                );
            }
        }
        HeroKind::SpiritKeeper => {
            for i in 0..6 {
                let foot = from + around(i as f32 / 6.0) * 1.6;
                fx.add(
                    Mote::film(Film::Wisp, foot, 1.3, 0.9)
                        .colour(colour)
                        .wait(i as f32 * 0.05)
                        .fade(0.1, 0.4),
                );
            }
            fx.shock(from, 3.0, colour);
        }
        HeroKind::TideWalker => fx.splash(from, 1.8, colour),
        HeroKind::StarWagerer => {
            for i in 0..10 {
                let out = around(i as f32 / 10.0);
                fx.add(
                    Mote::new(Shape::Star, from + out * 0.4 + Vec3::Y * 1.4, 0.4)
                        .colour(colour)
                        .cover(0.4)
                        .going(out * 5.0 + Vec3::Y * 3.0, 3.0)
                        .life(0.7)
                        .spin(5.0)
                        .front(1.0),
                );
            }
        }
        HeroKind::FrostOracle => {
            // a wave of cold runs over the whole field
            for (i, far) in [5.0, 9.0, 13.0].into_iter().enumerate() {
                let seed = fx.unit();
                fx.add(
                    Mote::flat(Shape::Ring, from, far * 0.2)
                        .colour(colour)
                        .cover(0.5)
                        .how([0.55, 0.0, seed, 1.0])
                        .change([0.4, 0.7, 0.0, 0.0])
                        .wait(i as f32 * 0.09)
                        .life(0.75)
                        .grow(5.0)
                        .fade(0.0, 0.4),
                );
            }
            fx.ring_of_dust(from, 6.0, Vec3::new(0.80, 0.90, 1.0));
        }
        HeroKind::IronBerserker => {
            fx.shock(from, 2.8, colour);
            fx.sparks(from + Vec3::Y, Vec3::Y, colour, 22, 1.5);
        }
        HeroKind::RiftDancer => fx.flash(from + Vec3::Y * 1.2, to - from, 1.6, colour, 0.5),
        HeroKind::GroveArtificer | HeroKind::SolarVanguard => {
            let door = from + Vec3::X * 1.2;
            if kind == HeroKind::GroveArtificer {
                fx.mend(door, 1.8, 14);
                fx.leaves(door + Vec3::Y, 18, Vec3::new(0.34, 0.62, 0.16));
            } else {
                fx.ray(from + Vec3::Y * 9.0, from, 1.6, colour, 0.9);
                fx.mend(from, 1.4, 10);
            }
        }
        HeroKind::VoidReaper => {
            fx.sign(to, 6.0, colour, 1.2);
        }
    }
}

/// One beat of an ultimate. `at` is what the rules hit, within `radius`.
pub(super) fn pulse(fx: &mut Fx, kind: HeroKind, from: Vec3, at: Vec3, radius: f32) {
    let (from, at) = (from.with_y(0.0), at.with_y(0.0));
    let tone = colour(kind);
    if let Some(cue) = Cue::pulse(kind) {
        fx.sound(cue, at);
    }
    match kind {
        HeroKind::StormSavant => {
            let high = at + Vec3::new(fx.between(-1.0, 1.0), 8.5, 0.0);
            fx.bolt(high, at, 0.34, tone, 0.24);
            fx.bolt(high + Vec3::X * 0.4, at, 0.14, tone, 0.18);
            fx.blast(at, radius, DamageElement::Storm);
            fx.flare(at + Vec3::Y, 7.0, tone * 3.0, 0.28);
        }
        HeroKind::EmberRanger => {
            let way = (at - from).normalize_or(Vec3::X);
            fx.flash(from + way + Vec3::Y * 1.3, way, 1.3, tone, 0.9);
        }
        HeroKind::StoneWarden => {
            fx.shock(from, 7.5, tone * 0.8);
            for i in 0..5 {
                let out = around(i as f32 / 5.0) * fx.between(3.0, 7.0);
                fx.dust(from + out, 0.6, 2);
            }
        }
        HeroKind::TideWalker => {
            fx.splash(at, radius * 0.75, tone);
            fx.ring_of_dust(at, radius, tone);
            fx.shock(at, radius, tone);
        }
        HeroKind::FrostOracle => {
            fx.blast(at, radius, DamageElement::Frost);
            fx.flare(at + Vec3::Y, 5.0, tone * 1.6, 0.4);
        }
        HeroKind::IronBerserker => {
            // he turns once around himself
            let along = around(fx.unit());
            fx.slash(at + Vec3::Y * 1.1, along, radius, 0.96, tone, 0.30);
            fx.dust(at + along * radius * 0.7, 0.5, 3);
        }
        HeroKind::RiftDancer => {
            let way = (at - from).with_y(0.0);
            let side = around(fx.unit()) * radius;
            let high = Vec3::Y * 1.0;
            fx.add(
                Mote::band(Shape::Trail, at + high - side, at + high + side, 0.34)
                    .colour(tone)
                    .cover(0.5)
                    .how([0.6, 0.0, way.x, 0.0])
                    .life(0.26)
                    .fade(0.0, 0.6)
                    .front(1.2),
            );
            fx.flash(at + high, side, 1.5, tone, 0.8);
        }
        HeroKind::GroveArtificer => {
            let muzzle = from + Vec3::new(0.6, 4.4, 0.0);
            fx.ray(muzzle, at + Vec3::Y * 0.4, 0.34, tone, 0.35);
            fx.shock(at, radius, tone);
            fx.leaves(at + Vec3::Y * 0.4, 12, Vec3::new(0.34, 0.62, 0.16));
            fx.dust(at, radius * 0.3, 5);
            fx.flare(at + Vec3::Y, radius * 1.3, tone * 1.6, 0.35);
        }
        HeroKind::SolarVanguard => {
            fx.ray(at + Vec3::Y * 10.0, at, radius * 0.45, tone, 0.45);
            fx.blast(at, radius, DamageElement::Pure);
            fx.flare(at + Vec3::Y, radius * 2.0, tone * 2.4, 0.45);
        }
        HeroKind::VoidReaper => event_horizon(fx, at, radius, tone),
        HeroKind::SpiritKeeper | HeroKind::StarWagerer => {}
    }
}

/// Darkness in the middle; everything around it is drawn in.
fn event_horizon(fx: &mut Fx, at: Vec3, radius: f32, tone: Vec3) {
    let heart = at + Vec3::Y * 1.3;
    fx.add(
        Mote::new(Shape::Shade, heart, radius * 0.42)
            .colour(Vec3::new(0.02, 0.0, 0.04))
            .cover(1.0)
            .life(0.62)
            .fade(0.12, 0.12),
    );
    fx.add(
        Mote::new(Shape::Ring, heart, radius * 0.36)
            .colour(hot(tone))
            .cover(0.3)
            .how([0.80, 0.0, 0.0, 1.0])
            .life(0.62)
            .spin(6.0)
            .fade(0.12, 0.15)
            .front(1.2),
    );
    for i in 0..14 {
        let out = around(i as f32 / 14.0 + fx.unit() * 0.05);
        let far = radius * fx.between(0.8, 1.5);
        let start = at + out * far + Vec3::Y * fx.between(0.2, 1.8);
        let life = 0.5;
        fx.add(
            Mote::new(Shape::Streak, start, 0.55)
                .stretched(1.0, 0.12)
                .colour(tone)
                .cover(0.4)
                .going((heart - start) / life, 0.0)
                .life(life)
                .grow(0.3)
                .fade(0.3, 0.1)
                .course(),
        );
    }
    fx.flare(heart, radius * 1.4, tone * 1.4, 0.5);
}
