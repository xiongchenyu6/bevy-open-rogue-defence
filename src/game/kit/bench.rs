//! Lays screens out for real, with the real fonts and in windows of every shape, and looks whether
//! everything on them can be read and reached.
use super::*;
use crate::game::{
    GameLanguage,
    localization::{LocalizationPlugin, UiFont},
};
use bevy::{
    camera::{ComputedCameraValues, RenderTargetInfo, visibility::VisibilityPlugin},
    ecs::system::RunSystemOnce,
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
pub const WINDOWS: [Vec2; 7] = [
    Vec2::new(1280.0, 720.0),
    Vec2::new(1280.0, 800.0),
    Vec2::new(1024.0, 768.0),
    Vec2::new(844.0, 390.0),
    Vec2::new(740.0, 360.0),
    Vec2::new(390.0, 844.0),
    Vec2::new(360.0, 720.0),
];

/// Such a window on the screen it is found on: a phone has two pixels for each one of a monitor.
pub fn screen(window: Vec2) -> (WindowResolution, RenderTargetInfo) {
    let scale_factor = Shape::of(window).pick(1.0, 2.0, 2.0);
    let physical_size = (window * scale_factor).as_uvec2();
    (
        WindowResolution::new(physical_size.x, physical_size.y)
            .with_scale_factor_override(scale_factor),
        RenderTargetInfo {
            physical_size,
            scale_factor,
        },
    )
}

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
    let (resolution, target) = screen(window);
    app.world_mut().spawn((
        Window {
            resolution,
            ..default()
        },
        PrimaryWindow,
    ));
    app.world_mut().spawn((
        Camera2d,
        Camera {
            computed: ComputedCameraValues {
                target_info: Some(target),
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

/// Something on the screen, measured in the pixels of the layout.
struct Seen {
    entity: Entity,
    what: String,
    rect: Rect,
    /// what is painted of it: the letters of a text
    ink: Rect,
    text: bool,
    button: bool,
}

/// So much air there is between the letters of a text and the painted edge of its plate.
const AIR: f32 = 3.0;

fn place(node: &ComputedNode, at: &UiGlobalTransform) -> Rect {
    let rect = Rect::from_center_size(at.translation, node.size);
    scaled(rect, node.inverse_scale_factor)
}

/// The inner side of the painted edge of a plate and how much of its corners is cut off, as the
/// engine really draws it.
fn clear(world: &World, plate: Entity) -> Option<(Rect, f32)> {
    let rect = place(world.get(plate)?, world.get(plate)?);
    let piece = world.get::<Frame>(plate)?.piece();
    let NodeImageMode::Sliced(slicer) = &world.get::<ImageNode>(plate)?.image_mode else {
        return Some((rect, 0.0));
    };
    // see `compute_texture_slices` in the engine
    let scale = (rect.size() / piece.rect.size()).min_element();
    let scale = scale.min(slicer.max_corner_scale);
    Some((rect.inflate(-piece.edge * scale), piece.corner * scale))
}

/// How far something keeps from the edge around it; below zero it lies on it.
fn air(inner: Rect, (clear, corner): (Rect, f32)) -> f32 {
    let (near, far) = (inner.min - clear.min, clear.max - inner.max);
    let sides = near.min_element().min(far.min_element());
    let corners = [
        near.x + near.y,
        near.x + far.y,
        far.x + near.y,
        far.x + far.y,
    ];
    let corners = corners.into_iter().fold(f32::MAX, f32::min) - corner;
    sides.min(corners * std::f32::consts::FRAC_1_SQRT_2)
}

/// How much wider than high the last line of a text is, if hardly anything stands on it.
fn alone(layout: &TextLayoutInfo) -> Option<f32> {
    let last = layout.glyphs.iter().map(|glyph| glyph.line_index).max()?;
    let line = (layout.glyphs.iter())
        .filter(|glyph| glyph.line_index == last && !glyph.atlas_info.rect.is_empty())
        .map(|glyph| Rect::from_center_size(glyph.position, glyph.atlas_info.rect.size()))
        .reduce(|all, letter| all.union(letter))?;
    let wide = line.width() / line.height();
    (last > 0 && wide < 1.7).then_some(wide)
}

/// A full-width sign has its own room: a space behind it is left over from two joined sentences.
fn gaping(text: &str) -> bool {
    let letters: Vec<char> = text.chars().collect();
    (letters.windows(2))
        .any(|pair| "。，；：！？、」）".contains(pair[0]) && [' ', TIE].contains(&pair[1]))
}

/// Every complaint about what is on the screen now.
pub fn faults(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let window = {
        let window = world.query::<&Window>().single(world).unwrap().size();
        Rect::from_corners(Vec2::ZERO, window / world.resource::<UiScale>().0)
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
    for (entity, node, at, seen, text, layout, button, name, children) in query.iter(world) {
        let pictured = world.get::<ImageNode>(entity).is_some();
        if !seen.get() || (text.is_none() && !button && !pictured) {
            continue;
        }
        let text = text.map(|text| format!("{}{}", text.0, spans(world, children)));
        if text.as_ref().is_some_and(String::is_empty) {
            continue;
        }
        let what = match (&text, name, world.get::<Icon>(entity)) {
            (Some(text), ..) => format!("\"{text}\""),
            (None, Some(name), _) => name.to_string(),
            (None, None, Some(icon)) => format!("the picture of {}", icon.0),
            (None, None, None) => format!("{:?} {entity}", world.get::<Frame>(entity)),
        };
        if text.as_deref().is_some_and(gaping) {
            faults.push(format!("{what} has a space behind a full-width sign"));
        }
        let rect = place(node, at);
        let mut ink = rect;
        if let Some(layout) = layout
            && text.is_some()
        {
            let room = rect.size();
            // a line that ends in a blank is that much wider than what is seen of it
            if layout.size.y > room.y + 2.0 || layout.size.x > room.x + 6.0 {
                faults.push(format!("{what} needs {:.0} and has {room:.0}", layout.size));
            }
            let corner = rect.min
                + node.content_box().min * node.inverse_scale_factor
                + node.size * 0.5 * node.inverse_scale_factor;
            let letters = layout.glyphs.iter().filter_map(|glyph| {
                let size = glyph.atlas_info.rect.size();
                let letter = Rect::from_center_size(glyph.position, size);
                (size.min_element() > 0.0).then(|| scaled(letter, node.inverse_scale_factor))
            });
            if let Some(all) = letters.reduce(|all, letter| all.union(letter)) {
                ink = Rect::from_corners(corner + all.min, corner + all.max);
            }
            if let Some(alone) = alone(layout) {
                faults.push(format!(
                    "{what} ends with a line that is {alone:.1} as wide as high"
                ));
            }
        }
        nodes.push(Seen {
            entity,
            what,
            rect,
            ink,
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
    let scrolls = |entity: Entity| {
        world
            .get::<Node>(entity)
            .is_some_and(|node| node.overflow.y == OverflowAxis::Scroll)
    };
    let inside = |inner: Rect, outer: Rect| outer.inflate(2.0).union(inner) == outer.inflate(2.0);
    // what is scrolled is seen as far as its place reaches
    let seen = |rect: Rect, view: Option<Entity>| {
        let view = view.and_then(|view| Some(place(world.get(view)?, world.get(view)?)));
        view.map_or(rect, |view| Rect {
            min: Vec2::new(rect.min.x, view.min.y),
            max: Vec2::new(rect.max.x, view.max.y),
        })
    };
    // a plate goes by the first words on it
    let head = |plate: Entity| {
        nodes
            .iter()
            .find(|node| node.text && parents(node.entity).any(|parent| parent == plate))
            .map_or("nothing", |node| node.what.as_str())
    };
    for node in &nodes {
        let view = parents(node.entity).find(|parent| scrolls(*parent));
        if (node.text || node.button) && !inside(seen(node.rect, view), window) {
            let place = node.rect;
            faults.push(format!("{} leaves the window: {place:.0?}", node.what));
        }
        let frame = world.get::<Frame>(node.entity);
        let plate = parents(node.entity).find(|parent| world.get::<Frame>(*parent).is_some());
        let Some((plate, around)) = plate.and_then(|plate| Some((plate, clear(world, plate)?)))
        else {
            continue;
        };
        // a plate that is scrolled itself goes along with what lies on it
        let view =
            view.filter(|view| *view == plate || parents(*view).any(|parent| parent == plate));
        // a number key hangs on the edge of its card, the bosses stand on the bar of the march
        let hangs = frame == Some(&Frame::RoundBack)
            || !node.text && world.get::<Frame>(plate) == Some(&Frame::Bar);
        if hangs {
            continue;
        }
        let air = air(seen(node.ink, view), around);
        let wanted = match world.get::<Frame>(plate) {
            // a pixel of the coarsest window: nodes are rounded to whole ones
            _ if !node.text => -1.2,
            Some(Frame::Bar | Frame::RoundBack) => 0.0,
            _ => AIR,
        };
        if air < wanted {
            faults.push(format!(
                "{} lies {:.1} too far on the edge of its {:?} of {}: {:.0?} of {:.0?}{}",
                node.what,
                wanted - air,
                world.get::<Frame>(plate).unwrap(),
                head(plate),
                node.ink,
                around.0,
                if view.is_some() { ", scrolled" } else { "" },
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
            if (a.text || a.button)
                && a.text == b.text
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

/// Something called `named` has to be on the screen, and nothing that is on it may be out of place.
#[must_use]
pub fn check(app: &mut App, named: &str) -> Vec<String> {
    settle(app);
    let scene = scene(app);
    if !shows(app, named) {
        return vec![format!("{scene}: no {named}")];
    }
    let faults = faults(app).into_iter();
    faults
        .map(|fault| format!("{scene} {named}: {fault}"))
        .collect()
}

/// Every fault of a test at once, and each of them once.
#[track_caller]
pub fn none(faults: Vec<String>) {
    let faults: std::collections::BTreeSet<_> = faults.into_iter().collect();
    let faults: Vec<_> = faults.into_iter().collect();
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

/// Lets the pointer rest on everything on the page called `page` that explains itself: its words
/// have to be there, whole, and cover nothing else that can be chosen.
#[must_use]
pub fn point_at_everything(app: &mut App, page: &str) -> Vec<String> {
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
        let card = scaled(rect, node.inverse_scale_factor);
        let others = world.run_system_once(move |others: Others| others.around(entity));
        for (other, choice) in others.unwrap() {
            if choice && card.intersect(other).size().min_element() > 1.0 {
                faults.push(format!(
                    "the words of \"{title}\" cover the choice at {other:.0?}: {card:.0?}"
                ));
            }
        }
        faults.extend(self::faults(app));
    }
    crate::game::testing::point(app, None);
    (faults.into_iter())
        .map(|fault| format!("{scene} {page}: {fault}"))
        .collect()
}
