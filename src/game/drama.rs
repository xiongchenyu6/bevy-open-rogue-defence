//! What happened, acted out. The rules leave messages and traces behind them; here they become
//! blows, reeling bodies, falls and the light of what struck.
use super::{
    BattleCamera, BossEnemy, EnemyAttackCue, EnemyAttackKind, GameSession, HERO_RESPAWN_POSITION,
    Hero, HeroVitals,
    basic_attacks::weapon,
    combat::{CombatSet, SurvivalSet},
    deeds::{Deeds, Watch},
    encounter_bosses::EncounterBoss,
    figures::{Corpse, Figure},
    fx::{DUST, Film, Fx, Mote, Painter, Shape, Show, Struck, colour_of, hot},
    hit_feedback::{HitEvent, HitFeedback, HitFeedbackSet, HitStop, HitWeight},
};
use bevy::{platform::collections::HashMap, prelude::*};

/// So many hits are painted in one frame; the others only bend their victims.
const PAINTED: usize = 12;
const BLOOD: Vec3 = Vec3::new(1.0, 0.16, 0.08);
/// What burns inside the enemy.
const EMBER: Vec3 = Vec3::new(1.0, 0.32, 0.05);

fn hero_acts(
    deeds: Res<Deeds>,
    vitals: Res<HeroVitals>,
    feedback: Res<HitFeedback>,
    mut fx: ResMut<Fx>,
    mut heroes: Query<(&Transform, &mut Figure), With<Hero>>,
    mut blows: Local<usize>,
    mut slides: Local<bool>,
) {
    let Ok((at, mut figure)) = heroes.single_mut() else {
        return;
    };
    let at = at.translation;
    fx.hero = at;
    if figure.fallen() {
        return;
    }
    let colour = super::hero::colour(vitals.kind);
    if let Some(target) = deeds.ultimate {
        let cast = figure.look.cast;
        figure.aim((target - at).xz());
        figure.play(cast);
        fx.sign(at, 1.9, colour, 0.9);
        fx.shock(at, 2.2, colour);
        fx.flare(at + Vec3::Y * 1.6, 7.0, colour * 2.2, 0.7);
    } else if let Some(way) = deeds.dodge {
        let from = at - way;
        if !*slides {
            figure.play("dodge");
            fx.dust(from, 0.6, 4);
        }
        for i in 0..5 {
            let up = Vec3::Y * (0.35 + i as f32 * 0.38);
            fx.add(
                Mote::band(Shape::Trail, from + up, at + up, 0.16)
                    .colour(colour)
                    .cover(0.4)
                    .how([1.0, 0.0, i as f32 * 0.37, 0.0])
                    .life(0.28)
                    .fade(0.0, 0.8),
            );
        }
    } else if let Some(blow) = deeds.blow {
        *blows += 1;
        figure.strike(*blows, blow.contact, blow.direction.xz());
    } else if let Some((_, target)) = deeds.spell
        && !figure.acting()
    {
        let cast = figure.look.cast;
        figure.aim((target - at).xz());
        figure.gesture(cast);
        let hand = figure.tip;
        fx.flash(hand, Vec3::Y, 0.55, colour, 0.0);
    }
    *slides = deeds.dodge.is_some();
    if feedback.hero_hurt() {
        let push = feedback.hero_push();
        figure.struck(push.xz(), 0.9, BLOOD);
        let chest = at + Vec3::Y * figure.tall * 0.55 - push * 0.3;
        fx.flash(chest, push, 0.95, BLOOD, 0.6);
        fx.sparks(chest, push + Vec3::Y * 0.4, BLOOD, 5, 0.9);
    }
}

fn foes_act(
    mut cues: MessageReader<EnemyAttackCue>,
    mut fx: ResMut<Fx>,
    mut figures: Query<&mut Figure>,
) {
    for cue in cues.read() {
        let way = (cue.target - cue.origin).xz();
        let Ok(mut figure) = figures.get_mut(cue.source) else {
            continue;
        };
        match cue.kind {
            EnemyAttackKind::Heal => {
                let cast = figure.look.cast;
                figure.gesture(cast);
                fx.mend(cue.target, 0.7, 4);
            }
            EnemyAttackKind::Burst => figure.conjure(cue.contact, way),
            _ => {
                let which = fx.unit() * 8.0;
                figure.strike(which as usize, cue.contact, way);
            }
        }
    }
}

