use bevy::{
    prelude::*,
    window::{PrimaryWindow, WindowFocused},
};

use super::combat::{CombatSet, SurvivalSet};
use super::market::MarketEffects;
use super::{
    DODGE_COOLDOWN_SECONDS, DODGE_DISTANCE, DODGE_INVULNERABILITY, DodgeButton, DodgeState,
    GameSession, Hero, HeroVitals, MoveIntent, PlayerBuild,
};
use super::{
    control_scheme::{ControlScheme, update_control_scheme},
    kit::Shape,
};

#[cfg(test)]
use super::road_collision::{HERO_MAX_X, HERO_MAX_Z, HERO_MIN_X, HERO_MIN_Z};

pub struct MobileInputPlugin;

impl Plugin for MobileInputPlugin {
    fn build(&self, app: &mut App) {
        super::road_collision::install(app);
        app.init_resource::<ControlScheme>()
            .add_systems(
                PreUpdate,
                update_control_scheme.after(bevy::input::InputSystems),
            )
            .init_resource::<TouchJoystickState>()
            .add_systems(
                Update,
                (read_move_input, move_and_dodge_hero)
                    .chain()
                    .after(SurvivalSet)
                    .before(CombatSet),
            );
    }
}

#[derive(Resource, Debug, Default)]
pub(super) struct TouchJoystickState {
    touch_id: Option<u64>,
    origin: Vec2,
}

impl TouchJoystickState {
    pub(super) fn active(&self) -> bool {
        self.touch_id.is_some()
    }

    /// Where the thumb came down.
    pub(super) fn origin(&self) -> Option<Vec2> {
        self.active().then_some(self.origin)
    }

    fn begin(&mut self, id: u64, origin: Vec2) -> bool {
        if self.touch_id.is_some() {
            return false;
        }
        self.touch_id = Some(id);
        self.origin = origin;
        true
    }

    fn clear(&mut self) {
        self.touch_id = None;
        self.origin = Vec2::ZERO;
    }
}

#[allow(clippy::too_many_arguments)]
fn read_move_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    controller: Option<Res<super::ControllerInput>>,
    touches: Res<Touches>,
    window_query: Query<(Entity, &Window), With<PrimaryWindow>>,
    mut focus_events: MessageReader<WindowFocused>,
    session: Res<GameSession>,
    vitals: Res<HeroVitals>,
    mut intent: ResMut<MoveIntent>,
    mut joystick: ResMut<TouchJoystickState>,
    mut dodge: ResMut<DodgeState>,
    dodge_buttons: Query<Ref<Interaction>, With<DodgeButton>>,
    controls: Query<
        (&ComputedNode, &UiGlobalTransform, &InheritedVisibility),
        // whoever is in the picture itself may be under the thumb: a tap is meant for them, a drag
        // steers
        (With<Interaction>, Without<super::camps::Lair>),
    >,
) {
    let primary_window = window_query.single().ok();
    let lost_focus = focus_events.read().any(|event| {
        !event.focused
            && primary_window.is_some_and(|(window_entity, _)| event.window == window_entity)
    });
    if lost_focus {
        clear_transient_input(&mut intent, &mut joystick, &mut dodge);
        return;
    }

    if session.paused || session.finished || !vitals.can_act() {
        clear_transient_input(&mut intent, &mut joystick, &mut dodge);
        return;
    }

    if joystick.touch_id.is_some_and(|id| {
        touch_tracking_ended(
            touches.get_pressed(id).is_some(),
            touches.just_released(id),
            touches.just_canceled(id),
        )
    }) {
        joystick.clear();
    }

    let mut movement = controller
        .as_ref()
        .map_or(Vec2::ZERO, |input| input.movement);
    if controller.as_ref().is_some_and(|input| input.dodge) {
        dodge.request();
    }
    for (keys, way) in [
        ([KeyCode::ArrowLeft, KeyCode::KeyA], Vec2::NEG_X),
        ([KeyCode::ArrowRight, KeyCode::KeyD], Vec2::X),
        ([KeyCode::ArrowUp, KeyCode::KeyW], Vec2::NEG_Y),
        ([KeyCode::ArrowDown, KeyCode::KeyS], Vec2::Y),
    ] {
        if keyboard.any_pressed(keys) {
            movement += way;
        }
    }
    if let Some((_, window)) = primary_window {
        // at once, not when the finger is lifted
        let dodge_pressed = dodge_buttons
            .iter()
            .any(|button| *button == Interaction::Pressed && button.is_changed());
        if keyboard.any_just_pressed([KeyCode::Space, KeyCode::ShiftLeft, KeyCode::ShiftRight])
            || dodge_pressed
        {
            dodge.request();
        }

        if !joystick.active() {
            let thumb = touches.iter_just_pressed().find(|touch| {
                let at = touch.start_position();
                steers(window.size(), at)
                    && !controls.iter().any(|(node, transform, visibility)| {
                        visibility.get()
                            && node.contains_point(*transform, at * window.scale_factor())
                    })
            });
            if let Some(thumb) = thumb {
                joystick.begin(thumb.id(), thumb.start_position());
            }
        }
        if let Some(touch) = joystick
            .touch_id
            .and_then(|touch_id| touches.get_pressed(touch_id))
        {
            movement = joystick_intent(joystick.origin, touch.position());
        }
    }

    intent.0 = movement.clamp_length_max(1.0);
}

