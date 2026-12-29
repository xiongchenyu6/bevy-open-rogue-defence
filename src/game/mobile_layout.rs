use bevy::prelude::*;

/// Input mode is independent of viewport size: small desktop windows still use keys.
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
    scheme.observe(touch_active, keyboard_pressed || pointer_selects_keyboard);
}

/// Shared measurements for the compact landscape HUD and its touch controls.
///
/// Coordinates use Bevy's logical window space with the origin at the top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudMetrics {
    pub compact: bool,
    pub safe_x: f32,
    pub safe_y: f32,
    pub joystick_size: f32,
    pub joystick_center: Vec2,
    pub drag_radius: f32,
    pub deadzone: f32,
}

/// Returns responsive HUD measurements for a logical window size.
pub fn hud_metrics(width: f32, height: f32) -> HudMetrics {
    let width = width.max(1.0);
    let height = height.max(1.0);
    let compact = width < 1_000.0 || height < 520.0;
    let (safe_x, safe_y, joystick_size) = if compact {
        (
            (width * 0.07).clamp(28.0, 56.0),
            12.0,
            (height * 0.32).clamp(112.0, 128.0),
        )
    } else {
        (22.0, 22.0, 150.0)
    };
    let joystick_center = Vec2::new(
        safe_x + joystick_size * 0.5,
        height - safe_y - joystick_size * 0.5,
    );

    HudMetrics {
        compact,
        safe_x,
        safe_y,
        joystick_size,
        joystick_center,
        drag_radius: joystick_size * 0.42,
        deadzone: (joystick_size * 0.08).max(10.0),
    }
}

/// Narrow battle toolbar: two touch-sized columns beside the primary status rail.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PortraitToolbar {
    pub left_right: f32,
    pub right_right: f32,
}
impl PortraitToolbar {
    #[cfg(test)]
    pub fn rect(self, width: f32, left_column: bool, top: f32, height: f32) -> Rect {
        let right = if left_column {
            self.left_right
        } else {
            self.right_right
        };
        Rect::from_corners(
            Vec2::new(width - right - 44.0, top),
            Vec2::new(width - right, top + height),
        )
    }
}
pub(crate) fn portrait_toolbar(width: f32, height: f32) -> Option<PortraitToolbar> {
    (width < 560.0 && height > width).then(|| {
        let right = hud_metrics(width, height).safe_x;
        PortraitToolbar {
            left_right: right + 52.0,
            right_right: right,
        }
    })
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

    #[test]
    fn compact_phone_metrics_keep_the_joystick_inside_the_safe_viewport() {
        for (width, height) in [(667.0, 375.0), (844.0, 390.0)] {
            let metrics = hud_metrics(width, height);
            let half = metrics.joystick_size * 0.5;

            assert!(metrics.compact);
            assert!(metrics.joystick_center.x - half >= metrics.safe_x - 0.001);
            assert!(metrics.joystick_center.y - half >= 0.0);
            assert!(metrics.joystick_center.x + half <= width);
            assert!(metrics.joystick_center.y + half <= height - metrics.safe_y + 0.001);
            assert!(metrics.deadzone > 0.0);
            assert!(metrics.deadzone < metrics.drag_radius);
            assert!(metrics.drag_radius < half);
        }
    }

    #[test]
    fn desktop_metrics_preserve_the_existing_joystick_geometry() {
        let metrics = hud_metrics(1280.0, 720.0);

        assert!(!metrics.compact);
        assert_eq!(metrics.safe_x, 22.0);
        assert_eq!(metrics.safe_y, 22.0);
        assert_eq!(metrics.joystick_size, 150.0);
        assert_eq!(metrics.joystick_center, Vec2::new(97.0, 623.0));
    }
}