/// The blade leaves a ribbon where it really was.
fn blade_cuts(
    mut painter: Painter,
    vitals: Res<HeroVitals>,
    heroes: Query<&Figure, With<Hero>>,
    mut last: Local<Option<[Vec3; 2]>>,
) {
    let now = heroes
        .single()
        .ok()
        .filter(|figure| weapon(vitals.kind).melee() && figure.cuts())
        // the ribbon hangs on the outer half of the weapon
        .map(|figure| [figure.grip.lerp(figure.tip, 0.4), figure.tip]);
    if let (Some(before), Some(now)) = (*last, now)
        && painter.dt() > 0.0
        && before[1].distance(now[1]) < 4.0
    {
        let colour = super::hero::colour(vitals.kind);
        painter.fx.add(
            Mote::ribbon(before, now)
                .colour(Vec3::ONE.lerp(colour, 0.45) * 1.2)
                .cover(0.6)
                .change([0.9, 0.9, 0.0, 0.0])
                .life(0.17)
                .fade(0.0, 0.8)
                .front(0.3),
        );
    }
    *last = now;
}

/// So long the picture stays with a boss that comes, on the clock on the wall, and so fast the
/// battle goes on meanwhile.
const ENTRANCE: (f32, f32) = (2.3, 0.35);

/// The picture goes down the road to meet a boss, and comes back.
fn bosses_enter(
    time: Res<Time<Real>>,
    session: Res<GameSession>,
    mut fx: ResMut<Fx>,
    mut stop: ResMut<HitStop>,
    mut new: Query<
        (&Transform, &mut Figure, &BossEnemy),
        (Added<BossEnemy>, Without<EncounterBoss>),
    >,
    mut cameras: Query<&mut BattleCamera>,
    mut left: Local<f32>,
) {
    for (at, mut figure, boss) in &mut new {
        *left = ENTRANCE.0;
        stop.slow(ENTRANCE.0, ENTRANCE.1);
        let cast = figure.look.cast;
        figure.play(cast);
        let colour = super::bosses::COLOURS[usize::from(boss.index.min(4))];
        let at = at.translation.with_y(0.0);
        fx.ring_of_dust(at, 6.0, DUST);
        fx.shock(at, 6.0, colour);
        fx.flare(at + Vec3::Y * 2.5, 9.0, colour * 2.0, 1.2);
        for mut camera in &mut cameras {
            camera.visit = Some(at);
        }
    }
    if *left > 0.0 {
        *left -= time.delta_secs();
        if *left <= 0.0 || session.finished {
            *left = 0.0;
            for mut camera in &mut cameras {
                camera.visit = None;
            }
        }
    }
}

/// How much of a hit is seen.
fn power(event: &HitEvent) -> f32 {
    let weight = match event.weight {
        HitWeight::Normal => 0.55,
        HitWeight::Elite => 0.8,
        HitWeight::Boss => 1.0,
    };
    weight * if event.critical { 1.8 } else { 1.0 } + if event.killed { 0.3 } else { 0.0 }
}

fn hits_land(
    feedback: Res<HitFeedback>,
    session: Res<GameSession>,
    mut fx: ResMut<Fx>,
    mut figures: Query<&mut Figure>,
    mut order: Local<Vec<usize>>,
) {
    if session.finished {
        return;
    }
    let events = feedback.events();
    order.clear();
    order.extend(0..events.len());
    order.sort_by(|a, b| power(&events[*b]).total_cmp(&power(&events[*a])));
    for (rank, i) in order.iter().enumerate() {
        let event = &events[*i];
        let power = power(event);
        let colour = colour_of(event.element);
        let mut tall = 1.8;
        if let Ok(mut figure) = figures.get_mut(event.target) {
            tall = figure.tall;
            // the heavier it is, the less it gives way
            let gives = match event.weight {
                HitWeight::Normal => 1.0,
                HitWeight::Elite => 0.6,
                HitWeight::Boss => 0.25,
            };
            figure.struck(
                event.direction.xz(),
                gives * power.min(1.4),
                Vec3::ONE.lerp(colour, 0.35),
            );
            if event.critical || event.weight != HitWeight::Normal && event.killed {
                figure.stop_short(0.07);
            }
        }
        if rank < PAINTED {
            let chest = event.position + Vec3::Y * tall * 0.52 - event.direction * 0.2;
            fx.hit(chest, event.direction, event.element, power);
            if event.critical {
                fx.flare(chest, 3.6, colour * 1.4, 0.18);
            }
        }
        // a shield has caught the others
        if event.amount > 0.0 {
            let head = event.position + Vec3::Y * tall * 1.02;
            fx.number(
                event.amount,
                Struck {
                    who: event.target,
                    at: head,
                    colour,
                    great: event.critical,
                    lord: event.weight == HitWeight::Boss,
                },
            );
        }
    }
}

