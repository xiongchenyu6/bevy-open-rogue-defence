//! Controller sampling and navigation of the same public controls used by pointers.
use super::{
    GameLanguage, GameSession,
    kit::{self, Frame, Shape},
};
use bevy::{prelude::*, window::PrimaryWindow};
#[path = "controller_navigation.rs"]
mod navigation;

#[derive(Component, Default)]
pub(super) struct ControllerDetailScroll;
#[derive(Component, Clone, Copy)]
pub struct ControllerScope(pub i32);
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControllerInputSet;
#[derive(Resource, Default, Debug)]
pub struct ControllerInput {
    pub movement: Vec2,
    pub dodge: bool,
    pub pause: bool,
    pub speed: i8,
    active: Option<Entity>,
    navigation: bool,
    direction: Vec2,
    previous_sticks: Vec<(Entity, Vec2, Vec2)>,
    repeat_at: f32,
}
#[derive(Resource, Default, Debug)]
pub struct ControllerFocus {
    pub entity: Option<Entity>,
    pub key: String,
    pub scope: i32,
    can_back: bool,
    owned: Vec<Entity>,
}
pub(super) struct ControllerInputPlugin;
impl Plugin for ControllerInputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ControllerInput>()
            .init_resource::<ControllerFocus>()
            .add_systems(Startup, set_up_plate)
            .add_systems(PostUpdate, tell_buttons.before(kit::Look))
            .add_systems(
                PreUpdate,
                controller
                    .in_set(ControllerInputSet)
                    .after(bevy::input::InputSystems)
                    .after(bevy::ui::UiSystems::Focus)
                    .after(super::control_scheme::update_control_scheme)
                    .before(super::AssetReadinessInputSet)
                    .before(super::SettingsInputSet),
            );
    }
}

#[derive(Component)]
struct ButtonPlate;
#[derive(Component)]
struct ButtonWords;

/// Which button does what, as long as a controller is in the hand.
fn set_up_plate(mut commands: Commands) {
    commands
        .spawn((
            ButtonPlate,
            Name::new("Controller buttons"),
            Frame::Tooltip,
            Node {
                position_type: PositionType::Absolute,
                left: px(12),
                padding: Frame::Tooltip.room(8.0, 4.0),
                ..default()
            },
            Visibility::Hidden,
            GlobalZIndex(1100),
            Pickable::IGNORE,
        ))
        .with_child((ButtonWords, kit::words("", 14.0, kit::PAPER)));
}

