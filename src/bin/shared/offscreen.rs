//! Draws into a picture instead of a window, one frame at a time.
use bevy::{
    app::PluginGroupBuilder,
    asset::RenderAssetUsages,
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::{Extent3d, PollType, TextureDimension, TextureFormat, TextureUsages},
        renderer::RenderDevice,
        view::screenshot::{Screenshot, save_to_disk},
    },
    window::{ExitCondition, PrimaryWindow},
    winit::WinitPlugin,
};
use std::path::PathBuf;

/// Everything but the window system. The interface measures `window`, if there is one.
pub fn plugins(window: Option<UVec2>) -> PluginGroupBuilder {
    DefaultPlugins
        .set(AssetPlugin {
            file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")),
            ..default()
        })
        .set(WindowPlugin {
            primary_window: window.map(|size| Window {
                resolution: (size.x, size.y).into(),
                ..default()
            }),
            exit_condition: ExitCondition::DontExit,
            ..default()
        })
        .set(RenderPlugin {
            synchronous_pipeline_compilation: true,
            ..default()
        })
        .disable::<WinitPlugin>()
}

pub fn picture(app: &mut App, size: UVec2) -> Handle<Image> {
    let mut picture = Image::new_uninit(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    picture.texture_descriptor.usage |= TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC;
    app.world_mut().resource_mut::<Assets<Image>>().add(picture)
}

/// One frame, until the graphics card is done with it.
pub fn draw(app: &mut App) {
    app.update();
    finish(app);
}

pub fn finish(app: &App) {
    app.world()
        .resource::<RenderDevice>()
        .wgpu_device()
        .poll(PollType::Wait {
            submission_index: None,
            timeout: None,
        })
        .expect("the graphics card answers");
}

/// The next frame goes into a file.
pub fn save(world: &mut World, picture: &Handle<Image>, file: PathBuf) {
    world
        .spawn(Screenshot::image(picture.clone()))
        .observe(save_to_disk(file));
}

#[allow(dead_code)] // the viewer has no window
pub fn window(world: &mut World) -> Entity {
    world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
        .expect("a window to measure")
}
