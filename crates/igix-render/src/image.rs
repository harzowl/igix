//! Display-space texture conversion, mip-chain generation and sampler setup.

use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::render::render_resource::{Extent3d, TextureDataOrder, TextureDimension, TextureFormat};
use igix_world::{Rgba8, SceneTexture, TextureAddressMode, TextureFilterMode, TextureSampler};

/// Builds a display-space Bevy image including a CPU-generated mip chain.
///
/// Pixels upload as `Rgba8Unorm` so decoded bytes stay direct display-space
/// values without sRGB decoding or linear conversion. Mip levels use 2x2 box
/// averaging; the image keeps the scene sampler's wrap and filtering policy.
#[must_use]
pub(crate) fn texture_to_image(texture: &SceneTexture) -> Image {
    texture_to_image_with_max_mip_levels(texture, u32::MAX)
}

/// Builds a display-space Bevy image capped at a maximum number of mip levels.
///
/// Atlas images use this cap so coarse mip levels stop before their filtering
/// footprint reaches neighbouring pages.
#[must_use]
pub(crate) fn texture_to_image_with_max_mip_levels(
    texture: &SceneTexture,
    max_mip_levels: u32,
) -> Image {
    let mip_chain = build_mip_chain(
        &texture.pixels,
        texture.width,
        texture.height,
        max_mip_levels,
    );
    let size = Extent3d {
        width: texture.width,
        height: texture.height,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_uninit(
        size,
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );

    image.data_order = TextureDataOrder::LayerMajor;
    image.texture_descriptor.mip_level_count = mip_chain.level_count;
    image.data = Some(mip_chain.bytes);
    image.sampler = ImageSampler::Descriptor(sampler_descriptor(texture.sampler));

    image
}

/// Builds the 1x1 opaque white fallback image for untextured sections.
#[must_use]
pub(crate) fn white_image() -> Image {
    let texture = SceneTexture::builder()
        .name("white".to_owned())
        .width(1)
        .height(1)
        .pixels(vec![Rgba8::opaque(255, 255, 255)])
        .sampler(TextureSampler::model())
        .build();

    texture_to_image(&texture)
}

/// Converts one scene sampler policy into Bevy's sampler descriptor.
#[must_use]
pub(crate) fn sampler_descriptor(sampler: TextureSampler) -> ImageSamplerDescriptor {
    ImageSamplerDescriptor {
        address_mode_u: address_mode(sampler.address_u),
        address_mode_v: address_mode(sampler.address_v),
        address_mode_w: address_mode(sampler.address_u),
        mag_filter: filter_mode(sampler.mag_filter),
        min_filter: filter_mode(sampler.min_filter),
        mipmap_filter: filter_mode(sampler.mip_filter),
        ..Default::default()
    }
}

/// Maps one scene wrap policy into Bevy's image address mode.
fn address_mode(mode: TextureAddressMode) -> ImageAddressMode {
    match mode {
        TextureAddressMode::Repeat => ImageAddressMode::Repeat,
        TextureAddressMode::ClampToEdge => ImageAddressMode::ClampToEdge,
    }
}

/// Maps one abstract texture filter mode into Bevy's filter enum.
fn filter_mode(mode: TextureFilterMode) -> ImageFilterMode {
    match mode {
        TextureFilterMode::Linear => ImageFilterMode::Linear,
        TextureFilterMode::Nearest => ImageFilterMode::Nearest,
    }
}

/// Encoded RGBA8 mip levels and the number of levels produced.
struct MipChain {
    /// Tightly packed level bytes in upload order starting at full resolution.
    bytes: Vec<u8>,

    /// Number of levels included, capped by the requested maximum.
    level_count: u32,
}

/// Builds up to `max_levels` mip levels and returns bytes plus level count.
fn build_mip_chain(pixels: &[Rgba8], width: u32, height: u32, max_levels: u32) -> MipChain {
    let mut encoded = encode_level(pixels);
    let mut levels = 1_u32;
    let mut current = pixels.to_vec();
    let mut current_width = width;
    let mut current_height = height;

    while levels < max_levels && (current_width > 1 || current_height > 1) {
        let next_width = (current_width / 2).max(1);
        let next_height = (current_height / 2).max(1);
        let next = downsample_level(
            &current,
            current_width,
            current_height,
            next_width,
            next_height,
        );

        encoded.extend_from_slice(&encode_level(&next));
        current = next;
        current_width = next_width;
        current_height = next_height;
        levels += 1;
    }

    MipChain {
        bytes: encoded,
        level_count: levels,
    }
}

/// Encodes one RGBA mip level into tightly packed unorm bytes.
fn encode_level(pixels: &[Rgba8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(pixels.len() * 4);

    for pixel in pixels {
        bytes.extend_from_slice(&[pixel.red, pixel.green, pixel.blue, pixel.alpha]);
    }

    bytes
}

/// Downsamples one level by averaging each 2x2 source block.
fn downsample_level(
    source: &[Rgba8],
    source_width: u32,
    source_height: u32,
    width: u32,
    height: u32,
) -> Vec<Rgba8> {
    let mut output = Vec::with_capacity((width * height) as usize);

    for y in 0..height {
        for x in 0..width {
            output.push(average_block(
                source,
                source_width,
                source_height,
                x * 2,
                y * 2,
            ));
        }
    }

    output
}

/// Averages the up-to-2x2 source block starting at one top-left pixel.
fn average_block(
    source: &[Rgba8],
    source_width: u32,
    source_height: u32,
    left: u32,
    top: u32,
) -> Rgba8 {
    let mut totals = [0_u32; 4];
    let mut count = 0_u32;

    for dy in 0..2 {
        for dx in 0..2 {
            let x = left + dx;
            let y = top + dy;

            if x >= source_width || y >= source_height {
                continue;
            }

            let index = (y * source_width + x) as usize;

            if let Some(pixel) = source.get(index) {
                totals[0] += u32::from(pixel.red);
                totals[1] += u32::from(pixel.green);
                totals[2] += u32::from(pixel.blue);
                totals[3] += u32::from(pixel.alpha);
                count += 1;
            }
        }
    }

    if count == 0 {
        return Rgba8::opaque(0, 0, 0);
    }

    let channel = |total: u32| -> u8 { ((total + count / 2) / count) as u8 };

    Rgba8 {
        red: channel(totals[0]),
        green: channel(totals[1]),
        blue: channel(totals[2]),
        alpha: channel(totals[3]),
    }
}
