//! Everything that flies, as it is seen. The rules move an entity from place to place; this gives it
//! a head, a tail and a light, and lets it leave from the weapon and not from the feet.
use super::{
    GameSession, HeroKind,
    bonds::DamageElement,
    figures::Figure,
    fx::{Chip, Fx, Mote, Shape, Show, Solid, colour_of, hot},
    stage::Stage,
};
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Arrow,
    /// Crackling ball.
    Spark,
    /// Splinter of ice.
    Shard,
    /// Soft ball with a tail.
    Orb,
    /// Spins flat through the air.
    Card,
    Sword,
    Boulder,
}

/// The sideways way from the weapon to the lane is made up in this time.
const SETTLES: f32 = 0.14;

#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Missile {
    pub(crate) kind: Kind,
    colour: Vec3,
    size: f32,
    age: f32,
    /// How far from its lane it starts.
    from: Vec3,
    /// How high above its lane it stays.
    lift: f32,
    last: Option<Vec3>,
    seed: f32,
}

impl Missile {
    pub(crate) fn new(kind: Kind, element: DamageElement, size: f32) -> Self {
        Self::coloured(kind, colour_of(element), size)
    }

    pub(crate) fn coloured(kind: Kind, colour: Vec3, size: f32) -> Self {
        Self {
            kind,
            colour,
            size,
            age: 0.0,
            from: Vec3::ZERO,
            lift: 0.0,
            last: None,
            seed: 0.0,
        }
    }

    /// The enemy's: all of them have the same angry orange.
    pub(crate) fn hostile(kind: Kind) -> Self {
        let size = if kind == Kind::Boulder { 1.0 } else { 0.9 };
        Self::coloured(kind, HOSTILE, size)
    }

    pub(crate) fn grown(mut self, by: f32) -> Self {
        self.size *= by;
        self
    }

    pub(crate) const fn colour(&self) -> Vec3 {
        self.colour
    }

    /// Starts at `muzzle` while the rules have it at `lane`.
    pub(crate) fn leaving(mut self, muzzle: Vec3, lane: Vec3) -> Self {
        self.lift = muzzle.y - lane.y;
        self.from = (muzzle - lane).with_y(0.0);
        self
    }

    pub(crate) fn seen_at(&self, lane: Vec3) -> Vec3 {
        let way = (1.0 - self.age / SETTLES).clamp(0.0, 1.0);
        lane + self.from * way + Vec3::Y * self.lift
    }
}

pub(crate) const HOSTILE: Vec3 = Vec3::new(1.0, 0.22, 0.03);

/// What each class shoots.
pub(crate) fn of_class(kind: HeroKind) -> Missile {
    let (shape, element, size) = match kind {
        HeroKind::StormSavant => (Kind::Spark, DamageElement::Storm, 1.0),
        HeroKind::EmberRanger => (Kind::Arrow, DamageElement::Flame, 1.0),
        HeroKind::SpiritKeeper => (Kind::Orb, DamageElement::Tide, 0.9),
        HeroKind::StarWagerer => (Kind::Card, DamageElement::Pure, 1.0),
        HeroKind::FrostOracle => (Kind::Shard, DamageElement::Frost, 1.0),
        HeroKind::GroveArtificer => (Kind::Arrow, DamageElement::Pure, 0.9),
        HeroKind::VoidReaper => (Kind::Orb, DamageElement::Arcane, 1.1),
        _ => (Kind::Orb, DamageElement::Physical, 0.9),
    };
    Missile::new(shape, element, size)
}

/// Where a shot leaves the figure that fires it.
pub(crate) fn muzzle(figure: Option<&Figure>, at: Vec3, direction: Vec3) -> Vec3 {
    match figure {
        Some(figure) if figure.tip != Vec3::ZERO => figure.tip,
        Some(figure) => {
            at + Vec3::Y * figure.tall * 0.58 + direction.with_y(0.0).normalize_or_zero() * 0.5
        }
        None => at + Vec3::Y * 1.2,
    }
}

fn draw(
    time: Res<Time>,
    session: Res<GameSession>,
    mut fx: ResMut<Fx>,
    mut stage: Option<ResMut<Stage>>,
    mut missiles: Query<(&Transform, &mut Missile)>,
) {
    let dt = if session.paused {
        0.0
    } else {
        time.delta_secs()
    };
    for (transform, mut missile) in &mut missiles {
        if missile.last.is_none() {
            missile.seed = fx.unit();
        }
        let at = missile.seen_at(transform.translation);
        let last = missile.last.unwrap_or(at);
        missile.age += dt;
        missile.last = Some(at);
        let way = at - last;
        let along = way.normalize_or(*transform.forward());
        paint(&mut fx, &missile, at, along, way.length(), dt);
        if missile.kind != Kind::Boulder
            && missile.colour != HOSTILE
            && let Some(stage) = stage.as_deref_mut()
        {
            stage.lamp(at, 1.8 * missile.size, missile.colour * 0.5);
        }
    }
}

