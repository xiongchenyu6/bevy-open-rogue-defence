//! What the hero did in this frame. The rules leave their traces in many places; whatever shows or
//! feels them (body, feet, camera) reads them here, once.
use super::{
    DodgeState, Hero, HeroVitals,
    basic_attacks::PendingSwing,
    combat::{CombatSet, PendingRangedShot, SurvivalSet},
    hero_abilities::UltimateCues,
    hero_fusion::FusionAttack,
    skills::SkillRuntime,
};
use bevy::prelude::*;

/// A blow that has just begun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Blow {
    /// Seconds until it lands or leaves the weapon.
    pub(crate) contact: f32,
    pub(crate) direction: Vec3,
}

#[derive(Resource, Default, Debug)]
pub(crate) struct Deeds {
    pub(crate) blow: Option<Blow>,
    /// Which skill, and where it goes.
    pub(crate) spell: Option<(usize, Vec3)>,
    pub(crate) ultimate: Option<Vec3>,
    /// The way he slid in this frame of a dodge.
    pub(crate) dodge: Option<Vec3>,
    ultimates: u64,
    spells: u64,
    sliding: bool,
    at: Option<Vec3>,
}

#[derive(SystemSet, Clone, Debug, Hash, PartialEq, Eq)]
pub(crate) struct Watch;

fn watch(
    mut deeds: ResMut<Deeds>,
    vitals: Res<HeroVitals>,
    dodge: Res<DodgeState>,
    skills: Option<Res<SkillRuntime>>,
    ultimates: Option<Res<UltimateCues>>,
    heroes: Query<&Transform, With<Hero>>,
    // the apparitions of absorbed commanders strike by themselves
    swings: Query<&PendingSwing, (Added<PendingSwing>, Without<FusionAttack>)>,
    shots: Query<&PendingRangedShot, Added<PendingRangedShot>>,
) {
    let deeds = &mut *deeds;
    let here = heroes.single().ok().map(|hero| hero.translation);
    deeds.blow = swings
        .iter()
        .map(|swing| Blow {
            contact: swing.remaining,
            direction: swing.direction,
        })
        .chain(shots.iter().map(PendingRangedShot::blow))
        .next();
    let slides = dodge.dash != Vec3::ZERO;
    // the last step of a dash leaves nothing of it
    deeds.dodge = (slides || deeds.sliding)
        .then(|| here.zip(deeds.at).map(|(here, before)| here - before))
        .flatten();
    deeds.sliding = slides;
    deeds.at = here;
    let count = ultimates.as_deref().map_or(0, |cues| cues.serial);
    deeds.ultimate = (count > deeds.ultimates)
        .then(|| ultimates.as_deref()?.last_cast.map(|(_, _, target)| target))
        .flatten();
    deeds.ultimates = count;
    let count = skills.as_deref().map_or(0, SkillRuntime::spell_cast_count);
    deeds.spell = (count > deeds.spells && vitals.can_act())
        .then(|| skills.as_deref()?.last_spell_info())
        .flatten();
    deeds.spells = count;
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Deeds>().add_systems(
        Update,
        watch.in_set(Watch).after(CombatSet).after(SurvivalSet),
    );
}