fn bodies_fall(
    feedback: Res<HitFeedback>,
    mut fx: ResMut<Fx>,
    heroes: Query<&Transform, (With<Hero>, Without<Corpse>)>,
    mut fallen: Query<(Entity, &Transform, &mut Figure), Added<Corpse>>,
) {
    if fallen.is_empty() {
        return;
    }
    let pushes: HashMap<Entity, (Vec3, HitWeight)> = feedback
        .events()
        .iter()
        .filter(|event| event.killed)
        .map(|event| (event.target, (event.direction, event.weight)))
        .collect();
    let hero = heroes.single().map_or(Vec3::ZERO, |hero| hero.translation);
    for (entity, at, mut figure) in &mut fallen {
        let at = at.translation;
        let (push, weight) = pushes
            .get(&entity)
            .copied()
            .unwrap_or(((at - hero).normalize_or(Vec3::X), HitWeight::Normal));
        figure.fall(push.xz());
        figure.light_up(EMBER, 0.9);
        let chest = at + Vec3::Y * figure.tall * 0.5;
        match weight {
            HitWeight::Normal => {
                fx.sparks(chest, push + Vec3::Y * 0.8, EMBER, 5, 0.7);
                fx.dust(at, 0.35 * figure.tall.sqrt(), 1);
            }
            HitWeight::Elite => {
                fx.sparks(chest, Vec3::Y, EMBER, 14, 1.4);
                fx.shock(at, 2.0, EMBER);
                fx.dust(at, 0.8, 4);
                fx.flare(chest, 5.0, EMBER * 2.0, 0.4);
            }
            HitWeight::Boss => {
                fx.blast(at, 4.5, super::bonds::DamageElement::Flame);
                fx.sparks(chest, Vec3::Y, EMBER, 40, 2.6);
                fx.ring_of_dust(at, 6.5, DUST);
                fx.flare(chest, 14.0, EMBER * 3.0, 1.1);
            }
        }
    }
}

/// The hero stays where he fell. His light flies back to the gate and stands up there again.
fn hero_falls_and_rises(
    vitals: Res<HeroVitals>,
    feedback: Res<HitFeedback>,
    mut fx: ResMut<Fx>,
    mut stage: Option<ResMut<super::stage::Stage>>,
    mut stop: ResMut<HitStop>,
    mut heroes: Query<(&Transform, &mut Figure), With<Hero>>,
    mut wait: Local<Option<f32>>,
) {
    let Ok((at, mut figure)) = heroes.single_mut() else {
        return;
    };
    let colour = super::hero::colour(vitals.kind);
    if vitals.alive {
        if figure.fallen() {
            *wait = None;
            figure.rise();
            figure.light_up(colour, 1.0);
            let door = at.translation;
            fx.sign(door, 1.8, colour, 1.2);
            fx.shock(door, 2.6, colour);
            fx.ray(door, door + Vec3::Y * 7.0, 1.0, colour, 0.8);
            fx.flare(door + Vec3::Y * 1.5, 8.0, colour * 2.5, 1.0);
        }
        return;
    }
    if !figure.fallen() {
        figure.fall(feedback.hero_push().xz());
        stop.slow(1.1, 0.3);
        fx.flare(at.translation + Vec3::Y, 5.0, colour * 2.0, 0.6);
        *wait = Some(vitals.revive_remaining);
    }
    let Some(whole) = wait.filter(|whole| *whole > 1.6) else {
        return;
    };
    // the body burns up first, then the light goes home
    let gone = whole - vitals.revive_remaining;
    let t = ((gone - 1.5) / (whole - 1.5)).clamp(0.0, 1.0);
    if t <= 0.0 {
        return;
    }
    let t = t * t * (3.0 - 2.0 * t);
    let here = at.translation.lerp(HERO_RESPAWN_POSITION, t)
        + Vec3::Y * (1.1 + (t * std::f32::consts::PI).sin() * 1.6);
    if let Some(stage) = stage.as_deref_mut() {
        stage.lamp(here, 3.2, colour * 1.4);
    }
    fx.show(
        Mote::new(Shape::Glow, here, 0.75)
            .colour(hot(colour))
            .how([0.15, 0.0, 0.0, 0.0]),
    );
    fx.show(
        Mote::new(Shape::Glow, here, 0.26)
            .colour(Vec3::splat(2.2))
            .how([0.7, 0.0, 0.0, 0.0])
            .front(1.0),
    );
    if fx.unit() < 0.35 {
        let aside = fx.anywhere() * 0.2;
        fx.add(
            Mote::film(Film::Wisp, here + aside - Vec3::Y * 0.6, 0.6, 0.9)
                .colour(colour)
                .alpha(0.5)
                .fade(0.1, 0.5),
        );
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (hero_acts, foes_act, hits_land, bodies_fall, bosses_enter)
            .chain()
            .after(Watch)
            .after(CombatSet)
            .after(SurvivalSet)
            .after(HitFeedbackSet),
    )
    .add_systems(PostUpdate, (hero_falls_and_rises, blade_cuts).in_set(Show));
}
