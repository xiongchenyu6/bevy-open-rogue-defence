//! The camera stands where the painting was painted from. It follows the hero half way, so that the
//! gate and the breach stay in sight, and never shows what lies beyond the edge of the painting.
use bevy::{
    camera::{RenderTarget, ScalingMode},
    core_pipeline::tonemapping::Tonemapping,
    post_process::bloom::{Bloom, BloomPrefilter},
    prelude::*,
    window::{PrimaryWindow, WindowRef},
};

use super::super::{
    Hero, HeroVitals,
    stage::{CAMERA_DISTANCE, Place, Stage},
};

/// Metres across a desktop window.
const WIDE: f32 = 23.0;
/// The least and the most that is seen from top to bottom.
const TALL: (f32, f32) = (12.4, 20.4);
/// Share of an upright window that shows the field; the rest belongs to the hands.
pub(crate) const UPRIGHT_FIELD: f32 = 0.6;
/// What it looks at while the hero stands in the middle of the road, in metres from the middle of
/// the painting.
const REST: Vec2 = Vec2::new(-0.8, 1.5);
const FOLLOW: Vec2 = Vec2::new(0.5, 0.4);
/// By so much it closes in at the end.
const CLOSER: f32 = 0.2;
/// How quickly it catches up, per second.
const QUICK: f32 = 5.0;
const CHEST: Vec3 = Vec3::new(0.0, 1.2, 0.0);

/// The player's view. Captures that bring their own remove it.
#[derive(Component, Default)]
pub struct BattleCamera {
    /// What it looks at, in metres from the middle of the painting.
    middle: Option<Vec2>,
    /// Blows throw it off for a moment: metres on the painting.
    pub(crate) shake: Vec2,
    /// And pull it closer: 0.05 is five percent.
    pub(crate) punch: f32,
    /// How far it has closed in on the hero at the end of a battle, 0..1.
    pub(crate) close: f32,
    /// It goes to see somebody else for a moment.
    pub(crate) visit: Option<Vec3>,
}

/// How the battlefield is shown: colours exactly as they were painted, and a halo around whatever
/// is brighter than paint can be.
pub fn battle_view() -> impl Bundle {
    (
        Camera3d::default(),
        Tonemapping::None,
        Bloom {
            intensity: 0.22,
            low_frequency_boost: 0.4,
            prefilter: BloomPrefilter {
                threshold: 1.0,
                threshold_softness: 0.3,
            },
            ..Bloom::OLD_SCHOOL
        },
        Msaa::Sample4,
    )
}

/// Metres that the window shows, and the share of its height that shows the field. At the end of a
/// battle (`close`) nothing is left for the hands to do and the field gets all of it.
fn framing(window: Vec2, close: f32) -> (Vec2, f32) {
    let aspect = (window.x / window.y).clamp(0.2, 5.0);
    let hands = if aspect < 1.0 {
        1.0 - UPRIGHT_FIELD
    } else {
        0.0
    };
    let field = 1.0 - hands * (1.0 - close);
    let tall = (WIDE / aspect).clamp(TALL.0, TALL.1) / field;
    (Vec2::new(tall * aspect, tall), field)
}

fn on_painting(place: &Place, at: Vec3) -> Vec2 {
    let d = at - place.centre;
    Vec2::new(d.dot(place.right), d.dot(place.up))
}

/// The middle of the view for somebody at `at`.
fn aim(place: &Place, window: Vec2, at: Vec3, close: f32) -> Vec2 {
    let (span, field) = framing(window, close);
    let seen = Vec2::new(span.x, span.y * field);
    let room = ((place.size - seen) * 0.5).max(Vec2::ZERO);
    let there = on_painting(place, at + CHEST) - REST;
    // a window that is narrower than the road has to go further with the hero
    let follow = FOLLOW + (1.0 - FOLLOW) * (1.0 - seen.x / WIDE).clamp(0.0, 1.0);
    (REST + there * follow).clamp(-room, room)
}