fn clear_transient_input(
    intent: &mut MoveIntent,
    joystick: &mut TouchJoystickState,
    dodge: &mut DodgeState,
) {
    intent.0 = Vec2::ZERO;
    joystick.clear();
    dodge.requested = false;
}

/// How far the thumb goes for full speed, and how far it may tremble without a step.
const STICK_REACH: f32 = 46.0;
const STICK_REST: f32 = 8.0;

/// A thumb that comes down here steers, unless there is a button under it: the lower left of the
/// picture, on an upright phone the lower left of the deck.
pub(super) fn steers(window: Vec2, at: Vec2) -> bool {
    let (right, top) = match Shape::of(window) {
        Shape::Wide | Shape::Low => (0.45, 0.36),
        Shape::Tall => (0.42, 0.74),
    };
    at.x < window.x * right && at.y > window.y * top
}

fn touch_tracking_ended(is_pressed: bool, just_released: bool, just_canceled: bool) -> bool {
    !is_pressed || just_released || just_canceled
}

fn joystick_intent(origin: Vec2, position: Vec2) -> Vec2 {
    let drag = position - origin;
    let strength = (drag.length() - STICK_REST) / (STICK_REACH - STICK_REST);
    drag.normalize_or_zero() * strength.clamp(0.0, 1.0)
}

/// So long he slides when he dodges; he cannot be hurt a little longer than that.
const DASH_SECONDS: f32 = 0.18;

// Intent stays in screen coordinates for the joystick knob. Only the movement
// consumer converts it; without a camera they are world axes.
pub(super) fn ground_movement(input: Vec2, camera_rotation: Option<Quat>) -> Vec2 {
    let input = input.clamp_length_max(1.0);
    let Some(rotation) = camera_rotation else {
        return input;
    };
    let camera_right = rotation * Vec3::X;
    let camera_up = rotation * Vec3::Y;
    let right = camera_up.cross(Vec3::Y).normalize_or_zero();
    let up = Vec3::Y.cross(camera_right).normalize_or_zero();
    if right == Vec3::ZERO || up == Vec3::ZERO {
        return input;
    }
    let right = if right.dot(camera_right) < 0.0 {
        -right
    } else {
        right
    };
    let up = if up.dot(camera_up) < 0.0 { -up } else { up };
    let world = (right * input.x - up * input.y).normalize_or_zero() * input.length();
    Vec2::new(world.x, world.z)
}

