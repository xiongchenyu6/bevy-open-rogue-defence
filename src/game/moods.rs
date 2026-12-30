//! What the rules did to somebody, seen on his body: ice holds him, he burns, he staggers, a small
//! shield over his head says that he is more than one of the horde. Nothing here changes a rule.
use super::{
    BossEnemy, ChallengeKind, EliteAffix, Enemy, GameSession, Hero, HeroVitals, TrialEnemy,
    archive::ArchiveEcho,
    bonds::DamageElement,
    bosses::Stand,
    combat::EliteAffixKind,
    encounter_bosses::EncounterBoss,
    figures::{Animate, Figure},
    fx::{Chip, Crest, Mote, Painter, Shape, Show, Solid, colour_of},
    skills::{SkillRuntime, infection::Infection},
    stage::{RIGHT, UP},
};
use bevy::{platform::collections::HashMap, prelude::*};
use std::f32::consts::TAU;

const ICE: Vec3 = Vec3::new(0.62, 0.86, 1.0);
const FLAME: Vec3 = Vec3::new(1.0, 0.36, 0.06);
const WATER: Vec3 = Vec3::new(0.10, 0.42, 0.50);
const PLAGUE: Vec3 = Vec3::new(0.34, 0.95, 0.12);
const STEEL: Vec3 = Vec3::new(0.45, 0.66, 1.0);
const GOLD: Vec3 = Vec3::new(1.0, 0.70, 0.20);
/// Who was sent by the tower, and the echo of a hero of old.
const VIOLET: Vec3 = Vec3::new(0.66, 0.32, 1.0);
const LIFE: Vec3 = Vec3::new(0.86, 0.10, 0.06);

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
            PLAGUE.extend(0.40)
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

/// The line around the hero, and nobody else has one like it.
pub(crate) const CREAM: Vec3 = Vec3::new(1.0, 0.94, 0.80);

