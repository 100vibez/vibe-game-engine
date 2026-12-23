//! A dark dielectric picks up its surroundings at grazing angles. A small normal variation breaks the reflection.
use vibe_engine::assets::{AssetNames, Assets, EncodedImage};
use vibe_engine::prelude::*;
use vibe_engine::renderer::TextureMapping;

const GRAIN: &str = "generated/shadow-grain";
pub(super) fn install(world: &mut World) {
    let handle = world.resource_scope::<AssetHolds, _>(|world, mut holds| {
        holds.hold::<EncodedImage>(&mut world.resource_mut::<AssetNames>(), GRAIN)
    });
    let mut random = 0x5ab1_f761_u32;
    let mut pixels =
        b"P7\nWIDTH 64\nHEIGHT 64\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n".to_vec();
    let mut slope = || {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        96 + (random >> 25) as u8 / 2
    };
    for _ in 0..64 * 64 {
        pixels.extend([slope(), slope(), 254, 255]);
    }
    let texture = EncodedImage::new(pixels).expect("shadow normal map");
    world
        .resource_mut::<Assets<EncodedImage>>()
        .insert_with_id(handle.id(), texture);
}

pub(super) fn material(firm: bool) -> Material {
    Material {
        base_color: Vec3::new(0.008, 0.015, 0.026).extend(1.0),
        metallic: 0.06,
        roughness: if firm { 0.19 } else { 0.24 },
        normal_scale: 0.036,
        normal_texture: Some(GRAIN.into()),
        texture_mapping: TextureMapping::Box,
        uv_scale: Vec2::new(18.0, 3.8),
        ..Default::default()
    }
}