#[allow(clippy::too_many_arguments)]
fn move_and_dodge_hero(
    time: Res<Time>,
    intent: Res<MoveIntent>,
    build: Res<PlayerBuild>,
    session: Res<GameSession>,
    mut market_effects: ResMut<MarketEffects>,
    mut vitals: ResMut<HeroVitals>,
    mut dodge: ResMut<DodgeState>,
    cast_lock: Option<Res<super::cast_lock::HeroCastLock>>,
    mut hero_query: Query<&mut Transform, With<Hero>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
) {
    if session.paused || session.finished {
        dodge.requested = false;
        return;
    }
    dodge.cooldown_remaining = (dodge.cooldown_remaining - time.delta_secs()).max(0.0);
    if !vitals.can_act() {
        dodge.requested = false;
        dodge.dash = Vec3::ZERO;
        return;
    }
    let Ok(mut transform) = hero_query.single_mut() else {
        dodge.requested = false;
        return;
    };

    let input = intent.0.clamp_length_max(1.0);
    let camera_rotation = cameras
        .iter()
        .filter(|(camera, _)| camera.is_active)
        .max_by_key(|(camera, _)| camera.order)
        .map(|(_, transform)| transform.rotation());
    if input.length_squared() > 0.01 {
        // Same input space as MoveIntent, including the initial rightward dodge.
        dodge.last_direction = input.normalize();
    }
    let movement = ground_movement(input, camera_rotation);
    if dodge.requested && dodge.ready() {
        let way = ground_movement(dodge.last_direction, camera_rotation).normalize_or_zero();
        dodge.dash = Vec3::new(way.x, 0.0, way.y) * DODGE_DISTANCE;
        dodge.cooldown_remaining = dodge_cooldown(&market_effects);
        vitals.invulnerable_remaining = vitals.invulnerable_remaining.max(DODGE_INVULNERABILITY);
        market_effects.begin_dodge_control_guard();
    }
    dodge.requested = false;
    if dodge.dash != Vec3::ZERO {
        let step = DODGE_DISTANCE / DASH_SECONDS * time.delta_secs();
        let step = dodge.dash.clamp_length_max(step);
        transform.translation = super::road_collision::sweep_and_slide(transform.translation, step);
        dodge.dash -= step;
        return;
    }

    let cast_move_scale = cast_lock.map_or(1.0, |lock| lock.move_speed_scale());
    let direction = Vec3::new(movement.x, 0.0, movement.y);
    transform.translation = super::road_collision::sweep_and_slide(
        transform.translation,
        direction * build.move_speed * cast_move_scale * time.delta_secs(),
    );
}

pub(super) fn dodge_cooldown(effects: &MarketEffects) -> f32 {
    DODGE_COOLDOWN_SECONDS * effects.dodge_cooldown_multiplier()
}

#[cfg(test)]
fn clamp_hero_position(position: &mut Vec3) {
    *position = super::road_collision::constrain(*position);
}

