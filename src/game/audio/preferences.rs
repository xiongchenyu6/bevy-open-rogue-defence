//! How loud the player wants music and effects, and the note of it that outlives the game.
use bevy::prelude::*;

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioPreferences {
    pub music: u8,
    pub effects: u8,
    pub muted: bool,
}

impl Default for AudioPreferences {
    fn default() -> Self {
        crate::preferences::load_audio().unwrap_or(Self {
            music: 100,
            effects: 100,
            muted: false,
        })
    }
}

impl AudioPreferences {
    /// Music and effects as strengths. The ear hears half of it in the middle of the bar.
    pub(super) fn strengths(&self) -> [f32; 2] {
        [self.music, self.effects].map(|percent| {
            if self.muted {
                0.0
            } else {
                (f32::from(percent.min(100)) / 100.0).powf(1.7)
            }
        })
    }
}

#[derive(Resource, Default, Debug)]
pub struct AudioSaveStatus {
    pub failed: bool,
}

#[derive(Resource)]
struct Saved(AudioPreferences);

impl FromWorld for Saved {
    fn from_world(world: &mut World) -> Self {
        Self(*world.resource::<AudioPreferences>())
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<AudioPreferences>()
        .init_resource::<AudioSaveStatus>()
        .init_resource::<Saved>()
        .add_systems(PostUpdate, persist);
}

fn persist(
    preferences: Res<AudioPreferences>,
    mut saved: ResMut<Saved>,
    mut status: ResMut<AudioSaveStatus>,
) {
    if *preferences == saved.0 {
        return;
    }
    status.failed = crate::preferences::save_audio(&preferences).is_err();
    saved.0 = *preferences;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn unchanged_preferences_do_not_write_and_invalid_save_reports_failure() {
        let mut world = World::new();
        let initial = AudioPreferences {
            music: 100,
            effects: 100,
            muted: false,
        };
        world.insert_resource(initial);
        world.insert_resource(Saved(initial));
        world.init_resource::<AudioSaveStatus>();
        world.run_system_once(persist).unwrap();
        assert!(!world.resource::<AudioSaveStatus>().failed);
        world.resource_mut::<AudioPreferences>().effects = 255;
        world.run_system_once(persist).unwrap();
        assert!(world.resource::<AudioSaveStatus>().failed);
        assert_eq!(world.resource::<Saved>().0.effects, 255);
    }

    #[test]
    fn music_and_effects_are_set_apart_and_silence_keeps_them() {
        let mut wanted = AudioPreferences {
            music: 25,
            effects: 100,
            muted: false,
        };
        let [music, effects] = wanted.strengths();
        assert!(music > 0.05 && music < 0.15 && effects == 1.0);
        wanted.muted = true;
        assert_eq!(wanted.strengths(), [0.0, 0.0]);
        wanted.muted = false;
        assert_eq!(wanted.strengths(), [music, effects]);
    }
}
