//! Whether the game fills the screen: F11, the settings page, and what is remembered of it.
use bevy::{
    prelude::*,
    window::{MonitorSelection, PrimaryWindow, WindowMode, WindowPosition, WindowResolution},
};
use std::path::{Path, PathBuf};

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Fullscreen(pub bool);

impl Default for Fullscreen {
    fn default() -> Self {
        let saved = place().and_then(|path| std::fs::read_to_string(path).ok());
        Self(saved.is_some_and(|text| text.trim() == "fullscreen"))
    }
}

/// The last change could not be written down.
#[derive(Resource, Default)]
pub(super) struct Unsaved(pub bool);

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Fullscreen>()
        .init_resource::<Unsaved>()
        .add_systems(
            PreUpdate,
            shortcut
                .after(bevy::input::InputSystems)
                .before(super::SettingsInputSet),
        )
        .add_systems(Update, (apply, remember).chain());
}

fn place() -> Option<PathBuf> {
    let read = |key| {
        std::env::var_os(key)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if let Some(path) = read("ROGUE_DISPLAY_SAVE") {
        return Some(path);
    }
    let base = read("XDG_CONFIG_HOME").or_else(|| {
        if cfg!(target_os = "windows") {
            read("APPDATA")
        } else if cfg!(target_os = "macos") {
            read("HOME").map(|home| home.join("Library/Application Support"))
        } else {
            read("HOME").map(|home| home.join(".config"))
        }
    })?;
    Some(base.join("rogue-commander/display"))
}

fn save(path: &Path, fullscreen: bool) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let new = path.with_extension("new");
    std::fs::write(&new, if fullscreen { "fullscreen" } else { "windowed" })?;
    std::fs::rename(new, path)
}

fn shortcut(mut keyboard: ResMut<ButtonInput<KeyCode>>, mut fullscreen: ResMut<Fullscreen>) {
    if keyboard.just_pressed(KeyCode::F11) {
        fullscreen.0 = !fullscreen.0;
        keyboard.clear_just_pressed(KeyCode::F11);
    }
}

fn apply(
    fullscreen: Res<Fullscreen>,
    mut before: Local<Option<(WindowResolution, WindowPosition)>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let wanted = if fullscreen.0 {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    };
    for mut window in &mut windows {
        if window.mode == wanted {
            continue;
        }
        if fullscreen.0 {
            *before = Some((window.resolution.clone(), window.position));
        } else if let Some((resolution, position)) = before.take() {
            window.resolution = resolution;
            window.position = position;
        }
        window.mode = wanted;
    }
}

fn remember(fullscreen: Res<Fullscreen>, mut unsaved: ResMut<Unsaved>) {
    if !fullscreen.is_changed() || fullscreen.is_added() {
        return;
    }
    let saved = place()
        .ok_or_else(|| std::io::Error::other("no folder for preferences"))
        .and_then(|path| save(&path, fullscreen.0));
    if let Err(error) = &saved {
        warn!("The window preference is not saved: {error}");
    }
    unsaved.0 = saved.is_err();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_returns_to_its_size_after_the_full_screen() {
        let mut app = App::new();
        app.insert_resource(Fullscreen(false))
            .add_systems(Update, apply);
        let window = app
            .world_mut()
            .spawn((
                Window {
                    resolution: (900, 600).into(),
                    ..default()
                },
                PrimaryWindow,
            ))
            .id();
        app.insert_resource(Fullscreen(true));
        app.update();
        let mut entity = app.world_mut().entity_mut(window);
        let mut seen = entity.get_mut::<Window>().unwrap();
        assert!(matches!(seen.mode, WindowMode::BorderlessFullscreen(_)));
        seen.resolution = (1920, 1080).into();
        app.insert_resource(Fullscreen(false));
        app.update();
        let seen = app.world().get::<Window>(window).unwrap();
        assert_eq!(seen.mode, WindowMode::Windowed);
        assert_eq!(seen.resolution.size(), Vec2::new(900.0, 600.0));
    }

    #[test]
    fn the_preference_survives_a_restart() {
        let folder = std::env::temp_dir().join(format!("rogue-window-{}", std::process::id()));
        let path = folder.join("display");
        save(&path, true).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "fullscreen");
        save(&path, false).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "windowed");
        assert!(save(&folder, true).is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
