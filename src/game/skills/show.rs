//! What the skills look like. The rules keep strikes, zones, blades and marks; here they become
//! falling stars, whirlwinds and fire. Nothing in this file changes the outcome of a fight.
use super::{
    BloodWheel, ExecutionBrand, FateOutcome, OathBanner, OrbitBlade, Seen, SkillStrike, SkillZone,
    ZoneKind, rank_size, skill_effect_radius, tidal_wave::TidalWave,
};
use crate::game::{
    Hero, HeroVitals, PlayerBuild,
    audio::Cue,
    bonds::DamageElement,
    figures::Figure,
    fx::{Chip, DUST, FIRE_ROUND, Film, Fx, Mote, Painter, Shape, Show, Solid, colour_of, hot},
    roster::CALLED,
};
use bevy::prelude::*;
use std::f32::consts::TAU;

const GOLD: Vec3 = Vec3::new(1.0, 0.66, 0.16);
const CRIMSON: Vec3 = Vec3::new(0.95, 0.05, 0.14);
const STEEL: Vec3 = Vec3::new(0.86, 0.92, 1.0);
const ICE: Vec3 = Vec3::new(0.62, 0.86, 1.0);
const BASALT: Vec3 = Vec3::new(0.20, 0.13, 0.10);
const PAVING: Vec3 = Vec3::new(0.46, 0.38, 0.30);
/// Dust and rain in a whirlwind.
const GALE: Vec3 = Vec3::new(0.66, 0.66, 0.86);
/// How high the thunder cloud hangs over its circle.
pub(super) const CLOUD: Vec3 = Vec3::new(0.0, 3.1, 0.0);

/// Where somebody is hit, seen from the feet.
const CHEST: Vec3 = Vec3::new(0.0, 1.1, 0.0);

fn around(turns: f32) -> Vec3 {
    let angle = turns * TAU;
    Vec3::new(angle.cos(), 0.0, angle.sin())
}

/// The same scatter for the same number, 0..1.
fn scatter(i: usize, salt: f32) -> f32 {
    ((i as f32 + salt) * 0.618_034).fract()
}

/// A strike comes down.
pub(super) fn land(fx: &mut Fx, strike: &SkillStrike, at: Vec3) {
    let ground = at.with_y(0.0);
    let colour = colour_of(strike.profile.element);
    match strike.seen {
        Seen::Plain | Seen::Star => {}
        Seen::Ice => fx.shards(ground + Vec3::Y * 0.4, Vec3::Y, 5, 0.3),
        Seen::Arc(from) => fx.bolt(from, ground + CHEST, 0.17, colour, 0.2),
        Seen::Sky => {
            let high = ground + Vec3::new(fx.between(-1.2, 1.2), 9.0, 0.0);
            fx.bolt(high, ground, 0.30, colour, 0.24);
            fx.ray(high, ground, 0.34, colour, 0.14);
            fx.shock(ground, 1.1, colour);
            fx.flare(ground + Vec3::Y, 4.5, colour * 2.0, 0.22);
            fx.sound(Cue::Judgment, ground);
        }
        Seen::Meteor => {
            fx.sound(Cue::Meteor, ground);
            fx.rubble(ground, Vec3::Y, 9, 0.34, BASALT);
            // the ground stays black for a while
            fx.add(
                Mote::flat(Shape::Shade, ground, strike.radius * 0.85)
                    .colour(Vec3::splat(0.02))
                    .cover(1.0)
                    .alpha(0.6)
                    .life(2.8)
                    .fade(0.02, 0.6),
            );
        }
        Seen::Blade => {
            fx.sound(Cue::Execution, ground);
            fx.ray(ground + Vec3::Y * 3.6, ground, 0.34, CRIMSON, 0.3);
            fx.flash(ground + CHEST, Vec3::NEG_Y, 1.6, CRIMSON, 0.8);
        }
    }
    if strike.area {
        fx.blast(ground, strike.radius, strike.profile.element);
        let reach = strike.radius * 1.8;
        fx.flare(ground + Vec3::Y * 1.2, reach, colour * 1.8, 0.32);
    }
}