fn paint(fx: &mut Fx, missile: &Missile, at: Vec3, along: Vec3, way: f32, dt: f32) {
    let Missile {
        kind,
        colour,
        size,
        age,
        seed,
        ..
    } = *missile;
    let glow = |radius: f32, power: f32| {
        Mote::new(Shape::Glow, at, radius * size)
            .colour(hot(colour) * power)
            .how([0.1, 0.0, 0.0, 0.0])
    };
    // the tail grows out of the hand and is never longer than the way flown
    let tail = |long: f32, half: f32, cover: f32| {
        let long = (long * size).min(age * 14.0 + 0.05);
        Mote::band(Shape::Streak, at - along * long, at, half * size)
            .colour(colour)
            .cover(cover)
            .front(0.7)
    };
    match kind {
        Kind::Arrow => {
            let mut arrow = Chip::new(Solid::Arrow, at, 0.95 * size).flying(along);
            arrow.colour = Vec3::new(0.80, 0.68, 0.48);
            fx.show_chip(arrow);
            fx.show(tail(1.5, 0.09, 0.35));
            fx.show(glow(0.26, 0.5));
        }
        Kind::Spark => {
            fx.show(glow(0.46, 0.75));
            fx.show(
                Mote::new(Shape::Burst, at, 0.42 * size)
                    .turned(age * 9.0 + seed * 6.0)
                    .colour(Vec3::splat(1.0).lerp(colour, 0.25) * 1.5)
                    .how([7.0, (age * 24.0).floor() + seed, 0.0, 0.0]),
            );
            fx.show(tail(1.3, 0.14, 0.4));
            if fx.unit() < dt * 26.0 {
                let to = at + fx.anywhere() * 0.55 * size;
                fx.bolt(at, to, 0.06, colour, 0.09);
            }
        }
        Kind::Shard => {
            let mut splinter = Chip::new(Solid::Shard, at, 0.62 * size).flying(along);
            splinter.colour = Vec3::new(0.62, 0.86, 1.0);
            splinter.glow = 0.55;
            fx.show_chip(splinter);
            fx.show(tail(1.2, 0.12, 0.35));
            fx.show(glow(0.36, 0.45));
        }
        Kind::Orb => {
            fx.show(glow(0.42, 0.9));
            fx.show(
                Mote::new(Shape::Glow, at, 0.17 * size)
                    .colour(Vec3::splat(1.8))
                    .how([0.6, 0.0, 0.0, 0.0])
                    .front(0.9),
            );
            fx.show(tail(1.25, 0.17, 0.4));
        }
        Kind::Card => {
            let mut card = Chip::new(Solid::Coin, at, 0.42 * size);
            card.turn = Quat::from_rotation_y(age * 26.0) * Quat::from_rotation_x(1.2);
            card.size = Vec3::new(0.34, 0.50, 0.10) * size;
            card.colour = Vec3::new(0.95, 0.90, 0.78);
            card.glow = 0.25;
            fx.show_chip(card);
            fx.show(tail(1.2, 0.10, 0.4));
            fx.show(glow(0.3, 0.5));
        }
        Kind::Sword => {
            let mut blade = Chip::new(Solid::Shard, at, 1.0).flying(along);
            blade.size = Vec3::new(0.16, 0.16, 1.15) * size;
            blade.colour = Vec3::new(0.86, 0.92, 1.0);
            blade.glow = 0.5;
            fx.show_chip(blade);
            fx.show(tail(2.0, 0.13, 0.4));
        }
        Kind::Boulder => {
            let mut stone = Chip::new(Solid::Stone, at, 0.55 * size);
            stone.turn = Quat::from_euler(EulerRot::XYZ, age * 5.0, seed * 6.0, age * 3.5);
            stone.colour = Vec3::new(0.40, 0.33, 0.28);
            fx.show_chip(stone);
            if way > 0.0 && fx.unit() < dt * 22.0 {
                fx.smoke(at, 0.32, 1, Vec3::new(0.52, 0.42, 0.33), 0.5);
            }
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, draw.in_set(Show));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_leaves_the_weapon_and_settles_on_its_lane() {
        let lane = Vec3::new(1.0, 0.25, 2.0);
        let muzzle = Vec3::new(1.4, 1.3, 1.7);
        let mut missile = Missile::new(Kind::Orb, DamageElement::Storm, 1.0).leaving(muzzle, lane);
        assert!(missile.seen_at(lane).distance(muzzle) < 1e-5);
        missile.age = SETTLES;
        assert!(missile.seen_at(lane).distance(lane.with_y(1.3)) < 1e-5);
    }
}
