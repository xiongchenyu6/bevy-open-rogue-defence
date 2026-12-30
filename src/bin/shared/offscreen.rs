//! Draws into a picture instead of a window, one frame at a time.
use bevy::{
    app::PluginGroupBuilder,
    asset::RenderAssetUsages,
    camera::{ImageRenderTarget, RenderTarget},
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::{Extent3d, PollType, TextureDimension, TextureFormat, TextureUsages},
        renderer::RenderDevice,
        view::screenshot::{Screenshot, save_to_disk},
    },
    window::{ExitCondition, PrimaryWindow, WindowResolution},
    winit::WinitPlugin,
};
use std::{path::PathBuf, time::Instant};

/// Everything but the window system. The interface measures `window`, if there is one.
pub fn plugins(window: Option<WindowResolution>) -> PluginGroupBuilder {
    DefaultPlugins
        .set(AssetPlugin {
            file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")),
            ..default()
        })
        .set(WindowPlugin {
            primary_window: window.map(|resolution| Window {
                resolution,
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

/// `ratio` pixels of the picture are one of the interface.
pub fn picture(app: &mut App, size: UVec2, ratio: f32) -> ImageRenderTarget {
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
    ImageRenderTarget {
        handle: app.world_mut().resource_mut::<Assets<Image>>().add(picture),
        scale_factor: ratio,
    }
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

/// Prints how long a frame takes, without and with the wait for the graphics card.
pub fn measure(app: &mut App, count: usize) {
    let (mut own, mut whole) = (Vec::new(), Vec::new());
    for _ in 0..count {
        let start = Instant::now();
        app.update();
        own.push(start.elapsed().as_secs_f32() * 1e3);
        finish(app);
        whole.push(start.elapsed().as_secs_f32() * 1e3);
    }
    for (what, mut times) in [("processor", own), ("with the card", whole)] {
        times.sort_by(f32::total_cmp);
        let at = |part: f32| times[((count - 1) as f32 * part) as usize];
        println!(
            "{what}: a frame takes {:.2} ms, 95 of 100 below {:.2}, the longest {:.2}",
            at(0.5),
            at(0.95),
            at(1.0)
        );
    }
}

/// The next frame goes into a file.
pub fn save(world: &mut World, picture: &ImageRenderTarget, file: PathBuf) {
    world
        .spawn(Screenshot(RenderTarget::Image(picture.clone())))
        .observe(save_to_disk(file));
}

#[allow(dead_code)] // the viewer has no window
pub fn window(world: &mut World) -> Entity {
    world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
        .expect("a window to measure")
}