/// Slabs of the road jump up one after the other, as fast as the shock runs.
pub(super) fn quake(fx: &mut Fx, from: Vec3, along: Vec3, reach: f32, half_angle: f32, speed: f32) {
    let from = from.with_y(0.0);
    let rows = (reach / 0.95).ceil() as usize;
    for row in 1..=rows {
        let far = row as f32 / rows as f32 * reach;
        let wait = far / speed;
        let slabs = (far * half_angle * 2.0 / 1.2).ceil().max(1.0) as usize;
        for i in 0..slabs {
            let turn = ((i as f32 + 0.5) / slabs as f32 * 2.0 - 1.0) * half_angle;
            let way = Quat::from_rotation_y(turn) * along;
            let at = from + way * far;
            let mut slab = Chip::new(Solid::Stone, at, fx.between(0.30, 0.58));
            slab.size.y *= 0.55;
            slab.colour = PAVING * fx.between(0.8, 1.2);
            slab.going = Vec3::Y * fx.between(2.6, 4.8) + way * 1.4;
            slab.spin = fx.anywhere() * 5.0;
            slab.wait = wait;
            slab.life = 0.85;
            fx.drop(slab);
            if (row + i) % 2 == 0 {
                let size = fx.between(0.5, 0.85);
                fx.add(
                    Mote::film(Film::Puff, at, size, 0.7)
                        .colour(DUST)
                        .alpha(0.6)
                        .wait(wait)
                        .fade(0.0, 0.5),
                );
            }
        }
    }
    fx.shock(from + along * 0.8, 1.6, colour_of(DamageElement::Physical));
}

/// Somebody answers the call.
pub(super) fn arrive(fx: &mut Fx, at: Vec3, tall: f32) {
    let at = at.with_y(0.0);
    fx.sign(at, 0.6 * tall, CALLED, 0.9);
    fx.ray(at, at + Vec3::Y * tall * 1.9, 0.32 * tall, CALLED, 0.4);
    fx.sparks(at + Vec3::Y * 0.3, Vec3::Y, CALLED, 8, 0.8);
    fx.flare(at + Vec3::Y, 3.4, CALLED * 1.4, 0.5);
}

/// The call is over: light goes up where he stood.
pub(super) fn depart(fx: &mut Fx, at: Vec3, tall: f32) {
    let at = at.with_y(0.0);
    fx.sound(Cue::Depart, at);
    for i in 0..3 {
        let foot = at + around(i as f32 / 3.0 + fx.unit()) * 0.25 * tall;
        fx.add(
            Mote::film(Film::Wisp, foot, 0.55 * tall, 0.85)
                .colour(CALLED)
                .wait(i as f32 * 0.06)
                .fade(0.05, 0.5),
        );
    }
    fx.sparks(at + Vec3::Y * tall * 0.5, Vec3::Y, CALLED, 8, 0.6);
}

/// The die is cast and shows what it has decided.
pub(super) fn fate(fx: &mut Fx, at: Vec3, outcome: FateOutcome) {
    let colour = match outcome {
        FateOutcome::Lightning => colour_of(DamageElement::Storm),
        FateOutcome::FireRain => colour_of(DamageElement::Flame),
        FateOutcome::Heal => Vec3::new(0.28, 1.0, 0.34),
        FateOutcome::Gold => GOLD,
        FateOutcome::Summon => CALLED,
    };
    fx.sound(Cue::Dice, at);
    let mut die = Chip::new(Solid::Coin, at + Vec3::Y * 1.7, 0.62);
    die.colour = colour;
    die.glow = 0.7;
    die.going = Vec3::Y * 6.5;
    die.spin = Vec3::new(17.0, 5.0, 9.0);
    die.life = 0.8;
    fx.drop(die);
    fx.add(
        Mote::new(Shape::Star, at + Vec3::Y * 3.0, 1.1)
            .colour(colour)
            .cover(0.4)
            .wait(0.32)
            .life(0.5)
            .spin(2.5)
            .grow(1.4)
            .fade(0.1, 0.6)
            .front(1.5),
    );
    fx.sign(at.with_y(0.0), 1.5, colour, 0.9);
    match outcome {
        FateOutcome::Heal => {
            fx.mend(at, 1.2, 12);
            fx.sound(Cue::Heal, at);
        }
        FateOutcome::Gold => fx.coins(at, 8),
        _ => {}
    }
}