fn tell_buttons(
    input: Res<ControllerInput>,
    focus: Res<ControllerFocus>,
    scheme: Res<super::ControlScheme>,
    shape: Res<Shape>,
    language: Res<GameLanguage>,
    mut plates: Query<(&mut Visibility, &mut Node), With<ButtonPlate>>,
    mut words: Query<&mut Text, With<ButtonWords>>,
) {
    let (Ok((mut visibility, mut node)), Ok(mut text)) = (plates.single_mut(), words.single_mut())
    else {
        return;
    };
    visibility.set_if_neq(if scheme.controller() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    // the upper left is free on a monitor, the lower left on a phone nobody touches
    let (top, bottom) = shape.pick((px(12), auto()), (auto(), px(10)), (auto(), px(10)));
    if (node.top, node.bottom) != (top, bottom) {
        (node.top, node.bottom) = (top, bottom);
    }
    let told = if focus.scope == 0 && !input.navigation {
        language.pick(
            "A  dodge     B  buttons     Start  pause",
            "A  闪避     B  按钮     Start  暂停",
        )
    } else if focus.can_back {
        language.pick("A  choose     B  back", "A  选择     B  返回")
    } else {
        language.pick("A  choose", "A  选择")
    };
    if text.0 != told {
        text.0 = told.to_owned();
    }
}

pub fn deadzone(stick: Vec2) -> Vec2 {
    let length = stick.length();
    if length <= 0.2 {
        Vec2::ZERO
    } else {
        stick / length * ((length - 0.2) / 0.8).min(1.0)
    }
}
fn controller(world: &mut World) {
    let now = world.resource::<Time<Real>>().elapsed_secs();
    let delta = world.resource::<Time<Real>>().delta_secs();
    let mut input = world.remove_resource::<ControllerInput>().unwrap();
    input.movement = Vec2::ZERO;
    input.dodge = false;
    input.pause = false;
    input.speed = 0;
    let mut focus = world.remove_resource::<ControllerFocus>().unwrap();

    let world_controller_mode = world.resource::<super::ControlScheme>().controller();
    for entity in focus.owned.drain(..) {
        if let Some(mut interaction) = world.get_mut::<Interaction>(entity)
            && *interaction == Interaction::Pressed
            && world_controller_mode
        {
            *interaction = Interaction::None;
        }
        if !world_controller_mode {
            if let Some(mut outline) = world.get_mut::<Outline>(entity) {
                outline.color = Color::NONE;
            }
            if let Ok(mut entity) = world.get_entity_mut(entity) {
                entity.remove::<ControllerFocused>();
            }
        }
    }
    let mut pads = world.query::<(Entity, &Gamepad)>();
    let buttons = pads
        .iter(world)
        .filter(|(_, pad)| pad.get_just_pressed().next().is_some())
        .map(|(id, _)| id)
        .min_by_key(|id| id.to_bits());
    let changed_sticks = pads
        .iter(world)
        .filter(|(id, pad)| {
            let left = deadzone(pad.left_stick());
            let right = deadzone(pad.right_stick());
            let previous = input.previous_sticks.iter().find(|(old, _, _)| old == id);
            (left.length_squared() > 0.0 || right.length_squared() > 0.0)
                && previous.is_none_or(|(_, old_left, old_right)| {
                    left.distance(*old_left) > 0.1 || right.distance(*old_right) > 0.1
                })
        })
        .map(|(id, _)| id)
        .min_by_key(|id| id.to_bits());
    let deliberate = buttons.or(changed_sticks);
    input.previous_sticks = pads
        .iter(world)
        .map(|(id, pad)| (id, deadzone(pad.left_stick()), deadzone(pad.right_stick())))
        .collect();
    if let Some(id) = deliberate {
        input.active = Some(id);
        world
            .resource_mut::<super::ControlScheme>()
            .set_if_neq(super::ControlScheme::Controller);
    }
    let disconnected = input
        .active
        .is_some_and(|id| world.get::<Gamepad>(id).is_none());
    let focused = world
        .query_filtered::<&Window, With<PrimaryWindow>>()
        .iter(world)
        .next()
        .is_none_or(|w| w.focused);
    if disconnected || (!focused && input.active.is_some()) {
        input.active = None;
        input.navigation = false;
        if let Some(session) = world.get_resource::<GameSession>()
            && world_controller_mode
            && !session.paused
            && !session.finished
        {
            input.pause = true;
        }
    }
    let scheme_controller = world.resource::<super::ControlScheme>().controller();
    let sample = input
        .active
        .and_then(|id| world.get::<Gamepad>(id))
        .map(|pad| {
            (
                deadzone(pad.left_stick()),
                deadzone(pad.right_stick()),
                pad.dpad(),
                pad.just_pressed(GamepadButton::South),
                pad.just_pressed(GamepadButton::East),
                pad.just_pressed(GamepadButton::Start),
                pad.just_pressed(GamepadButton::LeftTrigger),
                pad.just_pressed(GamepadButton::RightTrigger),
                pad.just_pressed(GamepadButton::Select),
            )
        });
    if !scheme_controller {
        focus.entity = None;
        world.insert_resource(focus);
        world.insert_resource(input);
        return;
    }
    navigation::navigate(world, &mut input, &mut focus, sample, now, delta, focused);
    world.insert_resource(focus);
    world.insert_resource(input);
}
pub(super) fn reset_run(world: &mut World) {
    if let Some(mut input) = world.get_resource_mut::<ControllerInput>() {
        input.movement = Vec2::ZERO;
        input.dodge = false;
        input.pause = false;
        input.speed = 0;
        input.navigation = false;
        input.direction = Vec2::ZERO;
    }
    if world.contains_resource::<ControllerFocus>() {
        world.insert_resource(ControllerFocus::default());
    }
    for mut pad in world.query::<&mut Gamepad>().iter_mut(world) {
        pad.digital_mut().clear();
    }
}
#[derive(Component)]
pub struct ControllerDisabled;
#[derive(Component)]
pub(super) struct ControllerFocused;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn radial_deadzone_rescales_and_clamps() {
        assert_eq!(deadzone(Vec2::new(0.1, 0.1)), Vec2::ZERO);
        assert!((deadzone(Vec2::X * 0.6).x - 0.5).abs() < 0.001);
        assert!((deadzone(Vec2::ONE).length() - 1.).abs() < 0.001);
    }
    #[test]
    fn navigation_prefers_same_row() {
        assert!(
            navigation::navigation_score(Vec2::new(100., 0.), Vec2::X)
                < navigation::navigation_score(Vec2::new(20., 100.), Vec2::X)
        );
    }
}

#[cfg(test)]
#[path = "controller_input_tests.rs"]
mod ecs_tests;
