use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler};
use bevy::render::render_resource::{TextureDataOrder, TextureDimension, TextureFormat};
use igix_world::{Rgba8, SceneTexture, TextureAddressMode, TextureFilterMode, TextureSampler};

use crate::image::{
    sampler_descriptor, texture_to_image, texture_to_image_with_max_mip_levels, white_image,
};

#[test]
fn textures_upload_display_space_bytes_with_box_filtered_mips_and_sampler_policy() {
    let pixels = vec![
        pixel(255, 0, 0, 255),
        pixel(0, 255, 0, 255),
        pixel(0, 0, 255, 255),
        pixel(255, 255, 0, 255),
        pixel(0, 255, 255, 255),
        pixel(255, 0, 255, 255),
    ];
    let texture = SceneTexture {
        name: "odd".to_owned(),
        width: 3,
        height: 2,
        pixels,
        sampler: TextureSampler::model(),
        has_alpha: false,
    };
    let image = texture_to_image(&texture);

    assert_eq!(image.texture_descriptor.size.width, 3);
    assert_eq!(image.texture_descriptor.size.height, 2);
    assert_eq!(image.texture_descriptor.dimension, TextureDimension::D2);
    assert_eq!(image.texture_descriptor.format, TextureFormat::Rgba8Unorm);
    assert_eq!(image.data_order, TextureDataOrder::LayerMajor);
    assert_eq!(image.texture_descriptor.mip_level_count, 2);

    let data = image.data.as_deref().expect("pixel bytes");
    let (top, mip) = data.split_at(6 * 4);

    assert_eq!(&top[0..4], &[255, 0, 0, 255]);
    assert_eq!(&top[12..16], &[255, 255, 0, 255]);
    assert_eq!(mip.len(), 4);
    assert_eq!(mip[0], 128);
    assert_eq!(mip[1], 191);
    assert_eq!(mip[2], 64);
    assert_eq!(mip[3], 255);

    let ImageSampler::Descriptor(sampler) = image.sampler else {
        panic!("custom descriptor sampler expected");
    };

    assert_eq!(sampler.address_mode_u, ImageAddressMode::Repeat);
    assert_eq!(sampler.address_mode_v, ImageAddressMode::Repeat);
    assert_eq!(sampler.mag_filter, ImageFilterMode::Linear);
    assert_eq!(sampler.min_filter, ImageFilterMode::Linear);
    assert_eq!(sampler.mipmap_filter, ImageFilterMode::Linear);
}

#[test]
fn atlas_mip_chain_stops_at_the_requested_level_cap() {
    let texture = SceneTexture {
        name: "atlas".to_owned(),
        width: 8,
        height: 8,
        pixels: vec![pixel(255, 0, 0, 255); 8 * 8],
        sampler: TextureSampler::terrain(),
        has_alpha: false,
    };
    let image = texture_to_image_with_max_mip_levels(&texture, 4);
    let data = image.data.as_deref().expect("pixel bytes");

    assert_eq!(image.texture_descriptor.mip_level_count, 4);
    assert_eq!(data.len(), (8 * 8 + 4 * 4 + 2 * 2 + 1) * 4);
}

#[test]
fn fallback_and_terrain_sampler_policies_map_to_clamped_linear_filtering() {
    let white = white_image();
    let data = white.data.as_deref().expect("white bytes");

    assert_eq!(white.texture_descriptor.size.width, 1);
    assert_eq!(white.texture_descriptor.size.height, 1);
    assert_eq!(white.texture_descriptor.mip_level_count, 1);
    assert_eq!(data, &[255, 255, 255, 255]);

    let terrain = sampler_descriptor(TextureSampler::terrain());
    let custom = sampler_descriptor(TextureSampler {
        address_u: TextureAddressMode::ClampToEdge,
        address_v: TextureAddressMode::Repeat,
        min_filter: TextureFilterMode::Linear,
        mag_filter: TextureFilterMode::Linear,
        mip_filter: TextureFilterMode::Nearest,
    });

    assert_eq!(terrain.address_mode_u, ImageAddressMode::ClampToEdge);
    assert_eq!(terrain.address_mode_v, ImageAddressMode::ClampToEdge);
    assert_eq!(terrain.mipmap_filter, ImageFilterMode::Linear);
    assert_eq!(custom.mipmap_filter, ImageFilterMode::Nearest);
    assert_eq!(custom.address_mode_u, ImageAddressMode::ClampToEdge);
    assert_eq!(custom.address_mode_v, ImageAddressMode::Repeat);
}

fn pixel(red: u8, green: u8, blue: u8, alpha: u8) -> Rgba8 {
    Rgba8 {
        red,
        green,
        blue,
        alpha,
    }
}