/// What a mastered skill throws out by itself, from place to place.
pub(super) fn ascend(fx: &mut Fx, from: Vec3, to: Vec3, element: DamageElement, wide: f32) {
    let colour = colour_of(element);
    let (from, to) = (from.with_y(0.0) + CHEST, to.with_y(0.0) + CHEST);
    let way = (to - from).normalize_or(Vec3::X);
    match element {
        DamageElement::Storm => fx.bolt(from, to, wide, colour, 0.22),
        DamageElement::Frost => {
            fx.ray(from, to, wide, ICE, 0.26);
            fx.shards(to, way, 3, 0.34);
        }
        DamageElement::Tide => {
            fx.ray(from, to, wide, colour, 0.22);
            fx.splash(to, 0.7, colour);
        }
        DamageElement::Physical => fx.slash(to, way, 1.3, 0.7, colour, 0.22),
        DamageElement::Flame => {
            fx.ray(from, to, wide, colour, 0.34);
            let steps = (from.distance(to) / 1.6).ceil() as usize;
            for i in 0..steps {
                let at = from.lerp(to, (i as f32 + 0.5) / steps as f32);
                fx.flame(at.with_y(0.1), 0.9, colour, 0.5);
            }
        }
        DamageElement::Arcane | DamageElement::Pure => fx.ray(from, to, wide, colour, 0.26),
    }
}

/// Stars and burning stones on their way down.
fn strikes_fall(mut painter: Painter, strikes: Query<&SkillStrike>) {
    for strike in &strikes {
        let Some(place) = strike.place else {
            continue;
        };
        let place = place.with_y(0.0);
        let left = (strike.delay / strike.flight.max(1e-3)).clamp(0.0, 1.0);
        match strike.seen {
            Seen::Star => star(&mut painter, place, left),
            Seen::Meteor => meteor(&mut painter, place, strike.radius, left),
            Seen::Ice => icicle(&mut painter.fx, place, strike.delay),
            _ => {}
        }
    }
}

fn star(painter: &mut Painter, place: Vec3, left: f32) {
    let from = Vec3::new(-1.6, 7.0, -0.8);
    let at = place + Vec3::Y * 0.4 + from * left;
    let colour = colour_of(DamageElement::Arcane);
    painter.lamp(at, 3.2, colour * 1.2);
    let fx = &mut painter.fx;
    fx.show(Mote::new(Shape::Glow, at, 0.75).colour(hot(colour) * 0.7));
    fx.show(
        Mote::new(Shape::Star, at, 0.85)
            .turned(left * 6.0)
            .colour(Vec3::ONE.lerp(colour, 0.3) * 1.7)
            .front(1.0),
    );
    fx.show(
        Mote::band(Shape::Streak, at + from.normalize() * 2.6, at, 0.24)
            .colour(colour)
            .cover(0.4),
    );
}

fn icicle(fx: &mut Fx, place: Vec3, delay: f32) {
    let at = place + Vec3::Y * (0.8 + delay.max(0.0) * 9.0);
    let mut ice = Chip::new(Solid::Shard, at, 1.0).flying(Vec3::NEG_Y);
    ice.size = Vec3::new(0.42, 0.42, 1.6);
    ice.colour = ICE;
    ice.glow = 0.5;
    fx.show_chip(ice);
    fx.show(
        Mote::band(Shape::Streak, at + Vec3::Y * 2.4, at, 0.22)
            .colour(ICE)
            .cover(0.4)
            .alpha(0.7),
    );
}

