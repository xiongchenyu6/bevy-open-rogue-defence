//! What the player plays with. Independent of the window: a small window on a desktop still has keys.
use bevy::prelude::*;

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlScheme {
    Keyboard,
    Touch,
    Controller,
}
impl Default for ControlScheme {
    fn default() -> Self {
        #[cfg(target_arch = "wasm32")]
        let touch = web_sys::window()
            .and_then(|window| window.match_media("(pointer: coarse)").ok().flatten())
            .is_some_and(|query| query.matches());
        #[cfg(not(target_arch = "wasm32"))]
        let touch = cfg!(any(target_os = "android", target_os = "ios"));
        if touch { Self::Touch } else { Self::Keyboard }
    }
}
impl ControlScheme {
    pub fn touch(self) -> bool {
        self == Self::Touch
    }
    pub fn controller(self) -> bool {
        self == Self::Controller
    }
    fn observe(&mut self, touch_pressed: bool, key_pressed: bool) {
        if touch_pressed {
            *self = Self::Touch;
        } else if key_pressed {
            *self = Self::Keyboard;
        }
    }
}
pub(super) fn update_control_scheme(
    touches: Res<Touches>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut motion: MessageReader<bevy::input::mouse::MouseMotion>,
    mut scheme: ResMut<ControlScheme>,
) {
    // Drain motion every frame, including touch frames. Browser compatibility
    // mouse events cannot be distinguished reliably from a physical mouse here.
    // Keep Touch until explicit keyboard/controller input selects another mode:
    // pointer taps must not resize the HUD and jump the camera's safe region.
    let moves = motion
        .read()
        .filter(|event| event.delta.length_squared() > 0.0);
    let mouse_moved = moves.count() > 0;
    let pointer_pressed = mouse.get_just_pressed().next().is_some() || mouse_moved;
    let touch_active =
        touches.iter().next().is_some() || touches.iter_just_pressed().next().is_some();
    let keyboard_pressed = keyboard.get_just_pressed().next().is_some();
    let pointer_selects_keyboard = pointer_pressed && !scheme.touch();
    // Whoever lays out by the scheme watches it for changes: write only a new one.
    let mut next = *scheme;
    next.observe(touch_active, keyboard_pressed || pointer_selects_keyboard);
    scheme.set_if_neq(next);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_scheme_follows_input_and_persists_without_input() {
        let mut scheme = ControlScheme::Keyboard;
        scheme.observe(false, false);
        assert!(!scheme.touch());
        scheme.observe(true, false);
        assert!(scheme.touch());
        scheme.observe(false, false);
        assert!(scheme.touch());
        scheme.observe(false, true);
        assert!(!scheme.touch());
        scheme.observe(true, true);
        assert!(scheme.touch());
    }

    #[test]
    fn compatibility_mouse_events_do_not_leave_touch_mode() {
        use bevy::input::{
            mouse::MouseMotion,
            touch::{TouchInput, TouchPhase},
        };
        let mut app = App::new();
        app.init_resource::<Touches>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ControlScheme>()
            .add_message::<MouseMotion>()
            .add_message::<TouchInput>()
            .add_systems(
                Update,
                (
                    bevy::input::touch::touch_screen_input_system,
                    update_control_scheme,
                )
                    .chain(),
            );
        let window = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(TouchInput {
            phase: TouchPhase::Started,
            position: Vec2::ZERO,
            window,
            force: None,
            id: 7,
        });
        app.update();
        assert!(app.world().resource::<ControlScheme>().touch());
        for phase in [TouchPhase::Moved, TouchPhase::Ended] {
            app.world_mut().write_message(TouchInput {
                phase,
                position: Vec2::X,
                window,
                force: None,
                id: 7,
            });
            app.world_mut()
                .write_message(MouseMotion { delta: Vec2::X });
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(MouseButton::Left);
            app.update();
            assert!(app.world().resource::<ControlScheme>().touch());
        }
        // Delayed compatibility events after release must also be harmless.
        for _ in 0..4 {
            app.world_mut()
                .write_message(MouseMotion { delta: Vec2::X });
            app.update();
            assert!(app.world().resource::<ControlScheme>().touch());
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowRight);
        app.update();
        assert_eq!(
            *app.world().resource::<ControlScheme>(),
            ControlScheme::Keyboard
        );
    }

    /// Whoever lays out by the scheme does it again whenever it is written.
    #[test]
    fn a_scheme_that_stays_is_not_written_again() {
        #[derive(Resource, Default)]
        struct Written(u32);
        let mut app = App::new();
        app.init_resource::<Touches>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ControlScheme>()
            .init_resource::<Written>()
            .add_message::<bevy::input::mouse::MouseMotion>()
            .add_systems(
                Update,
                (
                    update_control_scheme,
                    |scheme: Res<ControlScheme>, mut written: ResMut<Written>| {
                        written.0 += u32::from(scheme.is_changed());
                    },
                )
                    .chain(),
            );
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(app.world().resource::<Written>().0, 1, "only at the start");
    }
}
