//! Cultivation card procs. Damage is resolved by the existing typed strike pipeline.
use super::bonds::{BondRuntime, DamageClass, DamageElement, DamageProfile};
use super::combat::CombatSet;
use super::{GameSession, Hero, HeroVitals, PlayerBuild, RunRng, fx::Fx, skills::SkillStrike};
use bevy::prelude::*;

/// Everybody this close to the hero is pressed down.
const SUPPRESSION: f32 = 4.0;
const JADE: Vec3 = Vec3::new(0.12, 1.0, 0.46);

pub(crate) struct CultivationPlugin;
impl Plugin for CultivationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, suppress.after(CombatSet));
    }
}
fn adaptive_profile(vitals: &HeroVitals) -> DamageProfile {
    DamageProfile::new(
        if vitals.intelligence > vitals.strength.max(vitals.agility) {
            DamageElement::Arcane
        } else {
            DamageElement::Physical
        },
        DamageClass::Reaction,
    )
    .as_card_proc()
}
fn proc_count(hits: u32, chance: f32, rng: &mut RunRng) -> u32 {
    // No recursion: a received damage event is consumed once, independent of the
    // resulting damage. Large frames may combine procs into one identical AoE.
    if chance <= 0.0 {
        return 0;
    }
    (0..hits).filter(|_| rng.unit() < chance).count() as u32
}
fn suppress(
    mut commands: Commands,
    session: Res<GameSession>,
    build: Res<PlayerBuild>,
    vitals: Res<HeroVitals>,
    hero: Query<&Transform, With<Hero>>,
    mut bonds: ResMut<BondRuntime>,
    mut rng: ResMut<RunRng>,
    mut fx: ResMut<Fx>,
) {
    if session.paused {
        return;
    }
    let hits = bonds.take_received_hits();
    if session.finished || !vitals.alive || hits == 0 {
        return;
    }
    let Ok(hero) = hero.single() else { return };
    let count = proc_count(hits, bonds.suppression_chance(), &mut rng);
    if count == 0 {
        return;
    }
    let origin = hero.translation.with_y(0.0);
    commands.spawn(SkillStrike::at(
        origin,
        SUPPRESSION,
        build.attack_damage * bonds.suppression_multiplier() * count as f32,
        adaptive_profile(&vitals),
    ));
    fx.sign(origin, SUPPRESSION, JADE, 0.6);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suppression_rolls_once_per_hit_and_never_without_card() {
        let mut rng = RunRng::from_seed(42);
        assert_eq!(proc_count(50, 0.0, &mut rng), 0);
        assert_eq!(proc_count(0, 1.0, &mut rng), 0);
        assert_eq!(proc_count(7, 1.0, &mut rng), 7);
        let count = proc_count(10000, 0.12, &mut rng);
        assert!((1000..1400).contains(&count));
    }
    #[test]
    fn adaptive_damage_tracks_dominant_attribute_and_cannot_retrigger_spell_procs() {
        let mut vitals = HeroVitals {
            strength: 50.0,
            agility: 30.0,
            intelligence: 20.0,
            ..default()
        };
        assert_eq!(adaptive_profile(&vitals).element, DamageElement::Physical);
        vitals.intelligence = 100.0;
        let profile = adaptive_profile(&vitals);
        assert_eq!(profile.element, DamageElement::Arcane);
        assert!(profile.card_proc);
        assert_eq!(BondRuntime::default().spell_procs(profile, 0.0), (false, 0));
    }
}
