//! Listens to the battle: weapons, blows, enemies, bosses, the commander and the gate. The skills are heard through [`Fx`],
//! beside the pictures they belong to.
use super::*;
use crate::game::{
    AdventurePhaseCue, BossEnemy, Burrowed, CampaignMenu, EncounterBoss, EnemyArchetype,
    EnemyAttackCue, EnemyAttackKind, GATE_POSITION, Hero, HeroVitals, RaidWarning,
    basic_attacks::PendingSwing,
    bonds::DamageElement,
    bosses::BossPhaseCue,
    combat::{EliteAffix, HostileShot, PendingRangedShot},
    deeds::Deeds,
    figures::{Corpse, Figure},
    fx::Fx,
    gate_feedback::GateImpact,
    hero_abilities::UltimateCues,
    hero_fusion::FusionAttack,
    hit_feedback::{HitFeedback, HitWeight},
    missiles::{Kind, Missile},
    stage::gate_state,
};
use bevy::platform::collections::HashSet;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Before>().add_systems(
        Last,
        (
            (weapons, blows, foes_strike, foes_shoot, foes_dig, foes_fall),
            (bosses_come, commander, gate, great_moments, pictures),
        )
            .chain()
            .run_if(on_the_road)
            .in_set(Listen),
    );
}

fn on_the_road(menu: Option<Res<CampaignMenu>>) -> bool {
    menu.is_none_or(|menu| !menu.0)
}

/// How things stood a frame ago.
#[derive(Resource, Default)]
pub(super) struct Before {
    alive: bool,
    slides: bool,
    level: u32,
    at: Option<Vec3>,
    walked: f32,
    gate: usize,
    raid: bool,
    wave: u32,
    ultimates: u64,
    /// A corpse does not know any more what it was.
    elites: HashSet<Entity>,
    leaders: HashSet<Entity>,
}

pub(super) fn reset_run(world: &mut World) {
    world.insert_resource(Before::default());
}

/// Decibels by which the apparitions of absorbed commanders stand back.
const APPARITION: f32 = -5.0;

fn weapons(
    vitals: Res<HeroVitals>,
    heroes: Query<&Transform, With<Hero>>,
    swings: Query<(&PendingSwing, Has<FusionAttack>), Added<PendingSwing>>,
    shots: Query<&PendingRangedShot, Added<PendingRangedShot>>,
    mut sounds: ResMut<Sounds>,
) {
    let Ok(hero) = heroes.single() else {
        return;
    };
    let at = hero.translation;
    for (swing, apparition) in &swings {
        sounds
            .play(Cue::weapon(swing.kind))
            .at(at)
            .gain(if apparition { APPARITION } else { 0.0 })
            .upon(swing.remaining);
    }
    for shot in &shots {
        sounds
            .play(Cue::weapon(vitals.kind))
            .at(at)
            .from(shot.blow().contact);
    }
}

/// What somebody is made of, and with which voice.
struct Body {
    ready: Cue,
    end: Cue,
    hit: Cue,
}

const fn body(ready: Cue, end: Cue, hit: Cue) -> Body {
    Body { ready, end, hit }
}

/// By the name of the figure; a corpse has nothing else left. The bosses have voices of their own.
fn body_of(name: &str) -> Body {
    match name {
        "rift_sapper" => body(Cue::ReadyImp, Cue::EndImp, Cue::HitFlesh),
        "gnawling" | "core_rusher" => body(Cue::ReadyBeast, Cue::EndBeast, Cue::HitFlesh),
        "burrow_stalker" => body(Cue::ReadyStalker, Cue::EndBeast, Cue::HitFlesh),
        "shell_guard" => body(Cue::ReadyArmour, Cue::EndArmour, Cue::HitArmour),
        "iron_colossus" | "cinder_colossus" => body(Cue::ReadyStone, Cue::EndStone, Cue::HitStone),
        "siege_lobber" => body(Cue::ReadyBrute, Cue::EndBrute, Cue::HitFlesh),
        "split_spore" => body(Cue::ReadySpore, Cue::EndSpore, Cue::HitFlesh),
        "null_eye" => body(Cue::ReadyEye, Cue::EndEye, Cue::HitFlesh),
        "green_regent" => body(Cue::ReadyArmour, Cue::EndArmour, Cue::HitArmour),
        "abyssal_leviathan" | "embermaw" | "tidehorn" | "plaguejaw" => {
            body(Cue::ReadyBrute, Cue::EndBrute, Cue::HitFlesh)
        }
        _ => body(Cue::ReadyCult, Cue::EndCult, Cue::HitFlesh),
    }
}