fn meteor(painter: &mut Painter, place: Vec3, radius: f32, left: f32) {
    let from = Vec3::new(-5.0, 12.0, -3.0);
    let colour = colour_of(DamageElement::Flame);
    let size = 0.75 + radius * 0.10;
    let at = place + Vec3::Y * size * 0.4 + from * left;
    painter.lamp(at, 6.0, colour * 1.8);
    let clock = painter.clock();
    if painter.now_and_then(38.0) {
        let aside = painter.fx.anywhere() * size * 0.3;
        painter
            .fx
            .smoke(at + aside, size, 1, Vec3::new(0.24, 0.17, 0.15), 0.7);
        painter.fx.flame(at + aside, size * 1.3, colour, 0.36);
    }
    let fx = &mut painter.fx;
    fx.show(
        Mote::flat(Shape::Rune, place, radius)
            .colour(GOLD)
            .cover(0.3)
            .alpha(0.8)
            .how([left * 0.4, 1.1, 6.0, 0.0]),
    );
    fx.show(
        Mote::flat(Shape::Ring, place, radius * (0.12 + 0.88 * left))
            .colour(GOLD)
            .cover(0.3)
            .alpha(0.7)
            .how([0.86, 0.0, 0.0, 1.0]),
    );
    let mut stone = Chip::new(Solid::Stone, at, size);
    stone.turn = Quat::from_euler(EulerRot::XYZ, clock * 7.0, 0.6, clock * 4.0);
    stone.colour = BASALT * 0.45;
    stone.glow = 2.6;
    fx.show_chip(stone);
    let tail = from.normalize();
    for (long, wide, tone) in [
        (6.0, 0.9, colour),
        (3.6, 0.45, Vec3::ONE.lerp(colour, 0.4) * 1.5),
    ] {
        fx.show(
            Mote::band(
                Shape::Streak,
                at + tail * long,
                at - tail * size * 0.4,
                size * wide,
            )
            .colour(tone)
            .cover(0.45),
        );
    }
}

fn zones_rage(mut painter: Painter, zones: Query<(&SkillZone, &Transform)>) {
    for (zone, at) in &zones {
        let at = at.translation.with_y(0.0);
        let age = zone.kind.lasts() - zone.remaining;
        let strength = (age / 0.25).min(zone.remaining / 0.4).clamp(0.0, 1.0);
        match zone.kind {
            ZoneKind::StormMatrix => thunder(&mut painter, at, zone.radius, strength),
            ZoneKind::GlacierCore => frost(&mut painter, at, zone.radius, strength),
            ZoneKind::VortexColumn => whirlwind(&mut painter, at, zone.radius, strength),
        }
    }
}

/// A small dark cloud over a circle of signs; what it strikes, [`land`] draws.
fn thunder(painter: &mut Painter, at: Vec3, radius: f32, strength: f32) {
    painter.fx.sound(Cue::StormLoop, at);
    let colour = colour_of(DamageElement::Storm);
    let clock = painter.clock();
    let cloud = at + CLOUD;
    let flicker = 0.7 + 0.3 * (clock * 31.0).sin() * (clock * 17.0).cos();
    painter.lamp(cloud, radius * 1.7, colour * 1.4 * strength * flicker);
    if painter.now_and_then(9.0) {
        let far = radius * painter.fx.unit().sqrt();
        let foot = at + around(painter.fx.unit()) * far;
        painter.fx.bolt(cloud, foot, 0.10, colour, 0.15);
    }
    if painter.now_and_then(14.0) {
        let aside = painter.fx.anywhere() * Vec3::new(0.9, 0.2, 0.7);
        painter.fx.smoke(
            cloud + aside - Vec3::Y * 0.4,
            1.0,
            1,
            Vec3::new(0.20, 0.18, 0.32),
            0.7 * strength,
        );
    }
    let fx = &mut painter.fx;
    fx.show(
        Mote::flat(Shape::Rune, at, radius)
            .colour(colour)
            .cover(0.3)
            .alpha(0.75 * strength)
            .how([clock * 0.12, 1.1, 5.0, 0.0]),
    );
    fx.show(Mote::new(Shape::Glow, cloud, 0.9).colour(hot(colour) * 0.8 * strength * flicker));
}