/// The little shield over the head of somebody who is more than one of the horde: its sign says
/// what he does, its colour whose he is.
fn crest(
    affix: Option<&EliteAffix>,
    elite: bool,
    trial: Option<ChallengeKind>,
    echo: bool,
) -> Option<(Crest, Vec3)> {
    match trial {
        Some(ChallengeKind::Gold) => return Some((Crest::Bars, GOLD)),
        Some(ChallengeKind::Tower) => return Some((Crest::Up, VIOLET)),
        None => {}
    }
    if echo {
        return Some((Crest::Ring, VIOLET));
    }
    let Some(affix) = affix else {
        return elite.then_some((Crest::Up, GOLD));
    };
    Some(match affix.kind() {
        EliteAffixKind::Frenzy => (Crest::Up, Vec3::new(1.0, 0.10, 0.10)),
        EliteAffixKind::Bulwark => (Crest::Ring, STEEL),
        EliteAffixKind::Volatile => (Crest::Burst, Vec3::new(1.0, 0.42, 0.05)),
        EliteAffixKind::Regeneration => (Crest::Cross, Vec3::new(0.24, 0.90, 0.30)),
        EliteAffixKind::Commander => (Crest::Bars, Vec3::new(1.0, 0.94, 0.80)),
        EliteAffixKind::YellowSign => (Crest::Burst, Vec3::new(1.0, 0.92, 0.15)),
        EliteAffixKind::Brood => (Crest::Bars, Vec3::new(0.85, 0.25, 0.75)),
        EliteAffixKind::Siege => (Crest::Down, Vec3::new(1.0, 0.62, 0.30)),
    })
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
        Has<ArchiveEcho>,
    )>,
) {
    let beat = (session.elapsed * 5.0).sin() * 0.5 + 0.5;
    for (entity, enemy, mut figure, infected, affix, boss, echo) in &mut foes {
        Plight::of(&runtime, entity, infected).wear(&mut figure);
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
    let bright = if safe { 1.0 + 0.9 * beat } else { 1.0 };
    figure.edge = (CREAM * bright).extend(0.92);
}

/// A light goes with the hero wherever he is, and smoke gets out of the way of him and of whoever
/// leads the enemy.
fn stand_out(
    mut painter: Painter,
    vitals: Res<HeroVitals>,
    heroes: Query<(&Transform, &Figure), With<Hero>>,
    leaders: Query<
        (&Transform, &Figure),
        (With<Enemy>, Or<(With<BossEnemy>, With<EncounterBoss>)>),
    >,
) {
    if vitals.alive
        && let Ok((at, figure)) = heroes.single()
        && !figure.fallen()
    {
        let at = at.translation;
        painter.make_room(at + Vec3::Y * figure.tall * 0.5, figure.tall * 0.72);
        let fx = &mut painter.fx;
        fx.show(
            Mote::flat(Shape::Glow, at, 1.5)
                .colour(CREAM * 0.55)
                .cover(0.2)
                .alpha(0.75)
                .how([0.35, 0.0, 0.0, 0.0]),
        );
        fx.show(
            Mote::flat(Shape::Ring, at, 0.92)
                .colour(CREAM * 1.6)
                .cover(0.8)
                .how([0.90, 0.0, 0.0, 1.0]),
        );
    }
    for (at, figure) in &leaders {
        painter.make_room(
            at.translation + Vec3::Y * figure.tall * 0.5,
            figure.tall * 0.62,
        );
    }
}

/// What somebody has left and had a moment ago, over his head, beside his little shield.
fn badge(
    painter: &mut Painter,
    head: Vec3,
    life: Option<(f32, f32)>,
    crest: Option<(Crest, Vec3)>,
) {
    const HALF: Vec2 = Vec2::new(0.62, 0.085);
    let fx = &mut painter.fx;
    let mut aside = 0.0;
    if let Some((left, before)) = life {
        let middle = if crest.is_some() { 0.16 } else { 0.0 };
        aside = middle - HALF.x - 0.10;
        fx.show(
            Mote::plane(
                Shape::Bar,
                head + RIGHT * middle,
                RIGHT * HALF.x,
                UP * HALF.y,
            )
            .colour(LIFE)
            .cover(1.0)
            .how([left, before, 0.0, 0.0])
            .front(4.0),
        );
    }
    if let Some((sign, colour)) = crest {
        fx.show(
            Mote::new(Shape::Crest, head + RIGHT * aside, 0.27)
                .colour(colour)
                .cover(1.0)
                .how([sign as u32 as f32, 0.0, 0.0, 0.0])
                .front(4.1),
        );
    }
}

/// The things that hang on them.
#[expect(clippy::type_complexity, reason = "everything that can hang on a foe")]
fn show(
    mut painter: Painter,
    runtime: Res<SkillRuntime>,
    vitals: Res<HeroVitals>,
    foes: Query<(
        Entity,
        &Transform,
        &Figure,
        &Enemy,
        Has<Infection>,
        Option<&EliteAffix>,
        Option<&TrialEnemy>,
        (
            Has<ArchiveEcho>,
            Has<BossEnemy>,
            Has<EncounterBoss>,
            Option<&Stand>,
        ),
    )>,
    heroes: Query<(&Transform, &Figure), With<Hero>>,
    mut wounds: Local<HashMap<Entity, f32>>,
) {
    let clock = painter.clock();
    let heals = 1.0 - (-painter.dt() * 5.0).exp();
    wounds.retain(|entity, _| foes.contains(*entity));
    for (entity, at, figure, enemy, infected, affix, trial, (echo, boss, lord, stand)) in &foes {
        let plight = Plight::of(&runtime, entity, infected);
        let (at, tall) = (at.translation.with_y(0.0), figure.tall);
        let crest = crest(affix, enemy.elite, trial.map(|trial| trial.kind), echo);
        // the life of a boss is written at the top of the picture
        if (crest.is_some() || lord) && !boss {
            let left = (enemy.hp / enemy.max_hp.max(1.0)).clamp(0.0, 1.0);
            let before = wounds.entry(entity).or_insert(left);
            *before = before.lerp(left, heals).max(left);
            // the challengers of a trial come as a crowd: the sign is enough
            let life = trial.is_none().then_some((left, *before));
            badge(
                &mut painter,
                at + Vec3::Y * (tall * 1.05 + 0.35),
                life,
                crest,
            );
        }
        if plight != Plight::default() {
            hang(&mut painter, plight, at, tall);
        }
        if affix.is_some_and(EliteAffix::shield_active)
            || stand.is_some_and(|stand| stand.holds(enemy))
        {
            painter.fx.show(
                Mote::new(Shape::Ring, at + Vec3::Y * tall * 0.52, tall * 0.62)
                    .colour(STEEL)
                    .cover(0.4)
                    .alpha(0.7)
                    .how([0.88, 0.0, (clock * 0.3).fract(), 1.0]),
            );
        }
        if affix.is_some_and(|affix| affix.kind() == EliteAffixKind::Commander) {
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
    if plight.infected && painter.now_and_then(5.0) {
        let up = Vec3::Y * tall * painter.fx.between(0.3, 0.8);
        let aside = painter.fx.anywhere().with_y(0.0) * 0.2 * tall;
        painter.fx.add(
            Mote::new(Shape::Glow, at + up + aside, 0.09)
                .colour(PLAGUE)
                .cover(0.9)
                .weight(7.0)
                .life(0.45),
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
        .add_systems(PostUpdate, (stand_out, show).in_set(Show));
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
    fn everybody_who_is_not_one_of_many_wears_a_shield_of_his_own() {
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
        let worn: Vec<_> = kinds
            .iter()
            .filter_map(|kind| crest(Some(&EliteAffix::new(*kind)), true, None, false))
            .collect();
        assert_eq!(worn.len(), kinds.len());
        for (i, (sign, colour)) in worn.iter().enumerate() {
            for (other, tone) in &worn[..i] {
                assert!(
                    sign != other || colour.distance(*tone) > 0.3,
                    "{sign:?} {colour} and {tone}"
                );
            }
        }
        assert_eq!(crest(None, false, None, false), None, "one of many");
    }
}
