//! The lid and the rim share a sheet of soft-edged marks.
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
pub(in crate::gameplay) fn spot() -> Sprite {
    sprite(0)
}
pub(in crate::gameplay) fn rim() -> Sprite {
    sprite(1)
}
pub(super) fn edge_contact() -> Sprite {
    sprite(2)
}

fn sprite(index: u32) -> Sprite {
    Sprite::new(NAME)
        .with_pixels_per_unit(SIZE as f32 / 2.0)
        .with_rect(PictureRect::new(index * SIZE, 0, SIZE, SIZE))
}

pub(in crate::gameplay) fn stroke(turn: Vec3) -> Quat {
    Quat::from_rotation_y(turn.x.atan2(turn.z))
        * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}