/// Ice grows out of the ground around a crystal that turns in the air.
fn frost(painter: &mut Painter, at: Vec3, radius: f32, strength: f32) {
    painter.fx.sound(Cue::GlacierLoop, at);
    let colour = colour_of(DamageElement::Frost);
    let clock = painter.clock();
    painter.lamp(at + Vec3::Y * 1.4, radius * 1.5, colour * 0.9 * strength);
    if painter.now_and_then(radius * 5.0) {
        let far = radius * painter.fx.unit().sqrt();
        let foot = at + around(painter.fx.unit()) * far;
        let high = painter.fx.between(1.2, 2.6);
        painter.fx.add(
            Mote::new(Shape::Star, foot + Vec3::Y * high, 0.11)
                .colour(ICE)
                .cover(0.4)
                .going(Vec3::new(0.3, -1.1, 0.2), 0.0)
                .life(1.1)
                .spin(1.5)
                .fade(0.2, 0.4),
        );
    }
    let fx = &mut painter.fx;
    fx.show(
        Mote::flat(Shape::Ring, at, radius)
            .colour(ICE)
            .cover(0.8)
            .alpha(0.6 * strength)
            .how([0.0, 0.25, 0.2, 1.0]),
    );
    fx.show(
        Mote::flat(Shape::Rune, at, radius * 0.98)
            .colour(colour)
            .cover(0.3)
            .alpha(0.6 * strength)
            .how([clock * 0.05, 1.1, 6.0, 0.0]),
    );
    for i in 0..11 {
        let out = around(scatter(i, 0.3));
        let far = radius * (0.38 + 0.56 * scatter(i, 5.7));
        let tall = (0.7 + 0.7 * scatter(i, 2.1)) * strength;
        let mut spike = Chip::new(Solid::Shard, at + out * far + Vec3::Y * tall * 0.4, 1.0)
            .flying(Vec3::Y + out * 0.4);
        spike.size = Vec3::new(0.26, 0.26, tall);
        spike.colour = ICE;
        spike.glow = 0.35;
        fx.show_chip(spike);
    }
    let high = 1.6 + 0.12 * (clock * 2.3).sin();
    let mut heart = Chip::new(Solid::Shard, at + Vec3::Y * high, 1.0);
    heart.turn = Quat::from_rotation_y(clock * 1.6) * Quat::from_rotation_x(-TAU / 4.0);
    heart.size = Vec3::new(0.55, 0.55, 1.2) * strength;
    heart.colour = ICE;
    heart.glow = 0.7;
    fx.show_chip(heart);
    fx.show(Mote::new(Shape::Glow, at + Vec3::Y * high, 1.1).colour(colour * 0.7 * strength));
}

/// Rings of wind that widen upwards and never stand still.
fn whirlwind(painter: &mut Painter, at: Vec3, radius: f32, strength: f32) {
    painter.fx.sound(Cue::VortexLoop, at);
    const RINGS: usize = 9;
    const HIGH: f32 = 4.2;
    let clock = painter.clock();
    let bend = |up: f32| around(clock * 0.45 + up * 0.4) * 0.5 * up;
    let wide = |up: f32| radius * (0.13 + 0.36 * up.powf(1.3));
    if painter.now_and_then(radius * 7.0) {
        // dust is drawn in over the ground
        let out = around(painter.fx.unit());
        let far = radius * painter.fx.between(0.5, 1.0);
        let round = out.cross(Vec3::Y);
        let size = painter.fx.between(0.45, 0.8);
        painter.fx.add(
            Mote::film(Film::Puff, at + out * far, size, 0.6)
                .colour(DUST)
                .alpha(0.55 * strength)
                .going(round * 4.0 - out * far * 1.2, 0.0)
                .fade(0.15, 0.5),
        );
    }
    let fx = &mut painter.fx;
    for i in 0..RINGS {
        let up = i as f32 / (RINGS - 1) as f32;
        let r = wide(up);
        let turn = (clock * (2.6 - 1.2 * up) + up * 0.7).fract();
        fx.show(
            Mote::plane(
                Shape::Ring,
                at + bend(up) + Vec3::Y * (0.12 + HIGH * up),
                Vec3::X * r,
                Vec3::NEG_Z * r,
            )
            .colour(GALE)
            .cover(0.8)
            .alpha(strength * (0.85 - 0.45 * up))
            .how([0.35, 0.30, 1.0 - turn, 0.86]),
        );
    }
    for i in 0..7 {
        let up = 0.1 + 0.8 * scatter(i, 1.3);
        let turn = clock * (1.9 - up) + scatter(i, 4.4);
        let place = at + bend(up) + around(turn) * wide(up) * 1.15 + Vec3::Y * HIGH * up;
        let mut piece = Chip::new(Solid::Stone, place, 0.16 + 0.16 * scatter(i, 7.9));
        piece.turn = Quat::from_euler(EulerRot::XYZ, clock * 8.0, i as f32, clock * 5.0);
        piece.colour = PAVING;
        fx.show_chip(piece);
    }
}

