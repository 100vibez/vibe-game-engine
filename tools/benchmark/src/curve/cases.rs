//! TRIAL 3 of #1580, local only: what else changes while somebody walks.
use vibe_engine::core::Transform;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{DirectionalLight, PointLight};
use vibe_engine::scene::SceneBuilderExt;

use super::film::named;
use super::scenes::{Place, DOOR, LAMP};
use super::torch::{metres, on_way};

const MORE: [&str; 3] = ["Second Lamp", "Third Lamp", "Fourth Lamp"];
/// When the door opens.
pub const OPENS: usize = 300;

pub fn case() -> String { std::env::var("VX_CASE").unwrap_or_else(|_| "torch".into()) }

fn length(way: &[Vec3]) -> f32 { way.windows(2).map(|l| l[0].distance(l[1])).sum() }

fn lamps() -> usize { match case().as_str() { "lamps" => 2, "turns" => 3, _ => 0 } }

/// Adds the lamps that a case needs.
pub fn extend(place: &mut Place) {
    let candela = place.lamps[0].2;
    for (i, name) in MORE.iter().take(lamps()).enumerate() {
        let at = on_way(&place.way, length(&place.way) * (i + 1) as f32 / 4.0) + Vec3::Y * 0.8;
        let light = PointLight::new(Vec3::ONE, 200.0).with_intensity(candela).with_shadows(true);
        let _ = place.document.spawn(*name).position_vec(at).component("PointLight", &light).build();
    }
}

fn colour(r: &mut HeadlessRenderer, name: &str, on: f32) -> Result<(), String> {
    let world = r.world_mut();
    let lamp = named(world, name)?;
    world.get_mut::<PointLight>(lamp).ok_or("no lamp")?.color = Vec3::splat(on);
    Ok(())
}

fn put(r: &mut HeadlessRenderer, name: &str, at: Vec3) -> Result<(), String> {
    let world = r.world_mut();
    let lamp = named(world, name)?;
    world.get_mut::<Transform>(lamp).ok_or("no place")?.position = at;
    Ok(())
}

pub fn all_lamps(r: &mut HeadlessRenderer, on: f32) -> Result<(), String> {
    colour(r, LAMP, on)?;
    MORE.iter().take(lamps()).try_for_each(|name| colour(r, name, on))
}

fn door(r: &mut HeadlessRenderer, place: &Place, open: bool) -> Result<(), String> {
    let Some((_, low, high)) = place.boxes.iter().find(|b| b.0 == DOOR) else { return Ok(()) };
    // Into the wall beside it, which has the same grey.
    put(r, DOOR, (*low + *high) / 2.0 - if open { Vec3::Z } else { Vec3::ZERO })
}

/// Sets everything as it is in a frame.
pub fn set(r: &mut HeadlessRenderer, place: &Place, frame: usize) -> Result<(), String> {
    let walk = on_way(&place.way, metres(frame));
    let turn = |degrees: f32| Quat::from_rotation_y((degrees * frame as f32 / 60.0).to_radians()) * place.sun.0;
    let sun = |r: &mut HeadlessRenderer, to: Vec3| {
        let world = r.world_mut();
        let mut suns = world.query::<&mut DirectionalLight>();
        for mut sun in suns.iter_mut(world) { sun.direction = to; }
    };
    match case().as_str() {
        "torch" => put(r, LAMP, walk)?,
        "door" => { put(r, LAMP, walk)?; door(r, place, frame >= OPENS)?; }
        "lamps" => {
            put(r, LAMP, walk)?;
            put(r, MORE[0], on_way(&place.way, length(&place.way) / 2.0 + metres(frame)))?;
            colour(r, MORE[1], f32::from(u8::from(frame / 60 % 2 == 0)))?;
        }
        "turns" => {
            put(r, LAMP, place.way[0] + Vec3::Y * 0.8)?;
            let turns = frame / 30;
            for (k, name) in [LAMP, MORE[0], MORE[1], MORE[2]].iter().enumerate() {
                let times = if turns > k { (turns - 1 - k) / 4 + 1 } else { 0 };
                colour(r, name, f32::from(u8::from(times % 2 == 0)))?;
            }
        }
        // A day of 24 minutes, and one of 144 seconds.
        "day" => sun(r, turn(0.25)),
        "fast-day" => sun(r, turn(2.5)),
        other => return Err(format!("no case {other}")),
    }
    Ok(())
}

pub fn set_sun(r: &mut HeadlessRenderer, place: &Place, degrees: f32) {
    let world = r.world_mut();
    let mut suns = world.query::<&mut DirectionalLight>();
    for mut sun in suns.iter_mut(world) {
        sun.direction = if degrees == 0.0 { place.sun.0 } else { Quat::from_rotation_y(degrees.to_radians()) * place.sun.0 };
    }
}