fn blows(feedback: Res<HitFeedback>, figures: Query<&Figure>, mut sounds: ResMut<Sounds>) {
    for event in feedback.events() {
        let weight = match event.weight {
            HitWeight::Normal => 0.0,
            HitWeight::Elite => 1.0,
            HitWeight::Boss => 2.0,
        };
        let cue = match event.element {
            DamageElement::Flame => Cue::HitFire,
            DamageElement::Frost => Cue::HitFrost,
            DamageElement::Storm => Cue::HitStorm,
            DamageElement::Tide => Cue::HitTide,
            DamageElement::Arcane => Cue::HitArcane,
            DamageElement::Pure => Cue::HitLight,
            DamageElement::Physical => figures
                .get(event.target)
                .map_or(Cue::HitFlesh, |figure| body_of(figure.look.name).hit),
        };
        sounds.play(cue).at(event.position).gain(weight);
        if event.critical {
            sounds.play(Cue::Crit).at(event.position).gain(weight);
        }
    }
}

/// Whoever leads a wave or a camp. Others may wear the same body.
type Leader = Or<(With<BossEnemy>, With<EncounterBoss>)>;

/// The voices of the leaders: when they come, when they draw back for a blow, when they fall.
fn great(name: &str) -> Option<[Cue; 3]> {
    Some(match name {
        "cinder_colossus" => [Cue::CinderArrive, Cue::CinderReady, Cue::CinderFall],
        "abyssal_leviathan" => [
            Cue::LeviathanArrive,
            Cue::LeviathanReady,
            Cue::LeviathanFall,
        ],
        "dread_veil" => [Cue::VeilArrive, Cue::VeilReady, Cue::VeilFall],
        "sun_crown_magus" => [Cue::MagusArrive, Cue::MagusReady, Cue::MagusFall],
        "green_regent" => [Cue::RegentArrive, Cue::RegentReady, Cue::RegentFall],
        "embermaw" => [Cue::AlphaArrive, Cue::AlphaReady, Cue::AlphaFall],
        "tidehorn" => [Cue::TidehornArrive, Cue::TidehornReady, Cue::TidehornFall],
        "plaguejaw" => [
            Cue::PlaguejawArrive,
            Cue::PlaguejawReady,
            Cue::PlaguejawFall,
        ],
        _ => return None,
    })
}

/// A growl when they draw back, the blow when it lands.
pub(super) fn foes_strike(
    mut cues: MessageReader<EnemyAttackCue>,
    figures: Query<(
        &Figure,
        Option<&EnemyArchetype>,
        Has<BossEnemy>,
        Has<EncounterBoss>,
    )>,
    mut sounds: ResMut<Sounds>,
) {
    for cue in cues.read() {
        let Ok((figure, archetype, boss, camp)) = figures.get(cue.source) else {
            continue;
        };
        let name = figure.look.name;
        if (boss || camp)
            && let Some([_, ready, _]) = great(name)
        {
            sounds.play(ready).at(cue.origin);
            if cue.kind != EnemyAttackKind::Heal {
                let blow = sounds.play(Cue::Weight);
                blow.at(cue.target).upon(cue.contact).by(cue.source);
            }
            continue;
        }
        if archetype.is_some_and(|kind| kind.0 == CHANTER) {
            sounds.play(Cue::Drum).at(cue.origin);
        } else {
            sounds.play(body_of(name).ready).at(cue.origin);
        }
        let blow = match cue.kind {
            EnemyAttackKind::Slash => Cue::Claw,
            EnemyAttackKind::Slam if archetype.is_some_and(|kind| kind.0 == STALKER) => {
                sounds.play(Cue::BurstOut).at(cue.origin);
                Cue::Smash
            }
            EnemyAttackKind::Slam | EnemyAttackKind::Burst => Cue::Smash,
            EnemyAttackKind::Beam => Cue::Beam,
            EnemyAttackKind::Heal => Cue::Mend,
            // what flies is heard when it leaves the hand
            EnemyAttackKind::Shot => continue,
        };
        let ask = sounds.play(blow).at(cue.target).by(cue.source);
        if matches!(blow, Cue::Beam | Cue::Mend) {
            ask.from(cue.contact);
        } else {
            ask.upon(cue.contact);
        }
    }
}

