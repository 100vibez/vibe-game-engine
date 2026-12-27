//! TRIAL 2 of #1580, local only: the difference of a change measured alone and added.
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{DirectionalLight, PointLight};

use super::film::{at_rest, moved_sun, picture, switch, wait_for_rest};
use super::numbers::{Curve, Parts};
use super::scenes::Place;

type R<'a> = &'a mut HeadlessRenderer;

fn sun(r: R, color: f32, moved: bool) {
    let world = r.world_mut();
    let mut suns = world.query::<&mut DirectionalLight>();
    for mut sun in suns.iter_mut(world) {
        sun.color = Vec3::splat(color);
        if moved { sun.direction = moved_sun(sun.direction); }
    }
}
fn rested(r: R) -> Result<Parts, String> { wait_for_rest(r)?; at_rest(r) }
fn film(r: R) -> Result<(Vec<Parts>, Parts), String> {
    let mut pictures = vec![picture(r)?];
    while r.probes_rest() != Some(true) { pictures.push(picture(r)?); if pictures.len() > 6000 { return Err("no rest".into()); } }
    for _ in 0..64 { pictures.push(picture(r)?); }
    let end = at_rest(r)?;
    Ok((pictures, end))
}
fn add(a: &Parts, b: &Parts, s: f32) -> Parts { a.iter().zip(b).map(|(a, b)| a + s * b).collect() }

pub fn run(place: &Place, whole: R, dark: R) -> Result<Vec<(&'static str, Curve, f32)>, String> {
    let on = rested(whole)?;
    switch(whole.world_mut(), 0.0)?;
    let off = rested(whole)?;
    switch(whole.world_mut(), 1.0)?;
    let again = rested(whole)?;
    let (parts, all) = super::numbers::distance(&again, &on);
    println!("{:6} two rests of the whole: {:.1} % {:.1} %", place.name, 100.0 * parts, 100.0 * all);
    sun(whole, 1.0, true);
    let moved = rested(whole)?;
    // Only the lamp, from black.
    { let w = dark.world_mut(); let mut q = w.query::<&mut PointLight>(); for mut l in q.iter_mut(w) { l.color = Vec3::ZERO; } }
    sun(dark, 0.0, false);
    let black = rested(dark)?;
    println!("  black: {:.2e}", black.iter().sum::<f32>() / black.len() as f32);
    switch(dark.world_mut(), 1.0)?;
    let (lamp, lamp_end) = film(dark)?;
    switch(dark.world_mut(), 0.0)?;
    wait_for_rest(dark)?;
    sun(dark, 1.0, false);
    let old = rested(dark)?;
    sun(dark, 0.0, true);
    wait_for_rest(dark)?;
    sun(dark, 1.0, false);
    let (new, new_end) = film(dark)?;
    let mut out = Vec::new();
    let mut one = |name, before: &Parts, base: &Parts, s: f32, films: &[Parts], end: &Parts, after: &Parts| {
        let shown: Vec<Parts> = films.iter().map(|f| add(base, f, s)).collect();
        let last = add(base, end, s);
        let error = super::numbers::distance(&last, after).0;
        // Against what the same way ends at, and the error of the sum beside it.
        out.push((name, Curve::new((Some(before), &shown, &last), Some(after), films.len() as u32 - 64), error));
    };
    one("lamp-on", &off, &off, 1.0, &lamp, &lamp_end, &on);
    one("lamp-off", &on, &on, -1.0, &lamp, &lamp_end, &off);
    let without = add(&on, &old, -1.0);
    one("sun", &on, &without, 1.0, &new, &new_end, &moved);
    Ok(out)
}

/// Leaves only the lamp that is carried.
pub fn only_lamp(r: R) -> Result<(), String> {
    { let w = r.world_mut(); let mut q = w.query::<&mut PointLight>(); for mut l in q.iter_mut(w) { l.color = Vec3::ZERO; } }
    sun(r, 0.0, false);
    switch(r.world_mut(), 1.0)
}
