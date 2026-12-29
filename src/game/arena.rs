//! The gate, the hero in front of it and the eye that watches them. What the place looks like is
//! painted: see `stage`.
use super::{
    ArenaEntity, CaptureTarget, Core, Hero, SelectedHero,
    figures::Figure,
    resources::{GATE_POSITION, HERO_RESPAWN_POSITION},
};
use bevy::{camera::RenderTarget, prelude::*};

mod camera;
pub use camera::{BattleCamera, battle_view};

pub struct ArenaPlugin;

impl Plugin for ArenaPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_arena).add_systems(
            PostUpdate,
            (
                camera::update_battle_camera
                    .after(super::road_collision::HeroBoundarySet)
                    .before(TransformSystems::Propagate),
                camera::sync_primary_window_camera_sizes,
            )
                .before(bevy::camera::CameraUpdateSystems),
        );
    }
}

fn setup_arena(
    mut commands: Commands,
    capture_target: Option<Res<CaptureTarget>>,
    selected: Res<SelectedHero>,
) {
    commands.spawn((
        Core,
        Transform::from_translation(GATE_POSITION),
        ArenaEntity,
    ));
    commands.spawn((
        Hero,
        Figure::new(super::hero::look(selected.kind)).facing(Vec2::X),
        super::figures::NeverLost,
        Transform::from_translation(HERO_RESPAWN_POSITION),
        ArenaEntity,
    ));
    let mut camera = commands.spawn((
        battle_view(),
        BattleCamera::default(),
        Projection::from(OrthographicProjection::default_3d()),
        IsDefaultUiCamera,
    ));
    if let Some(target) = capture_target {
        camera.insert(RenderTarget::Image(target.0.clone().into()));
    }
}