const CHANTER: u8 = 5;
const STALKER: u8 = 7;

fn foes_shoot(
    shots: Query<(&Missile, &Transform), Added<HostileShot>>,
    mut sounds: ResMut<Sounds>,
) {
    for (missile, at) in &shots {
        let cue = match missile.kind {
            Kind::Boulder => {
                sounds.play(Cue::Whistle).at(at.translation).from(0.15);
                Cue::Lob
            }
            Kind::Arrow => Cue::FoeBow,
            _ => Cue::FoeOrb,
        };
        sounds.play(cue).at(at.translation);
    }
}

fn foes_dig(diggers: Query<&Transform, With<Burrowed>>, mut sounds: ResMut<Sounds>) {
    let nearest = diggers
        .iter()
        .map(|at| at.translation)
        .min_by(|a, b| a.x.total_cmp(&b.x));
    if let Some(at) = nearest {
        sounds.hold(Cue::DigLoop, 0.0, Some(at));
    }
}

fn foes_fall(
    session: Res<GameSession>,
    fallen: Query<(Entity, &Transform, &Figure), Added<Corpse>>,
    elites: Query<Entity, Added<EliteAffix>>,
    leaders: Query<Entity, Or<(Added<BossEnemy>, Added<EncounterBoss>)>>,
    mut before: ResMut<Before>,
    mut sounds: ResMut<Sounds>,
) {
    before.elites.extend(&elites);
    before.leaders.extend(&leaders);
    for (entity, at, figure) in &fallen {
        let at = at.translation;
        let elite = before.elites.remove(&entity);
        if before.leaders.remove(&entity)
            && let Some([.., end]) = great(figure.look.name)
        {
            sounds.play(end).at(at);
            continue;
        }
        if session.finished {
            // the light of the victory takes them all at once; the music tells it
            continue;
        }
        sounds.play(body_of(figure.look.name).end).at(at);
        if elite {
            sounds.play(Cue::EndElite).at(at);
        }
    }
}

fn bosses_come(
    fresh: Query<
        (&Transform, &Figure, Has<EncounterBoss>),
        Or<(Added<BossEnemy>, Added<EncounterBoss>)>,
    >,
    mut rages: MessageReader<BossPhaseCue>,
    mut camps_rage: MessageReader<AdventurePhaseCue>,
    leaders: Query<(&Transform, &Figure), Leader>,
    mut sounds: ResMut<Sounds>,
) {
    for (at, figure, camp) in &fresh {
        let Some([arrive, ..]) = great(figure.look.name) else {
            continue;
        };
        if camp {
            sounds.play(arrive).at(at.translation);
        } else {
            sounds.play(Cue::BossCall);
            sounds.play(arrive).at(at.translation).from(0.9);
        }
    }
    let rages = rages.read().map(|rage| rage.boss);
    for boss in rages.chain(camps_rage.read().map(|rage| rage.owner)) {
        if let Ok((at, figure)) = leaders.get(boss)
            && let Some([arrive, ..]) = great(figure.look.name)
        {
            sounds.play(arrive).at(at.translation).speed(1.12);
        }
    }
}