pub(crate) fn reset_run(world: &mut World) {
    world.insert_resource(TouchJoystickState::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera_c() -> Transform {
        Transform::from_xyz(-20.0, 25.2, 10.0).looking_at(Vec3::new(4.0, 1.2, 0.0), Vec3::Y)
    }

    #[test]
    fn ground_axes_project_right_up_and_keep_analog_diagonals_bounded() {
        for rotation in [
            camera_c().rotation,
            Transform::from_xyz(8.0, 24.0, 21.0)
                .looking_at(Vec3::ZERO, Vec3::Y)
                .rotation,
            camera_c().rotation * Quat::from_rotation_z(0.35),
        ] {
            let right = ground_movement(Vec2::X, Some(rotation));
            let up = ground_movement(Vec2::NEG_Y, Some(rotation));
            let project = |v: Vec2| rotation.inverse() * Vec3::new(v.x, 0.0, v.y);
            assert!(project(right).x > 0.0 && project(right).y.abs() < 1e-5);
            assert!(project(up).y > 0.0 && project(up).x.abs() < 1e-5);
            assert!(
                (ground_movement(Vec2::new(1.0, -1.0), Some(rotation)).length() - 1.0).abs() < 1e-5
            );
            assert!(
                (ground_movement(Vec2::new(0.3, 0.4), Some(rotation)).length() - 0.5).abs() < 1e-5
            );
        }
        assert_eq!(
            ground_movement(Vec2::ZERO, Some(camera_c().rotation)),
            Vec2::ZERO
        );
        assert_eq!(
            ground_movement(Vec2::new(0.3, -0.4), None),
            Vec2::new(0.3, -0.4)
        );
    }

    fn manual_app(camera: bool) -> (App, Entity, Entity) {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Touches>()
            .init_resource::<GameSession>()
            .init_resource::<HeroVitals>()
            .init_resource::<MoveIntent>()
            .init_resource::<TouchJoystickState>()
            .init_resource::<DodgeState>()
            .init_resource::<MarketEffects>()
            .init_resource::<PlayerBuild>()
            .add_message::<WindowFocused>()
            .add_message::<bevy::input::touch::TouchInput>()
            .add_systems(
                Update,
                (
                    bevy::input::touch::touch_screen_input_system,
                    read_move_input,
                    move_and_dodge_hero,
                )
                    .chain(),
            );
        super::super::road_collision::install(&mut app);
        let window = app
            .world_mut()
            .spawn((
                PrimaryWindow,
                Window {
                    resolution: (844, 390).into(),
                    ..default()
                },
            ))
            .id();
        let hero = app.world_mut().spawn((Hero, Transform::default())).id();
        if camera {
            let pose = camera_c();
            app.world_mut().spawn((
                Camera3d::default(),
                Camera::default(),
                pose,
                GlobalTransform::from(pose),
            ));
            app.world_mut().spawn((
                Camera3d::default(),
                Camera {
                    is_active: false,
                    order: 50,
                    ..default()
                },
                GlobalTransform::from(Transform::from_rotation(Quat::from_rotation_y(1.0))),
            ));
        }
        (app, hero, window)
    }

    #[test]
    fn arrows_controller_and_actual_touch_share_camera_relative_movement() {
        use bevy::input::touch::{TouchInput, TouchPhase};
        let mut positions = Vec::new();
        for source in 0..3 {
            let (mut app, hero, window) = manual_app(true);
            match source {
                0 => app
                    .world_mut()
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .press(KeyCode::ArrowRight),
                1 => {
                    let mut pad = super::super::ControllerInput::default();
                    pad.movement = Vec2::X;
                    app.insert_resource(pad);
                }
                _ => {
                    let thumb = Vec2::new(98.0, 310.0);
                    app.world_mut().write_message(TouchInput {
                        phase: TouchPhase::Started,
                        position: thumb,
                        window,
                        force: None,
                        id: 7,
                    });
                    app.world_mut().run_schedule(Update);
                    app.world_mut().write_message(TouchInput {
                        phase: TouchPhase::Moved,
                        position: thumb + Vec2::X * STICK_REACH * 2.0,
                        window,
                        force: None,
                        id: 7,
                    });
                }
            }
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(100));
            app.world_mut().run_schedule(Update);
            assert_eq!(
                app.world().resource::<MoveIntent>().0,
                Vec2::X,
                "joystick display remains in screen space"
            );
            let position = app.world().get::<Transform>(hero).unwrap().translation;
            let projected = camera_c().rotation.inverse() * position;
            assert!(projected.x > 0.0 && projected.y.abs() < 1e-5);
            positions.push(position);
        }
        assert!(
            positions
                .windows(2)
                .all(|pair| pair[0].distance(pair[1]) < 1e-5)
        );
    }

    #[test]
    fn without_a_camera_the_keys_mean_the_axes_of_the_world() {
        let (mut app, hero, _) = manual_app(false);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowUp);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(100));
        app.world_mut().run_schedule(Update);
        let position = app.world().get::<Transform>(hero).unwrap().translation;
        assert_eq!(position.x, 0.0);
        assert!(position.z < 0.0);
    }

    /// Runs one whole dash and not a step more.
    fn dash(app: &mut App) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(DASH_SECONDS / 9.0));
        app.world_mut().run_schedule(Update);
        while app.world().resource::<DodgeState>().dash != Vec3::ZERO {
            app.world_mut().run_schedule(Update);
        }
    }

    #[test]
    fn idle_and_upward_dodge_use_the_same_screen_ground_basis() {
        for upward in [false, true] {
            let (mut app, hero, _) = manual_app(true);
            if upward {
                app.world_mut()
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .press(KeyCode::ArrowUp);
            }
            app.world_mut().resource_mut::<DodgeState>().request();
            dash(&mut app);
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .release_all();
            let position = app.world().get::<Transform>(hero).unwrap().translation;
            assert!((position.length() - DODGE_DISTANCE).abs() < 1e-4);
            let projected = camera_c().rotation.inverse() * position;
            if upward {
                assert!(projected.y > 0.0 && projected.x.abs() < 1e-5);
            } else {
                assert!(projected.x > 0.0 && projected.y.abs() < 1e-5);
            }
        }
    }

    #[test]
    fn a_thumb_steers_from_the_lower_left_only() {
        for window in [Vec2::new(667.0, 375.0), Vec2::new(844.0, 390.0)] {
            assert!(steers(window, Vec2::new(90.0, 300.0)));
            assert!(!steers(window, Vec2::new(90.0, 60.0)), "the challenges");
            assert!(!steers(window, window - 40.0), "the dodge");
        }
        let upright = Vec2::new(390.0, 844.0);
        assert!(steers(upright, Vec2::new(70.0, 760.0)));
        assert!(!steers(upright, Vec2::new(70.0, 300.0)), "the field");
    }

    #[test]
    fn a_thumb_on_a_button_does_not_steer() {
        use bevy::input::touch::{TouchInput, TouchPhase};
        let (mut app, _, window) = manual_app(true);
        app.world_mut().spawn((
            Interaction::None,
            ComputedNode {
                size: Vec2::splat(50.0),
                ..default()
            },
            UiGlobalTransform::from_translation(Vec2::new(200.0, 350.0)),
            InheritedVisibility::VISIBLE,
        ));
        for (id, position, steering) in [
            (1, Vec2::new(200.0, 350.0), false),
            (2, Vec2::new(90.0, 300.0), true),
        ] {
            app.world_mut().write_message(TouchInput {
                phase: TouchPhase::Started,
                position,
                window,
                force: None,
                id,
            });
            app.world_mut().run_schedule(Update);
            assert_eq!(
                app.world().resource::<TouchJoystickState>().active(),
                steering
            );
        }
    }

    #[test]
    fn the_stick_rests_near_the_middle_and_is_full_at_its_edge() {
        let at = |x: f32| joystick_intent(Vec2::splat(100.0), Vec2::new(100.0 + x, 100.0));
        assert_eq!(at(STICK_REST - 0.1), Vec2::ZERO);
        let half = at((STICK_REST + STICK_REACH) * 0.5).x;
        assert!((half - 0.5).abs() < 1e-5);
        assert_eq!(at(STICK_REACH * 3.0), Vec2::X);
    }

    #[test]
    fn joystick_keeps_the_first_touch_until_it_is_cleared() {
        let mut joystick = TouchJoystickState::default();
        assert!(!joystick.active());
        assert!(joystick.begin(7, Vec2::new(80.0, 320.0)));
        assert!(!joystick.begin(11, Vec2::new(90.0, 315.0)));
        assert_eq!(joystick.touch_id, Some(7));
        assert!(joystick.active());

        joystick.clear();
        assert!(!joystick.active());
        assert!(joystick.begin(11, Vec2::new(90.0, 315.0)));
        assert_eq!(joystick.touch_id, Some(11));
    }

    #[test]
    fn release_cancel_or_missing_touch_ends_joystick_tracking() {
        assert!(!touch_tracking_ended(true, false, false));
        assert!(touch_tracking_ended(false, false, false));
        assert!(touch_tracking_ended(false, true, false));
        assert!(touch_tracking_ended(false, false, true));
    }

    #[test]
    fn a_dash_takes_its_time_covers_its_distance_and_stops_at_the_edge() {
        let (mut app, hero, _) = manual_app(false);
        app.world_mut().resource_mut::<DodgeState>().request();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(DASH_SECONDS * 0.5));
        app.world_mut().run_schedule(Update);
        let at = |app: &App| app.world().get::<Transform>(hero).unwrap().translation;
        assert!((at(&app).x - DODGE_DISTANCE * 0.5).abs() < 1e-4, "half way");
        app.world_mut().run_schedule(Update);
        assert!((at(&app).x - DODGE_DISTANCE).abs() < 1e-4);

        app.insert_resource(DodgeState {
            last_direction: Vec2::ONE,
            ..default()
        });
        app.world_mut()
            .get_mut::<Transform>(hero)
            .unwrap()
            .translation = Vec3::new(9.5, 0.0, 3.8);
        app.world_mut().resource_mut::<DodgeState>().request();
        dash(&mut app);
        assert_eq!((at(&app).x, at(&app).z), (HERO_MAX_X, HERO_MAX_Z));
    }

    #[test]
    fn the_hero_stays_between_door_breach_and_parapets() {
        for (x, z) in [(-20.0, -12.0), (20.0, 12.0), (0.0, -5.0), (0.0, 5.0)] {
            let mut position = Vec3::new(x, 0.0, z);
            clamp_hero_position(&mut position);
            assert!((HERO_MIN_X..=HERO_MAX_X).contains(&position.x));
            assert!((HERO_MIN_Z..=HERO_MAX_Z).contains(&position.z));
            assert!(position.z.abs() + 0.45 <= crate::game::road_collision::PARAPET);
        }
    }

    #[test]
    fn wind_boots_reduce_dodge_cooldown_by_fifteen_percent() {
        let (_, _, worn) = super::super::market::purchased_attribute_equipment_for_test();
        assert_eq!(
            dodge_cooldown(&MarketEffects::default()),
            DODGE_COOLDOWN_SECONDS
        );
        assert!((dodge_cooldown(&worn) - DODGE_COOLDOWN_SECONDS * 0.85).abs() < 1e-5);
    }

    #[test]
    fn collision_regression_recovers_paused_and_dead_heroes() {
        for dead in [false, true] {
            let (mut app, hero, _) = manual_app(false);
            app.world_mut().resource_mut::<GameSession>().paused = !dead;
            app.world_mut().resource_mut::<HeroVitals>().alive = !dead;
            app.world_mut()
                .get_mut::<Transform>(hero)
                .unwrap()
                .translation = Vec3::new(50., if dead { -1000. } else { 0. }, 12.);
            app.update();
            let p = app.world().get::<Transform>(hero).unwrap().translation;
            assert!(
                p.x <= HERO_MAX_X && p.z <= HERO_MAX_Z,
                "inactive hero escaped: {p:?}"
            );
            assert_eq!(p.y, if dead { -1000. } else { 0. });
        }
    }

    #[test]
    fn collision_regression_repairs_late_update_writer() {
        let (mut app, hero, _) = manual_app(false);
        app.add_systems(
            Update,
            (|mut heroes: Query<&mut Transform, With<Hero>>| {
                heroes.single_mut().unwrap().translation = Vec3::new(-90., 0., -12.);
            })
            .after(move_and_dodge_hero),
        );
        app.update();
        let p = app.world().get::<Transform>(hero).unwrap().translation;
        assert!(
            p.x >= HERO_MIN_X && p.z >= HERO_MIN_Z,
            "late writer escaped: {p:?}"
        );
    }
}
