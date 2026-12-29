//! A small float texture that the game fills anew every frame: bones of figures, light of the
//! stage, every spark. Shaders read it by texel, so none of it needs a mesh or entity of its own.
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect,
            TextureDimension, TextureFormat, TextureUsages,
        },
        renderer::RenderQueue,
        texture::GpuImage,
    },
};
use std::marker::PhantomData;

pub struct Sheet {
    pub image: Handle<Image>,
    pub texels: Vec<Vec4>,
    width: usize,
    /// Rows from the top that carry something now; the rest is not sent.
    pub filled: usize,
}

impl Sheet {
    pub fn new(world: &mut World, width: usize, height: usize) -> Self {
        let mut image = Image::new_fill(
            Extent3d {
                width: width as u32,
                height: height as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[0; 16],
            TextureFormat::Rgba32Float,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        Self {
            image: world.resource_mut::<Assets<Image>>().add(image),
            texels: vec![Vec4::ZERO; width * height],
            width,
            filled: 0,
        }
    }

    pub fn row(&mut self, row: usize) -> &mut [Vec4] {
        &mut self.texels[row * self.width..(row + 1) * self.width]
    }
}

/// A resource whose sheet goes to the graphics card every frame.
pub trait Carrier: Resource {
    fn sheet(&self) -> &Sheet;
}

/// Filled rows on their way.
#[derive(Resource)]
struct Load<T> {
    image: Option<AssetId<Image>>,
    width: usize,
    bytes: Vec<u8>,
    of: PhantomData<T>,
}

fn load<T: Carrier>(carrier: Extract<Res<T>>, mut load: ResMut<Load<T>>) {
    let sheet = carrier.sheet();
    load.image = Some(sheet.image.id());
    load.width = sheet.width;
    load.bytes.clear();
    for texel in &sheet.texels[..sheet.filled * sheet.width] {
        for value in texel.to_array() {
            load.bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
}

fn unload<T: Carrier>(
    load: Res<Load<T>>,
    images: Res<RenderAssets<GpuImage>>,
    queue: Res<RenderQueue>,
) {
    let Some(image) = load.image.and_then(|id| images.get(id)) else {
        return;
    };
    if load.bytes.is_empty() {
        return;
    }
    let bytes_per_row = (load.width * 16) as u32;
    queue.write_texture(
        TexelCopyTextureInfo {
            texture: &image.texture,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        &load.bytes,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(bytes_per_row),
            rows_per_image: None,
        },
        Extent3d {
            width: load.width as u32,
            height: load.bytes.len() as u32 / bytes_per_row,
            depth_or_array_layers: 1,
        },
    );
}

/// Sends the sheet of `T` along; without a renderer it does nothing.
pub fn carry<T: Carrier>(app: &mut App) {
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .insert_resource(Load::<T> {
            image: None,
            width: 0,
            bytes: Vec::new(),
            of: PhantomData,
        })
        .add_systems(ExtractSchedule, load::<T>)
        .add_systems(Render, unload::<T>.in_set(RenderSystems::PrepareResources));
}