/// Metres between two steps.
const STRIDE: f32 = 1.05;
/// The part of his life below which he hears his own heart.
const FAINT: f32 = 0.28;

fn commander(
    vitals: Res<HeroVitals>,
    deeds: Res<Deeds>,
    feedback: Res<HitFeedback>,
    session: Res<GameSession>,
    heroes: Query<&Transform, With<Hero>>,
    mut before: ResMut<Before>,
    mut sounds: ResMut<Sounds>,
) {
    let Ok(hero) = heroes.single() else {
        return;
    };
    let at = hero.translation;
    let slides = deeds.dodge.is_some();
    if slides && !before.slides {
        sounds.play(Cue::Dodge).at(at);
    }
    before.slides = slides;
    if before.alive && !vitals.alive {
        let last = vitals.lives_remaining() == 0;
        let cue = if last { Cue::LastFall } else { Cue::HeroFall };
        sounds.play(cue).at(at);
    } else if feedback.hero_hurt() && vitals.alive {
        sounds.play(Cue::Hurt).at(at);
    } else if !before.alive && vitals.alive && vitals.deaths > 0 {
        sounds.play(Cue::Rise).at(at);
    }
    before.alive = vitals.alive;
    if session.level > before.level && before.level > 0 {
        sounds.play(Cue::Level);
    }
    before.level = session.level;
    let way = before
        .at
        .replace(at)
        .map_or(0.0, |from| from.xz().distance(at.xz()));
    // whoever slides or is put somewhere else takes no steps
    if !slides && vitals.alive && way < 0.6 {
        before.walked += way;
        if before.walked > STRIDE {
            before.walked = 0.0;
            sounds.play(Cue::Step).at(at);
        }
    }
    if vitals.alive && vitals.health < vitals.max_health * FAINT && !session.finished {
        sounds.hold(Cue::HeartLoop, 0.0, None);
    }
}

pub(super) fn gate(
    session: Res<GameSession>,
    impact: Res<GateImpact>,
    mut before: ResMut<Before>,
    mut sounds: ResMut<Sounds>,
) {
    let was = std::mem::replace(&mut before.gate, gate_state(&session));
    let cue = match (was, before.gate) {
        (was, now) if was == now => match impact.struck() {
            Some(power) if power > 0.7 => Cue::GateHeavy,
            Some(power) => {
                sounds
                    .play(Cue::GateBlow)
                    .at(GATE_POSITION)
                    .gain(power * 6.0 - 3.0);
                return;
            }
            None => return,
        },
        (_, 3) => Cue::GateFall,
        (3, _) => Cue::GateRebuild,
        (0, 1) => Cue::GateCrack1,
        (0 | 1, 2) => Cue::GateCrack2,
        // it has been mended a little
        _ => return,
    };
    sounds.play(cue).at(GATE_POSITION);
}

/// What the whole road hears: waves, hordes, ultimates.
pub(super) fn great_moments(
    session: Res<GameSession>,
    raid: Res<RaidWarning>,
    cues: Res<UltimateCues>,
    mut before: ResMut<Before>,
    mut sounds: ResMut<Sounds>,
) {
    let warned = raid.remaining_secs > 0.0;
    if warned && !before.raid {
        sounds.play(Cue::RaidCall);
        sounds.play(Cue::Horde).at(raid.origin).from(1.6);
    } else if session.wave > before.wave {
        sounds.play(Cue::WaveCall);
    }
    before.raid = warned;
    before.wave = session.wave;
    if cues.serial != before.ultimates
        && let Some((kind, from, _)) = cues.last_cast
    {
        sounds.play(Cue::ultimate(kind)).at(from);
    }
    before.ultimates = cues.serial;
}

/// What the pictures brought along.
fn pictures(mut fx: ResMut<Fx>, mut sounds: ResMut<Sounds>) {
    for (cue, at) in fx.bypass_change_detection().take_sounds() {
        if cue.sheet().round() {
            sounds.hold(cue, 0.0, Some(at));
        } else {
            sounds.play(cue).at(at);
        }
    }
}