fn blades_circle(
    mut painter: Painter,
    build: Res<PlayerBuild>,
    heroes: Query<&Transform, (With<Hero>, Without<OrbitBlade>)>,
    blades: Query<&Transform, With<OrbitBlade>>,
) {
    let Ok(hero) = heroes.single() else {
        return;
    };
    let size = rank_size(build.skills[6]).sqrt();
    let centre = hero.translation.with_y(0.95);
    let fx = &mut painter.fx;
    if !blades.is_empty() {
        fx.sound(Cue::BladesLoop, centre);
    }
    for blade in &blades {
        let out = (blade.translation - centre).with_y(0.0);
        let along = out.cross(Vec3::Y);
        let mut edge = Chip::new(Solid::Shard, centre + out, 1.0).flying(along);
        edge.size = Vec3::new(0.30, 0.12, 1.5) * size;
        edge.colour = STEEL;
        edge.glow = 0.5;
        fx.show_chip(edge);
        // the air that it has just cut
        let r = out.length() + 0.12 * size;
        let turn = (-out.z.atan2(out.x) / TAU).rem_euclid(1.0);
        fx.show(
            Mote::plane(Shape::Ring, centre, Vec3::X * r, Vec3::NEG_Z * r)
                .colour(STEEL)
                .cover(0.5)
                .alpha(0.34)
                .how([1.0 - 0.32 * size / r, 0.0, turn, 0.13]),
        );
    }
}

fn wheels_spin(mut painter: Painter, wheels: Query<(&BloodWheel, &Transform)>) {
    let clock = painter.clock();
    for (wheel, at) in &wheels {
        let at = at.translation.with_y(0.85);
        painter.lamp(at, wheel.reach * 2.6, CRIMSON * 1.2);
        painter.fx.sound(Cue::WheelLoop, at);
        let fx = &mut painter.fx;
        for i in 0..6 {
            let out = around(i as f32 / 6.0 + clock * 2.7);
            let mut tooth = Chip::new(Solid::Shard, at + out * wheel.reach * 0.58, 1.0)
                .flying(out.cross(Vec3::Y) + out * 0.7);
            tooth.size = Vec3::new(0.22, 0.10, 0.85) * wheel.reach;
            tooth.colour = Vec3::new(0.95, 0.45, 0.45);
            tooth.glow = 0.55;
            fx.show_chip(tooth);
        }
        for (r, turn) in [(1.0, clock * 2.7), (0.72, clock * 2.7 + 0.5)] {
            let r = r * wheel.reach;
            fx.show(
                Mote::plane(Shape::Ring, at, Vec3::X * r, Vec3::NEG_Z * r)
                    .colour(CRIMSON)
                    .cover(0.5)
                    .how([0.55, 0.05, 1.0 - turn.fract(), 0.7]),
            );
        }
    }
}

/// A blade hangs over whoever is to be executed.
fn sentences_hang(
    mut painter: Painter,
    brands: Query<&ExecutionBrand>,
    foes: Query<(&Transform, Option<&Figure>)>,
) {
    let clock = painter.clock();
    let fx = &mut painter.fx;
    for brand in &brands {
        let Ok((at, figure)) = foes.get(brand.target) else {
            continue;
        };
        let tall = figure.map_or(2.0, |figure| figure.tall);
        let tip = at.translation + Vec3::Y * (tall * 1.12 + 0.55 + 0.10 * (clock * 4.0).sin());
        let mut blade = Chip::new(Solid::Shard, tip, 1.0).flying(Vec3::NEG_Y);
        blade.turn = Quat::from_rotation_y(clock * 2.0) * blade.turn;
        blade.size = Vec3::new(0.26, 0.10, 0.95);
        blade.colour = CRIMSON;
        blade.glow = 0.8;
        fx.show_chip(blade);
        fx.show(Mote::new(Shape::Glow, tip, 0.5).colour(CRIMSON * 0.9));
    }
}