fn pose(place: &Place, window: Vec2, middle: Vec2, close: f32) -> Transform {
    let (span, field) = framing(window, close);
    let v = middle.y - span.y * (1.0 - field) * 0.5;
    let at = place.centre + place.right * middle.x + place.up * v - place.look * CAMERA_DISTANCE;
    Transform::from_translation(at).looking_to(place.look, place.up)
}

pub(super) fn update_battle_camera(
    time: Res<Time>,
    windows: Query<&Window, With<PrimaryWindow>>,
    stage: Res<Stage>,
    vitals: Res<HeroVitals>,
    heroes: Query<&Transform, (With<Hero>, Without<BattleCamera>)>,
    mut cameras: Query<(&mut Transform, &mut Projection, &mut BattleCamera), Without<Hero>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let size = Vec2::new(window.width().max(1.0), window.height().max(1.0));
    for (mut transform, mut projection, mut camera) in &mut cameras {
        let close = camera.close;
        let (span, field) = framing(size, close);
        let tall = span.y * (1.0 - camera.punch) * (1.0 - CLOSER * close);
        // Dereferencing alone marks a projection changed, and the 2D camera on the same window
        // would then see another size for a frame.
        let stale = match projection.as_ref() {
            Projection::Orthographic(lens) => !matches!(
                lens.scaling_mode,
                ScalingMode::FixedVertical { viewport_height } if viewport_height == tall
            ),
            _ => continue,
        };
        if stale && let Projection::Orthographic(lens) = &mut *projection {
            lens.scaling_mode = ScalingMode::FixedVertical {
                viewport_height: tall,
            };
        }
        let goal = heroes
            .single()
            .ok()
            .filter(|_| vitals.alive || close > 0.0)
            .map(|hero| hero.translation)
            .into_iter()
            .chain(camera.visit)
            .last()
            .map(|at| {
                let there = on_painting(&stage.place, at + CHEST);
                aim(&stage.place, size, at, close).lerp(there, close)
            });
        let middle = match (camera.middle, goal) {
            (None, None) => REST,
            (None, Some(goal)) => goal,
            (Some(now), None) => now,
            (Some(now), Some(goal)) if now.distance_squared(goal) < 1e-6 => goal,
            (Some(now), Some(goal)) => now.lerp(goal, 1.0 - (-QUICK * time.delta_secs()).exp()),
        };
        let room = ((stage.place.size - span * Vec2::new(1.0, field)) * 0.5).max(Vec2::ZERO);
        // a resized window may not show the edge either
        let middle = middle.clamp(-room, room);
        if camera.middle != Some(middle) {
            camera.middle = Some(middle);
        }
        let shaken = (middle + camera.shake).clamp(-room, room);
        transform.set_if_neq(pose(&stage.place, size, shaken, close));
    }
}

