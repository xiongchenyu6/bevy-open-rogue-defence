//! Painted pictures for the world: `*.mips.webp` files get their smaller copies while loading,
//! so that they do not shimmer when they are drawn smaller than they were painted.
use bevy::{
    asset::{AssetLoader, LoadContext, RenderAssetUsages, io::Reader},
    image::{
        CompressedImageFormats, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType,
    },
    prelude::*,
};

#[derive(Default, TypePath)]
pub struct MipsLoader;

impl AssetLoader for MipsLoader {
    type Asset = Image;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        _: &mut LoadContext<'_>,
    ) -> Result<Image, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let mut image = Image::from_buffer(
            &bytes,
            ImageType::Extension("webp"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Descriptor(ImageSamplerDescriptor {
                mipmap_filter: ImageFilterMode::Linear,
                ..ImageSamplerDescriptor::linear()
            }),
            RenderAssetUsages::RENDER_WORLD,
        )?;
        let (width, height) = (image.width() as usize, image.height() as usize);
        if let Some(data) = &mut image.data {
            let levels = append_mips(data, width, height);
            image.texture_descriptor.mip_level_count = levels;
        }
        Ok(image)
    }

    fn extensions(&self) -> &[&str] {
        &["mips.webp"]
    }
}

/// Halves an sRGB picture until one side is a single pixel, mixing light and not numbers.
fn append_mips(data: &mut Vec<u8>, mut width: usize, mut height: usize) -> u32 {
    let light: Vec<u32> = (0..256)
        .map(|value| (Srgba::gamma_function(value as f32 / 255.0) * 16383.0) as u32)
        .collect();
    let value: Vec<u8> = (0..16384)
        .map(|light| (Srgba::gamma_function_inverse(light as f32 / 16383.0) * 255.0 + 0.5) as u8)
        .collect();
    let (mut start, mut levels) = (0, 1);
    while width > 1 && height > 1 {
        let (w, h) = (width / 2, height / 2);
        let mut next = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let at = |dx: usize, dy: usize| start + ((y * 2 + dy) * width + x * 2 + dx) * 4;
                let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                for channel in 0..3 {
                    let sum: u32 = four.iter().map(|i| light[data[i + channel] as usize]).sum();
                    next.push(value[(sum / 4) as usize]);
                }
                let sum: u32 = four.iter().map(|i| u32::from(data[i + 3])).sum();
                next.push((sum / 4) as u8);
            }
        }
        start = data.len();
        data.extend_from_slice(&next);
        (width, height) = (w, h);
        levels += 1;
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smaller_copies_keep_the_light_of_the_picture() {
        // black and white squares give half the light, which is not half the number
        let mut data: Vec<u8> = (0..16)
            .flat_map(|i| [if (i % 4 + i / 4) % 2 == 0 { 255 } else { 0 }, 128, 0, 255])
            .collect();
        assert_eq!(append_mips(&mut data, 4, 4), 3);
        assert_eq!(data.len(), (16 + 4 + 1) * 4);
        assert_eq!(&data[64..68], &[188, 128, 0, 255]);
        assert_eq!(&data[80..84], &[188, 128, 0, 255]);
    }
}
