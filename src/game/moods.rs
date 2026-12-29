//! What the rules did to somebody, seen on his body: ice holds him, he burns, he staggers, a line
//! of colour around him says that he is more than one of the horde. Nothing here changes a rule.
use super::{
    BossEnemy, ChallengeKind, EliteAffix, Enemy, GameSession, Hero, HeroVitals, TrialEnemy,
    archive::ArchiveEcho,
    bonds::DamageElement,
    combat::EliteAffixKind,
    figures::{Animate, Figure},
    fx::{Chip, Film, Mote, Painter, Shape, Show, Solid, colour_of},
    skills::{SkillRuntime, infection::Infection},
};
use bevy::prelude::*;
use std::f32::consts::TAU;

const ICE: Vec3 = Vec3::new(0.62, 0.86, 1.0);
const FLAME: Vec3 = Vec3::new(1.0, 0.36, 0.06);
const WATER: Vec3 = Vec3::new(0.10, 0.42, 0.50);
const PLAGUE: Vec3 = Vec3::new(0.34, 0.95, 0.12);
const STEEL: Vec3 = Vec3::new(0.45, 0.66, 1.0);
const GOLD: Vec3 = Vec3::new(1.0, 0.70, 0.20);
/// Who was sent by the tower, and the echo of a hero of old.
const VIOLET: Vec3 = Vec3::new(0.66, 0.32, 1.0);
/// Whoever leads the enemy.
const DOOM: Vec3 = Vec3::new(1.0, 0.22, 0.04);

/// What holds somebody at the moment.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Plight {
    frozen: bool,
    stunned: bool,
    slowed: bool,
    burning: bool,
    wet: bool,
    sealed: bool,
    infected: bool,
}

impl Plight {
    fn of(runtime: &SkillRuntime, who: Entity, infected: bool) -> Self {
        Self {
            frozen: runtime.is_frozen(who),
            stunned: runtime.is_stunned(who),
            slowed: runtime.is_slowed(who),
            burning: runtime.is_burning(who),
            wet: runtime.is_wet(who),
            sealed: runtime.has_seal(who),
            infected,
        }
    }

    /// Colour over the skin; the strongest hold wins.
    fn tint(self) -> Vec4 {
        if self.frozen {
            ICE.extend(0.62)
        } else if self.infected {
            PLAGUE.extend(0.28)
        } else if self.slowed {
            ICE.extend(0.26)
        } else if self.burning {
            FLAME.extend(0.16)
        } else if self.wet {
            WATER.extend(0.24)
        } else {
            Vec4::ZERO
        }
    }

    /// In both cases the rules have cancelled the blow that was on its way; ice also stops the
    /// body where it is.
    fn wear(self, figure: &mut Figure) {
        figure.tint = self.tint();
        if self.frozen || self.stunned {
            figure.give_up();
        }
        figure.tempo = if self.frozen { 0.0 } else { 1.0 };
        figure.calm = (self.stunned && figure.look.person()).then_some("dizzy");
    }
}

/// The ink around everybody of the horde has blood in it.
const HOSTILE: Vec4 = Vec4::new(0.34, 0.03, 0.015, 0.55);

/// The line of colour around a foe, and how much of it.
fn rank(
    affix: Option<&EliteAffix>,
    elite: bool,
    boss: bool,
    trial: Option<ChallengeKind>,
    echo: bool,
    beat: f32,
) -> Vec4 {
    if boss {
        return DOOM.extend(0.55 + 0.15 * beat);
    }
    match trial {
        Some(ChallengeKind::Gold) => return GOLD.extend(0.8),
        Some(ChallengeKind::Tower) => return VIOLET.extend(0.7),
        None => {}
    }
    if echo {
        return VIOLET.extend(0.8);
    }
    let Some(affix) = affix else {
        return if elite { GOLD.extend(0.6) } else { HOSTILE };
    };
    match affix.kind() {
        EliteAffixKind::Frenzy => Vec3::new(1.0, 0.10, 0.10).extend(0.75),
        EliteAffixKind::Bulwark => STEEL.extend(if affix.shield_active() { 0.95 } else { 0.55 }),
        EliteAffixKind::Volatile => Vec3::new(1.0, 0.45, 0.05).extend(0.5 + 0.4 * beat),
        EliteAffixKind::Regeneration => Vec3::new(0.28, 1.0, 0.34).extend(0.6),
        EliteAffixKind::Commander => GOLD.extend(0.85),
        EliteAffixKind::YellowSign => Vec3::new(1.0, 0.95, 0.15).extend(0.7),
        EliteAffixKind::Brood => Vec3::new(0.85, 0.25, 0.75).extend(0.65),
        EliteAffixKind::Siege => Vec3::new(1.0, 0.82, 0.62).extend(0.65),
    }
}

