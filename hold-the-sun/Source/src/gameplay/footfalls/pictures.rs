//! The band and the spots share one sheet and the renderer's batched sprite draw.
use std::sync::OnceLock;
use vibe_engine::assets::{AssetNames, Assets, EncodedImage};
use vibe_engine::prelude::*;
const NAME: &str = "generated/footlight.pam";
const SIZE: u32 = 160;
pub(in crate::gameplay) fn install(world: &mut World) {
    static IMAGE: OnceLock<EncodedImage> = OnceLock::new();
    let image = IMAGE.get_or_init(|| {
        EncodedImage::new(include_bytes!(concat!(env!("OUT_DIR"), "/footlight.pam")).to_vec())
            .expect("baked opacity")
    });
    let handle = world.resource_scope::<AssetHolds, _>(|world, mut holds| {
        holds.hold::<EncodedImage>(&mut world.resource_mut::<AssetNames>(), NAME)
    });
    world
        .resource_mut::<Assets<EncodedImage>>()
        .insert_with_id(handle.id(), image.clone());
}
pub(in crate::gameplay) fn tile(i: u32) -> PictureRect {
    let t = ((i as f32 / 60.0 - 0.075) / 0.61).clamp(0.0, 1.0);
    let extent = if i >= 55 {
        1.0
    } else {
        (0.12 + 0.94 * t * t * (3.0 - 2.0 * t)).clamp(0.16, 1.0)
    };
    let pad = ((1.0 - extent) * 0.5 * SIZE as f32) as u32;
    PictureRect::new(
        i % 8 * SIZE + pad,
        i / 8 * SIZE + pad,
        SIZE - 2 * pad,
        SIZE - 2 * pad,
    )
}
pub(in crate::gameplay) fn sprite(i: u32) -> Sprite {
    Sprite::new(NAME)
        .with_pixels_per_unit(SIZE as f32 / 2.0)
        .with_rect(tile(i))
}

pub(in crate::gameplay) fn stroke(turn: Vec3) -> Quat {
    Quat::from_rotation_y(turn.x.atan2(turn.z))
        * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}
