//! What points of strength, agility and intelligence are worth.
//!
//! Strength is life, the main attribute is attack and intelligence is spell power, without end.
//! Speed and reach come more and more slowly: nobody strikes ten times as fast as he began.
use super::content::Stats;
use super::resources::{HeroVitals, PlayerBuild};

/// Life of one point of strength.
pub(crate) const LIFE: f32 = 10.0;

/// Comes ever closer to `most` and has half of it at 220 points.
fn slowly(points: f32, most: f32) -> f32 {
    let points = points.max(0.0);
    most * points / (points + 220.0)
}

/// Everything of a build that follows from the attributes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Worth {
    pub attack: f32,
    /// blows a second of the bare weapon
    pub strikes: f32,
    /// metres a second on foot
    pub pace: f32,
    /// metres a second of what is thrown
    pub flight: f32,
    /// metres
    pub reach: f32,
}

impl HeroVitals {
    pub(crate) fn worth(&self) -> Worth {
        Worth {
            attack: self.attack_damage(),
            strikes: 2.2 + slowly(self.agility, 2.6),
            pace: 5.6 + slowly(self.agility, 2.4),
            flight: 17.0 + slowly(self.intelligence, 11.0),
            reach: 8.5 + slowly(self.intelligence, 3.5),
        }
    }

    /// Adds points for good, with all that follows from them.
    pub(crate) fn gain(&mut self, points: Stats, build: &mut PlayerBuild) {
        let before = self.worth();
        self.strength += points.strength;
        self.agility += points.agility;
        self.intelligence += points.intelligence;
        let life = points.strength * LIFE * self.command_health_multiplier;
        self.max_health += life;
        self.health += life;
        build.follow(before, self.worth());
    }
}

impl PlayerBuild {
    /// Takes over what changed in the attributes and leaves everything else as it is.
    pub(crate) fn follow(&mut self, before: Worth, after: Worth) {
        self.attack_damage += after.attack - before.attack;
        self.attacks_per_second += after.strikes - before.strikes;
        self.move_speed += after.pace - before.pace;
        self.projectile_speed += after.flight - before.flight;
        self.attack_range += after.reach - before.reach;
    }
}

#[cfg(test)]
mod tests {
    use super::super::HeroKind;
    use super::*;

    fn points(strength: f32, agility: f32, intelligence: f32) -> Stats {
        Stats {
            strength,
            agility,
            intelligence,
        }
    }

    #[test]
    fn speed_and_reach_never_run_away() {
        let mut vitals = HeroVitals::for_hero(HeroKind::EmberRanger, 1);
        let mut build = PlayerBuild::default();
        vitals.gain(points(0.0, 5_000.0, 5_000.0), &mut build);
        let worth = vitals.worth();
        assert!(worth.strikes < 4.8 && worth.pace < 8.0, "{worth:?}");
        assert!(worth.reach < 12.0 && worth.flight < 28.0, "{worth:?}");
        assert!(worth.attack > 5_000.0, "{worth:?}");
    }

    #[test]
    fn points_gained_in_two_steps_are_worth_the_same_as_in_one() {
        let (mut once, mut twice) = (PlayerBuild::default(), PlayerBuild::default());
        let mut vitals = HeroVitals::default();
        vitals.clone().gain(points(30.0, 90.0, 60.0), &mut once);
        vitals.gain(points(10.0, 80.0, 0.0), &mut twice);
        vitals.gain(points(20.0, 10.0, 60.0), &mut twice);
        for (one, two) in [
            (once.attack_damage, twice.attack_damage),
            (once.attacks_per_second, twice.attacks_per_second),
            (once.move_speed, twice.move_speed),
            (once.attack_range, twice.attack_range),
        ] {
            assert!((one - two).abs() < 1e-3, "{one} {two}");
        }
    }
}