fn foes_wear(
    runtime: Res<SkillRuntime>,
    session: Res<GameSession>,
    mut foes: Query<(
        Entity,
        &Enemy,
        &mut Figure,
        Has<Infection>,
        Option<&EliteAffix>,
        Has<BossEnemy>,
        Option<&TrialEnemy>,
        Has<ArchiveEcho>,
    )>,
) {
    let beat = (session.elapsed * 5.0).sin() * 0.5 + 0.5;
    for (entity, enemy, mut figure, infected, affix, boss, trial, echo) in &mut foes {
        Plight::of(&runtime, entity, infected).wear(&mut figure);
        let trial = trial.map(|trial| trial.kind);
        figure.edge = rank(affix, enemy.elite, boss, trial, echo, beat);
        figure.ghost = if echo { 0.3 } else { 0.0 };
        figure.glow = match affix {
            // it is about to burst
            Some(affix) if affix.is_volatile_pending() => 3.0 + 2.0 * beat,
            Some(_) => 1.5,
            None if boss || enemy.elite => 1.5,
            None => 1.0,
        };
    }
}

fn hero_wears(
    session: Res<GameSession>,
    vitals: Res<HeroVitals>,
    mut heroes: Query<&mut Figure, With<Hero>>,
) {
    let Ok(mut figure) = heroes.single_mut() else {
        return;
    };
    Plight {
        stunned: vitals.alive && vitals.stunned_remaining > 0.0,
        ..Plight::default()
    }
    .wear(&mut figure);
    // he is easy to find in any crowd, and he shines while nothing can hurt him
    let safe = vitals.invulnerable_remaining > 0.0;
    let beat = (session.elapsed * 14.0).sin() * 0.5 + 0.5;
    let colour = super::hero::colour(vitals.kind);
    figure.edge = colour.extend(if safe { 0.6 + 0.4 * beat } else { 0.45 });
}

/// The things that hang on them.
fn show(
    mut painter: Painter,
    runtime: Res<SkillRuntime>,
    vitals: Res<HeroVitals>,
    foes: Query<
        (
            Entity,
            &Transform,
            &Figure,
            Has<Infection>,
            Option<&EliteAffix>,
        ),
        With<Enemy>,
    >,
    heroes: Query<(&Transform, &Figure), With<Hero>>,
) {
    let clock = painter.clock();
    for (entity, at, figure, infected, affix) in &foes {
        let plight = Plight::of(&runtime, entity, infected);
        let (at, tall) = (at.translation.with_y(0.0), figure.tall);
        if plight != Plight::default() {
            hang(&mut painter, plight, at, tall);
        }
        let Some(affix) = affix else {
            continue;
        };
        if affix.shield_active() {
            painter.fx.show(
                Mote::new(Shape::Ring, at + Vec3::Y * tall * 0.52, tall * 0.62)
                    .colour(STEEL)
                    .cover(0.4)
                    .alpha(0.7)
                    .how([0.88, 0.0, (clock * 0.3).fract(), 1.0]),
            );
        }
        if affix.kind() == EliteAffixKind::Commander {
            painter.fx.show(
                Mote::flat(Shape::Rune, at, 1.5)
                    .colour(GOLD)
                    .cover(0.3)
                    .alpha(0.6)
                    .how([clock * 0.1, 1.1, 5.0, 0.0]),
            );
        }
    }
    if vitals.alive
        && vitals.stunned_remaining > 0.0
        && let Ok((at, figure)) = heroes.single()
    {
        stars(&mut painter, at.translation, figure.tall);
    }
}

