//! Lays screens out for real, with the real fonts and in windows of every shape, and looks whether
//! everything on them can be read and reached.
use super::*;
use crate::game::{
    GameLanguage,
    localization::{LocalizationPlugin, UiFont},
};
use bevy::{
    camera::{ComputedCameraValues, RenderTargetInfo, visibility::VisibilityPlugin},
    image::{ImagePlugin, TextureAtlasPlugin},
    mesh::skinning::SkinnedMeshInverseBindposes,
    picking::{InteractionPlugin, PickingPlugin},
    text::{Font, TextLayoutInfo, TextPlugin},
    time::TimeUpdateStrategy,
    ui::UiPlugin,
    window::WindowResolution,
};
use std::time::{Duration, Instant};

/// A monitor, a tablet, two phones on their side, two held upright.
pub const WINDOWS: [Vec2; 6] = [
    Vec2::new(1280.0, 720.0),
    Vec2::new(1024.0, 768.0),
    Vec2::new(844.0, 390.0),
    Vec2::new(740.0, 360.0),
    Vec2::new(390.0, 844.0),
    Vec2::new(360.0, 720.0),
];

pub fn app(window: Vec2, language: GameLanguage) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        ImagePlugin::default(),
        TextureAtlasPlugin,
        VisibilityPlugin,
        TextPlugin,
        PickingPlugin,
        InteractionPlugin,
        UiPlugin,
    ))
    .init_asset::<Mesh>()
    .init_asset::<SkinnedMeshInverseBindposes>()
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        50,
    )))
    .insert_resource(language)
    .init_resource::<ButtonInput<KeyCode>>()
    .init_resource::<ButtonInput<MouseButton>>()
    .init_resource::<Touches>()
    .init_resource::<ControlScheme>()
    .add_message::<MouseWheel>()
    .add_plugins((LocalizationPlugin, plugin));
    let size = window.as_uvec2();
    app.world_mut().spawn((
        Window {
            resolution: WindowResolution::new(size.x, size.y),
            ..default()
        },
        PrimaryWindow,
    ));
    app.world_mut().spawn((
        Camera2d,
        Camera {
            computed: ComputedCameraValues {
                target_info: Some(RenderTargetInfo {
                    physical_size: size,
                    scale_factor: 1.0,
                }),
                ..default()
            },
            ..default()
        },
    ));
    if Shape::of(window) != Shape::Wide {
        app.insert_resource(ControlScheme::Touch);
    }
    app
}

/// Runs until the fonts are there and everything has arrived in its place.
pub fn settle(app: &mut App) {
    let start = Instant::now();
    let faces = app.world().resource::<UiFont>().clone();
    let there = |app: &App, face| app.world().resource::<Assets<Font>>().contains(face);
    while !there(app, &faces.text) || !there(app, &faces.title) {
        app.update();
        assert!(start.elapsed().as_secs() < 90, "the fonts do not load");
        std::thread::sleep(Duration::from_millis(2));
    }
    for _ in 0..30 {
        app.update();
    }
}

struct Seen {
    entity: Entity,
    what: String,
    rect: Rect,
    text: bool,
    button: bool,
}

/// Every complaint about what is on the screen now.
pub fn faults(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let window = {
        let window = world.query::<&Window>().single(world).unwrap();
        Rect::from_corners(Vec2::ZERO, window.size())
    };
    let mut faults = Vec::new();
    let mut nodes = Vec::new();
    let mut query = world.query::<(
        Entity,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
        Option<&Text>,
        Option<&TextLayoutInfo>,
        Has<Button>,
        Option<&Name>,
        Option<&Children>,
    )>();
    let spans = |world: &World, children: Option<&Children>| -> String {
        children
            .into_iter()
            .flatten()
            .filter_map(|child| world.get::<TextSpan>(*child))
            .map(|span| span.0.as_str())
            .collect()
    };
    for (entity, node, transform, seen, text, layout, button, name, children) in query.iter(world) {
        if !seen.get() || (text.is_none() && !button) {
            continue;
        }
        let text = text.map(|text| format!("{}{}", text.0, spans(world, children)));
        if text.as_ref().is_some_and(String::is_empty) {
            continue;
        }
        let what = match (&text, name) {
            (Some(text), _) => format!("\"{text}\""),
            (None, Some(name)) => name.to_string(),
            (None, None) => format!("{entity}"),
        };
        let rect = Rect::from_center_size(transform.translation, node.size);
        let room = node.size * node.inverse_scale_factor;
        if let Some(layout) = layout
            && text.is_some()
            // a line that ends in a blank is that much wider than what is seen of it
            && (layout.size.y > room.y + 2.0 || layout.size.x > room.x + 6.0)
        {
            faults.push(format!("{what} needs {:.0} and has {room:.0}", layout.size));
        }
        nodes.push(Seen {
            entity,
            what,
            rect,
            text: text.is_some(),
            button,
        });
    }
    let parents = |entity: Entity| {
        std::iter::successors(
            world.get::<ChildOf>(entity).map(ChildOf::parent),
            |entity| world.get::<ChildOf>(*entity).map(ChildOf::parent),
        )
    };
    let rect = |entity: Entity| {
        let (node, transform) = (
            world.get::<ComputedNode>(entity)?,
            world.get::<UiGlobalTransform>(entity)?,
        );
        Some(Rect::from_center_size(transform.translation, node.size))
    };
    let scrolls = |entity: Entity| {
        world
            .get::<Node>(entity)
            .is_some_and(|node| node.overflow.y == OverflowAxis::Scroll)
    };
    let inside = |inner: Rect, outer: Rect| outer.inflate(2.0).union(inner) == outer.inflate(2.0);
    for node in &nodes {
        let scrolled = parents(node.entity).any(scrolls);
        let mut place = window;
        if scrolled {
            (place.min.y, place.max.y) = (f32::MIN, f32::MAX);
        }
        if !inside(node.rect, place) {
            faults.push(format!(
                "{} leaves the window: {:.0?}",
                node.what, node.rect
            ));
        }
        let plate = parents(node.entity).find(|parent| {
            matches!(
                world.get::<Frame>(*parent),
                Some(
                    Frame::Panel
                        | Frame::Plain
                        | Frame::Tooltip
                        | Frame::Button
                        | Frame::ButtonOff
                        | Frame::Gold
                        | Frame::RoundBack
                        | Frame::CardR
                        | Frame::CardSr
                        | Frame::CardSsr
                        | Frame::CardUr
                )
            )
        });
        if node.text
            && let Some(plate) = plate.and_then(rect)
            && !scrolled
            && !inside(node.rect, plate)
        {
            faults.push(format!(
                "{} leaves its plate: {:.0?} of {plate:.0?}",
                node.what, node.rect
            ));
        }
    }
    let root = |entity: Entity| {
        std::iter::once(entity)
            .chain(parents(entity))
            .find(|entity| world.get::<GlobalZIndex>(*entity).is_some())
    };
    for (i, a) in nodes.iter().enumerate() {
        for b in &nodes[i + 1..] {
            let common = a.rect.intersect(b.rect).size();
            if a.text == b.text
                && a.button == b.button
                && common.min_element() > 3.0
                && root(a.entity) == root(b.entity)
                && !parents(a.entity).any(|entity| entity == b.entity || scrolls(entity))
                && !parents(b.entity).any(|entity| entity == a.entity || scrolls(entity))
            {
                faults.push(format!("{} lies on {}", a.what, b.what));
            }
        }
    }
    faults
}