/// Programmatic display-mode restoration can change Window.resolution before
/// Winit emits WindowResized. Refresh every camera sharing that primary window
/// together, including the damage-number overlay, before Bevy computes targets.
pub(super) fn sync_primary_window_camera_sizes(
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    mut cameras: Query<(&Camera, &RenderTarget, &mut Projection)>,
) {
    let Ok((primary, window)) = windows.single() else {
        return;
    };
    let size = window.physical_size();
    for (camera, target, mut projection) in &mut cameras {
        let primary_target = match target {
            RenderTarget::Window(WindowRef::Primary) => true,
            RenderTarget::Window(WindowRef::Entity(entity)) => *entity == primary,
            _ => false,
        };
        if primary_target && camera.physical_target_size() != Some(size) {
            projection.set_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::super::{
            combat::ARRIVALS,
            road_collision::{HERO_MAX_X, HERO_MAX_Z, HERO_MIN_X, HERO_MIN_Z},
        },
        *,
    };

    const WINDOWS: [Vec2; 7] = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1479.0, 1054.0),
        Vec2::new(2560.0, 1080.0),
        Vec2::new(844.0, 390.0),
        Vec2::new(667.0, 375.0),
        Vec2::new(390.0, 844.0),
        Vec2::new(320.0, 240.0),
    ];

    fn place() -> Place {
        Place::of_chapter(0).1
    }

    /// Where a point is seen, 0..1 from the lower left corner of the window.
    fn seen(place: &Place, window: Vec2, middle: Vec2, at: Vec3) -> Vec2 {
        let (span, _) = framing(window, 0.0);
        let eye = pose(place, window, middle, 0.0);
        let d = at - eye.translation;
        Vec2::new(d.dot(*eye.right()), d.dot(*eye.up())) / span + 0.5
    }

    fn corners() -> impl Iterator<Item = Vec3> {
        [HERO_MIN_X, HERO_MAX_X]
            .into_iter()
            .flat_map(|x| [HERO_MIN_Z, HERO_MAX_Z].map(|z| Vec3::new(x, 0.0, z)))
    }

    #[test]
    fn the_whole_hero_is_seen_wherever_the_rules_let_him_go() {
        let place = place();
        for window in WINDOWS {
            let (_, field) = framing(window, 0.0);
            for at in corners() {
                let middle = aim(&place, window, at, 0.0);
                for part in [Vec3::ZERO, Vec3::Y * 2.6] {
                    let on = seen(&place, window, middle, at + part);
                    assert!(
                        on.x > 0.03 && on.x < 0.97 && on.y > 1.0 - field && on.y < 1.0,
                        "{window} {at}: {on}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_edge_of_the_painting_is_never_seen() {
        let place = place();
        for window in WINDOWS {
            let (span, field) = framing(window, 0.0);
            for at in corners() {
                let middle = aim(&place, window, at, 0.0);
                let reach = middle.abs() + span * Vec2::new(0.5, field * 0.5);
                assert!(
                    (reach * 2.0).cmple(place.size + 1e-3).all(),
                    "{window} {at}: {reach}"
                );
            }
        }
    }

    #[test]
    fn a_desktop_shows_gate_and_breach_together() {
        let place = place();
        let window = Vec2::new(1280.0, 720.0);
        let middle = aim(&place, window, Vec3::ZERO, 0.0);
        for at in [
            super::super::super::resources::GATE_POSITION,
            Vec3::new(15.0, 0.0, 0.0),
        ] {
            let on = seen(&place, window, middle, at);
            assert!(
                on.cmpgt(Vec2::ZERO).all() && on.cmplt(Vec2::ONE).all(),
                "{at}: {on}"
            );
        }
    }

    fn fixture(size: (u32, u32), point: Vec3) -> (App, Entity, Entity, Entity) {
        let mut app = App::new();
        app.init_resource::<HeroVitals>()
            .init_resource::<Time>()
            .insert_resource(Stage::of(place()))
            .add_systems(
                PostUpdate,
                update_battle_camera.before(bevy::camera::CameraUpdateSystems),
            );
        let window = app
            .world_mut()
            .spawn((
                Window {
                    resolution: size.into(),
                    ..default()
                },
                PrimaryWindow,
            ))
            .id();
        let hero = app
            .world_mut()
            .spawn((Hero, Transform::from_translation(point)))
            .id();
        let camera = app
            .world_mut()
            .spawn((
                Transform::default(),
                Projection::from(OrthographicProjection::default_3d()),
                BattleCamera::default(),
            ))
            .id();
        (app, window, hero, camera)
    }

    fn tick(app: &mut App, seconds: f32) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(seconds));
        app.update();
    }

    fn move_to(app: &mut App, entity: Entity, at: Vec3) {
        app.world_mut()
            .get_mut::<Transform>(entity)
            .unwrap()
            .translation = at;
    }

    fn eye(app: &App, camera: Entity) -> Vec3 {
        app.world().get::<Transform>(camera).unwrap().translation
    }

    #[test]
    fn it_goes_to_see_a_boss_and_comes_back_to_the_hero() {
        let (mut app, _, _, camera) = fixture((1280, 720), Vec3::new(-3.4, 0.0, 0.0));
        let rest = |app: &mut App| {
            for _ in 0..240 {
                tick(app, 0.016);
            }
            eye(app, camera)
        };
        let home = rest(&mut app);
        let boss = Vec3::new(ARRIVALS.0, 0.0, 0.0);
        let mut view = app.world_mut().get_mut::<BattleCamera>(camera).unwrap();
        view.visit = Some(boss);
        rest(&mut app);
        let view = app.world().get::<BattleCamera>(camera).unwrap();
        let on = seen(
            &place(),
            Vec2::new(1280.0, 720.0),
            view.middle.unwrap(),
            boss + CHEST,
        );
        assert!(
            on.cmpgt(Vec2::splat(0.15)).all() && on.cmplt(Vec2::splat(0.85)).all(),
            "{on}"
        );
        let mut view = app.world_mut().get_mut::<BattleCamera>(camera).unwrap();
        view.visit = None;
        assert!(rest(&mut app).distance(home) < 0.01);
    }

    #[test]
    fn it_glides_after_the_hero_and_comes_to_rest() {
        let (mut app, _, hero, camera) = fixture((1280, 720), Vec3::ZERO);
        tick(&mut app, 0.016);
        let start = eye(&app, camera);
        let there = Vec3::new(8.0, 0.0, 2.0);
        move_to(&mut app, hero, there);
        tick(&mut app, 0.016);
        let first = eye(&app, camera).distance(start);
        assert!(first > 0.0 && first < 0.6, "{first}");
        for _ in 0..240 {
            tick(&mut app, 0.016);
        }
        let place = place();
        let window = Vec2::new(1280.0, 720.0);
        let goal = pose(&place, window, aim(&place, window, there, 0.0), 0.0).translation;
        assert!(eye(&app, camera).distance(goal) < 0.01);
        let rest = eye(&app, camera);
        tick(&mut app, 0.016);
        assert_eq!(eye(&app, camera), rest);
    }

    #[test]
    fn it_stays_where_the_hero_fell_and_ignores_a_removed_marker() {
        let (mut app, _, hero, camera) = fixture((1280, 720), Vec3::ZERO);
        tick(&mut app, 0.016);
        let before = eye(&app, camera);
        app.world_mut().resource_mut::<HeroVitals>().alive = false;
        move_to(&mut app, hero, Vec3::new(9.0, -1000.0, 0.0));
        tick(&mut app, 0.5);
        assert_eq!(eye(&app, camera), before);
        app.world_mut().entity_mut(camera).remove::<BattleCamera>();
        let own = Vec3::new(10.0, 24.0, 21.0);
        move_to(&mut app, camera, own);
        tick(&mut app, 0.5);
        assert_eq!(eye(&app, camera), own);
    }

    #[test]
    fn blows_shake_it_but_never_past_the_edge() {
        let (mut app, _, _, camera) = fixture((1280, 720), Vec3::ZERO);
        tick(&mut app, 0.016);
        let still = eye(&app, camera);
        app.world_mut()
            .get_mut::<BattleCamera>(camera)
            .unwrap()
            .shake = Vec2::new(0.3, 0.0);
        tick(&mut app, 0.016);
        assert!((eye(&app, camera).distance(still) - 0.3).abs() < 1e-3);
        app.world_mut()
            .get_mut::<BattleCamera>(camera)
            .unwrap()
            .shake = Vec2::ZERO;
        tick(&mut app, 0.016);
        assert!(eye(&app, camera).distance(still) < 1e-4);
    }

    #[derive(Resource, Default)]
    struct CameraChanges(Vec<(bool, bool)>);

    fn record_camera_changes(
        cameras: Query<(Ref<Projection>, Ref<Transform>), With<BattleCamera>>,
        mut changes: ResMut<CameraChanges>,
    ) {
        let (projection, transform) = cameras.single().unwrap();
        changes
            .0
            .push((projection.is_changed(), transform.is_changed()));
    }

    #[test]
    fn unchanged_camera_does_not_dirty_projection_or_transform() {
        let (mut app, window, hero, _) = fixture((1280, 720), Vec3::ZERO);
        app.init_resource::<CameraChanges>()
            .add_systems(Last, record_camera_changes);
        tick(&mut app, 0.016);
        tick(&mut app, 0.016);
        let last = |app: &App| app.world().resource::<CameraChanges>().0.last().copied();
        assert_eq!(last(&app), Some((false, false)));
        move_to(&mut app, hero, Vec3::new(8.0, 0.0, 2.0));
        tick(&mut app, 0.016);
        assert_eq!(last(&app), Some((false, true)));
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(390.0, 844.0);
        tick(&mut app, 0.016);
        assert_eq!(last(&app), Some((true, true)));
    }

    #[derive(Resource, Default)]
    struct TargetProjectionChanges(Vec<bool>);

    fn record_target_projection_changes(
        cameras: Query<Ref<Projection>, With<Camera>>,
        mut changes: ResMut<TargetProjectionChanges>,
    ) {
        changes.0 = cameras
            .iter()
            .map(|projection| projection.is_changed())
            .collect();
    }

    #[test]
    fn paired_camera_programmatic_resize_is_synchronized_before_bevy_update() {
        use bevy::{
            render::{camera::camera_system, texture::ManualTextureViews},
            window::{WindowCreated, WindowResized, WindowScaleFactorChanged},
        };

        let (mut app, window, _, camera) = fixture((1280, 720), Vec3::ZERO);
        app.init_resource::<Assets<Image>>()
            .init_resource::<ManualTextureViews>()
            .init_resource::<TargetProjectionChanges>()
            .add_systems(Last, record_target_projection_changes)
            .add_message::<WindowCreated>()
            .add_message::<WindowResized>()
            .add_message::<WindowScaleFactorChanged>()
            .add_message::<AssetEvent<Image>>()
            .add_systems(PostUpdate, camera_system.after(update_battle_camera));
        app.world_mut()
            .entity_mut(camera)
            .insert((Camera::default(), RenderTarget::default()));
        let overlay = app
            .world_mut()
            .spawn((
                Camera::default(),
                RenderTarget::default(),
                Projection::from(OrthographicProjection::default_2d()),
            ))
            .id();
        app.update();
        let sizes = |app: &App| {
            [camera, overlay].map(|entity| {
                app.world()
                    .get::<Camera>(entity)
                    .unwrap()
                    .physical_target_size()
                    .unwrap()
            })
        };
        assert_eq!(sizes(&app), [UVec2::new(1280, 720); 2]);
        // Display restoration can update Window.resolution before Winit posts
        // WindowResized. A no-op 3D Projection write used to refresh only that
        // camera here, while the same-target overlay retained its old size.
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(1600.0, 900.0);
        app.update();
        assert_eq!(sizes(&app), [UVec2::new(1280, 720); 2]);
        // Actual Bevy camera_system negative: when only the 3D projection is
        // dirty, its cached target refreshes but its overlay remains stale.
        app.world_mut()
            .get_mut::<Projection>(camera)
            .unwrap()
            .set_changed();
        app.update();
        assert_eq!(sizes(&app), [UVec2::new(1600, 900), UVec2::new(1280, 720)]);
        app.add_systems(
            PostUpdate,
            sync_primary_window_camera_sizes.before(camera_system),
        );
        app.update();
        assert_eq!(sizes(&app), [UVec2::new(1600, 900); 2]);
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(1280.0, 720.0);
        app.update();
        assert_eq!(sizes(&app), [UVec2::new(1280, 720); 2]);
        // A portrait transition also changes the production vertical span;
        // synchronizing all primary-target cameras is still required.
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(390.0, 844.0);
        app.update();
        assert_eq!(sizes(&app), [UVec2::new(390, 844); 2]);
        app.update();
        assert_eq!(
            app.world().resource::<TargetProjectionChanges>().0,
            [false, false]
        );
    }
}