fn hang(painter: &mut Painter, plight: Plight, at: Vec3, tall: f32) {
    if plight.frozen {
        for i in 0..5 {
            let turn = i as f32 / 5.0 * TAU + at.x;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            let long = (0.5 + 0.3 * (i as f32 * 1.7 + at.z).sin().abs()) * tall.sqrt();
            let foot = at + out * 0.26 * tall + Vec3::Y * long * 0.32;
            let mut spike = Chip::new(Solid::Shard, foot, 1.0).flying(Vec3::Y + out * 0.45);
            spike.size = Vec3::new(0.2, 0.2, long);
            spike.colour = ICE;
            spike.glow = 0.35;
            painter.fx.show_chip(spike);
        }
    }
    if plight.stunned && !plight.frozen {
        stars(painter, at, tall);
    }
    if plight.burning && painter.now_and_then(6.0) {
        let up = Vec3::Y * tall * painter.fx.between(0.1, 0.7);
        let aside = painter.fx.anywhere() * 0.16 * tall;
        let size = 0.36 * tall;
        painter.fx.flame(at + up + aside, size, FLAME, 0.42);
    }
    if plight.infected && painter.now_and_then(3.5) {
        let up = Vec3::Y * tall * painter.fx.between(0.2, 0.7);
        painter.fx.add(
            Mote::film(Film::Wisp, at + up, 0.5 * tall, 0.9)
                .colour(PLAGUE)
                .alpha(0.7)
                .fade(0.15, 0.5),
        );
    }
    if plight.wet && painter.now_and_then(4.0) {
        let up = Vec3::Y * tall * painter.fx.between(0.3, 0.8);
        let aside = painter.fx.anywhere().with_y(0.0) * 0.18 * tall;
        painter.fx.add(
            Mote::new(Shape::Glow, at + up + aside, 0.07)
                .colour(ICE)
                .cover(0.6)
                .weight(9.0)
                .life(0.35),
        );
    }
    if plight.sealed && painter.now_and_then(2.2) {
        let (a, b) = (painter.fx.anywhere(), painter.fx.anywhere());
        let chest = at + Vec3::Y * tall * 0.5;
        let storm = colour_of(DamageElement::Storm);
        let reach = 0.42 * tall;
        painter
            .fx
            .bolt(chest + a * reach, chest + b * reach, 0.07, storm, 0.16);
    }
}

/// They circle over a head that has been hit too hard.
fn stars(painter: &mut Painter, at: Vec3, tall: f32) {
    let clock = painter.clock();
    for i in 0..3 {
        let turn = clock * 5.0 + i as f32 / 3.0 * TAU;
        let out = Vec3::new(turn.cos(), 0.0, turn.sin()) * 0.24 * tall;
        let star = Mote::new(
            Shape::Star,
            at.with_y(0.0) + Vec3::Y * tall * 1.06 + out,
            0.17,
        );
        painter.fx.show(
            star.colour(Vec3::new(1.0, 0.86, 0.30) * 1.4)
                .cover(0.6)
                .turned(clock * 3.0)
                .front(0.6),
        );
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, (foes_wear, hero_wears).before(Animate))
        .add_systems(PostUpdate, show.in_set(Show));
}

#[cfg(test)]
mod tests {
    use super::super::figures::cast;
    use super::*;

    #[test]
    fn ice_stops_the_body_and_whoever_is_held_drops_his_blow() {
        let mut figure = Figure::new(cast::look("gnawling"));
        let frozen = Plight {
            frozen: true,
            wet: true,
            ..Plight::default()
        };
        figure.strike(0, 0.4, Vec2::X);
        frozen.wear(&mut figure);
        assert_eq!((figure.tempo, figure.tint), (0.0, ICE.extend(0.62)));
        assert!(!figure.striking(), "the rules have cancelled it");
        let stunned = Plight {
            stunned: true,
            ..Plight::default()
        };
        figure.strike(0, 0.4, Vec2::X);
        stunned.wear(&mut figure);
        assert_eq!(figure.tempo, 1.0, "he sways");
        assert!(!figure.striking());
        Plight::default().wear(&mut figure);
        assert_eq!((figure.tempo, figure.tint), (1.0, Vec4::ZERO));
        assert_eq!(figure.calm, None);
    }

    #[test]
    fn everybody_who_is_not_one_of_many_has_a_line_of_his_own() {
        let kinds = [
            EliteAffixKind::Frenzy,
            EliteAffixKind::Bulwark,
            EliteAffixKind::Volatile,
            EliteAffixKind::Regeneration,
            EliteAffixKind::Commander,
            EliteAffixKind::YellowSign,
            EliteAffixKind::Brood,
            EliteAffixKind::Siege,
        ];
        let lines: Vec<_> = kinds
            .map(|kind| rank(Some(&EliteAffix::new(kind)), true, false, None, false, 0.5))
            .to_vec();
        for (i, a) in lines.iter().enumerate() {
            assert!(a.w > 0.4);
            for b in &lines[..i] {
                assert!(a.truncate().distance(b.truncate()) > 0.15, "{a} and {b}");
            }
        }
        assert_eq!(rank(None, false, false, None, false, 0.5), HOSTILE);
    }
}