/// Something that is called `named` can be seen.
pub fn shows(app: &mut App, named: &str) -> bool {
    let world = app.world_mut();
    world
        .query::<(&Name, &InheritedVisibility)>()
        .iter(world)
        .any(|(name, seen)| name.as_str() == named && seen.get())
}

fn scene(app: &mut App) -> String {
    let world = app.world_mut();
    let window = world.query::<&Window>().single(world).unwrap().size();
    format!("{window} {:?}", world.resource::<GameLanguage>())
}

/// Something called `named` must be on the screen, and nothing that is on it may be out of place.
#[track_caller]
pub fn check(app: &mut App, named: &str) {
    settle(app);
    let scene = scene(app);
    assert!(shows(app, named), "{scene}: no {named}");
    let faults = faults(app);
    assert!(faults.is_empty(), "{scene} {named}:\n{}", faults.join("\n"));
}

/// Lets the pointer rest on everything on the page called `page` that explains itself: its words
/// must be there, whole.
#[track_caller]
pub fn point_at_everything(app: &mut App, page: &str) {
    let scene = scene(app);
    let world = app.world_mut();
    let window = Rect::from_corners(
        Vec2::ZERO,
        world.query::<&Window>().single(world).unwrap().size(),
    );
    let mut hints = Vec::new();
    let mut found = world.query::<(Entity, &Hint, &UiGlobalTransform, &InheritedVisibility)>();
    for (entity, hint, at, seen) in found.iter(world) {
        let of_page = std::iter::successors(Some(entity), |entity| {
            world.get::<ChildOf>(*entity).map(ChildOf::parent)
        })
        .any(|entity| {
            world
                .get::<Name>(entity)
                .is_some_and(|name| name.as_str() == page)
        });
        if of_page && seen.get() && window.contains(at.translation) {
            hints.push((entity, hint.title.clone(), at.translation));
        }
    }
    let mut faults = Vec::new();
    for (entity, title, at) in hints {
        crate::game::testing::point(app, Some(at));
        for _ in 0..5 {
            app.update();
        }
        let world = app.world_mut();
        if world.get::<Interaction>(entity) != Some(&Interaction::Hovered) {
            let now = world.get::<Interaction>(entity).copied();
            let place = world.get::<UiGlobalTransform>(entity);
            let place = place.map(|place| place.translation.round());
            let mut hovered = world.query::<(Entity, &Interaction, Option<&Name>)>();
            let instead: Vec<_> = (hovered.iter(world))
                .filter(|(_, state, _)| **state != Interaction::None)
                .map(|(entity, _, name)| (entity, name.map(Name::to_string)))
                .collect();
            faults.push(format!(
                "\"{title}\" at {at:.0} cannot be pointed at: {now:?}, now at {place:?}, but {instead:?}"
            ));
            continue;
        }
        let (card, node, transform, seen) = world
            .query::<(
                &Card,
                &ComputedNode,
                &UiGlobalTransform,
                &InheritedVisibility,
            )>()
            .single(world)
            .unwrap();
        let rect = Rect::from_center_size(transform.translation, node.size);
        let whole = window.union(rect) == window && rect.height() > 20.0;
        if card.of.is_none() || !seen.get() || !whole {
            faults.push(format!(
                "the words of \"{title}\" at {at:.0} lie at {rect:.0?}"
            ));
        }
        faults.extend(self::faults(app));
    }
    crate::game::testing::point(app, None);
    assert!(faults.is_empty(), "{scene} {page}:\n{}", faults.join("\n"));
}