/// The fire around the hero, as wide as it burns.
fn embers_circle(
    mut painter: Painter,
    build: Res<PlayerBuild>,
    vitals: Res<HeroVitals>,
    heroes: Query<&Transform, With<Hero>>,
) {
    let rank = build.skills[11];
    let (Some(radius), Ok(hero)) = (skill_effect_radius(11, rank), heroes.single()) else {
        return;
    };
    if rank == 0 || !vitals.can_act() {
        return;
    }
    let at = hero.translation.with_y(0.0);
    let colour = Vec3::new(1.0, 0.50, 0.09);
    let clock = painter.clock();
    painter.lamp(at + Vec3::Y * 0.7, radius * 1.4, colour * 0.6);
    painter.fx.sound(Cue::AuraLoop, at);
    // tongue beside tongue, and no two of them burn in step
    let tongues = (radius * TAU / 0.42) as usize;
    for i in 0..tongues {
        let own = scatter(i, 0.4);
        let sway = 0.006 * (clock * 2.3 + own * 40.0).sin();
        let foot = at + around(i as f32 / tongues as f32 + sway) * radius * (0.90 + 0.07 * own);
        let size = 0.80 + 0.45 * scatter(i, 3.1) + 0.08 * (clock * 5.0 + own * 30.0).sin();
        let mirror = if i % 2 == 0 { 1.0 } else { -1.0 };
        let mut tongue = Mote::film(Film::Fire, foot, size, FIRE_ROUND)
            .stretched(mirror, 1.0)
            .colour(colour);
        tongue.how.x = (clock / FIRE_ROUND + own).fract();
        painter.fx.show(tongue);
    }
    if painter.now_and_then(radius * 3.0) {
        let foot = at + around(painter.fx.unit()) * radius * 0.95;
        painter
            .fx
            .sparks(foot + Vec3::Y * 0.4, Vec3::Y, colour, 1, 0.5);
    }
}

fn waves_roll(mut painter: Painter, waves: Query<&TidalWave>) {
    let dt = painter.dt();
    let colour = colour_of(DamageElement::Tide);
    for wave in &waves {
        let front = wave.origin + wave.direction * wave.travelled;
        painter
            .fx
            .surge(front, wave.direction, wave.half_width, colour, dt);
    }
}

/// Everybody is in the care of the banner: gold light stands around its pole.
fn banners_shine(mut painter: Painter, banners: Query<(&OathBanner, &Transform)>) {
    let clock = painter.clock();
    for (banner, at) in &banners {
        let at = at.translation.with_y(0.0);
        let strength = (banner.remaining / 0.5).clamp(0.0, 1.0);
        painter.lamp(at + Vec3::Y * 2.0, 5.5, GOLD * 0.8 * strength);
        painter.fx.show(
            Mote::flat(Shape::Rune, at, 1.25)
                .colour(GOLD)
                .cover(0.3)
                .alpha(0.8 * strength)
                .how([clock * 0.08, 1.1, 8.0, 0.0]),
        );
        if painter.now_and_then(5.0) {
            let foot = at + around(painter.fx.unit()) * 0.9;
            painter.fx.add(
                Mote::new(Shape::Star, foot, 0.13)
                    .colour(GOLD)
                    .cover(0.4)
                    .going(Vec3::Y * 1.5, 0.2)
                    .life(1.0)
                    .fade(0.2, 0.5),
            );
        }
    }
}

pub(super) fn install(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (
            strikes_fall,
            zones_rage,
            blades_circle,
            wheels_spin,
            sentences_hang,
            embers_circle,
            waves_roll,
            banners_shine,
        )
            .in_set(Show),
    );
}
