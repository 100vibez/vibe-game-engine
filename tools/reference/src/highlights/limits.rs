//! The comparison of the candidates, with the limits of section 3 of
//! `devlog/research/study-normal-spread.md`.

use std::path::Path;

use image::{RgbImage, Rgba32FImage};

use super::candidates::{Model, Way};
use super::panel::Reference;
use super::{compared, flicker, for_each_panel, mean, Row};
use crate::compare;
use crate::scenes::Part;

/// This surface is shown and does not count, because its numbers were seen before the plan
/// was written.
const NOT_COUNTED: f32 = 0.5;
/// The most that the model of today's engine may be away from the engine, as a part of the
/// light.
const MODEL: f32 = 0.02;

/// What a candidate reaches on a panel.
struct Found {
    row: Row,
    /// As a part of the flicker of the reference.
    flicker: f32,
    /// FLIP against the picture of today's engine.
    changed: f32,
}

/// Draws all panels with each candidate, and prints the numbers and the limits it misses.
pub fn run() -> Result<(), String> {
    std::fs::create_dir_all(super::FOLDER).map_err(|err| err.to_string())?;
    println!("| Roughness | Slope | Texels | Way | Brightness | Brightest | Difference | FLIP | Flicker / reference | FLIP against today | Misses |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    let mut misses = Way::ALL.map(|_| String::new());
    let mut away: f32 = 0.0;
    for_each_panel(|(roughness, slope, distance), panel, reference| {
        let Reference { frames, .. } = reference;
        let drawn = panel.drawn()?;
        let today = compared(frames, &drawn).seen;
        let model = Model::new(panel);
        let mut pictures = vec![frames[0].clone(), drawn[0].clone()];
        for (way, missed) in Way::ALL.into_iter().zip(&mut misses) {
            let light = model.drawn(way);
            if way == Way::Today {
                let apart = compared(&drawn, &light).difference;
                println!("| {roughness} | {slope} | {} | model against engine | | | {apart:.4} | | | | |", 2.0_f32.powi(distance));
                away = away.max(apart);
            }
            let found = found(frames, &drawn, &light);
            let letters = missed_limits(&found, today, distance);
            println!(
                "| {roughness} | {slope} | {} | {} | {} | {:.2} | {:.4} | {letters} |",
                2.0_f32.powi(distance),
                way.name(),
                found.row.text(),
                found.flicker,
                found.changed,
            );
            if roughness != NOT_COUNTED {
                missed.push_str(&letters);
            }
            pictures.push(light[0].clone());
        }
        let file = format!("ways-roughness-{roughness}-slope-{slope}-distance-{distance}.png");
        side_by_side(&pictures)
            .save(Path::new(super::FOLDER).join(file))
            .map_err(|err| err.to_string())
    })?;
    println!("\nThe model is at most {away:.4} away from the engine. The limit is {MODEL}.");
    for (way, missed) in Way::ALL.into_iter().zip(misses) {
        let count = |letter| missed.matches(letter).count();
        let counts = ['A', 'B', 'C', 'D', 'E'].map(|l| format!("{l} {}", count(l)));
        println!("{} misses: {}", way.name(), counts.join(", "));
    }
    Ok(())
}

/// Draws all panels with the engine, with the roughness of the material as before and with a
/// roughness texture, and prints the limits of REQ-RND-057 that the texture misses.
pub fn run_engine() -> Result<(), String> {
    std::fs::create_dir_all(super::FOLDER).map_err(|err| err.to_string())?;
    println!("| Roughness | Slope | Texels | Brightness | Brightest | Difference | FLIP | Flicker / reference | FLIP against today | FLIP today | Misses |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    let mut misses = String::new();
    for_each_panel(|(roughness, slope, distance), panel, reference| {
        let Reference { frames, .. } = reference;
        let today = panel.drawn()?;
        let drawn = panel.drawn_with_roughness_texture()?;
        let seen_today = compared(frames, &today).seen;
        let found = found(frames, &today, &drawn);
        let letters = missed_limits(&found, seen_today, distance);
        println!(
            "| {roughness} | {slope} | {} | {} | {:.2} | {:.4} | {seen_today:.4} | {letters} |",
            2.0_f32.powi(distance),
            found.row.text(),
            found.flicker,
            found.changed,
        );
        if roughness != NOT_COUNTED {
            misses.push_str(&letters);
        }
        let pictures = [frames[0].clone(), today[0].clone(), drawn[0].clone()];
        let file = format!("engine-roughness-{roughness}-slope-{slope}-distance-{distance}.png");
        side_by_side(&pictures)
            .save(Path::new(super::FOLDER).join(file))
            .map_err(|err| err.to_string())
    })?;
    let count = |letter| misses.matches(letter).count();
    let counts = ['A', 'B', 'C', 'D', 'E'].map(|l| format!("{l} {}", count(l)));
    println!("\nThe roughness texture misses: {}", counts.join(", "));
    Ok(())
}

/// The reference, the engine and all ways from left to right. The mean light of the reference
/// is a quarter of white.
fn side_by_side(pictures: &[Rgba32FImage]) -> RgbImage {
    let (width, height) = pictures[0].dimensions();
    let white = 4.0 * mean(&pictures[..1]);
    RgbImage::from_fn(width * pictures.len() as u32, height, |x, y| {
        let light = pictures[(x / width) as usize].get_pixel(x % width, y).0[1];
        let shown = (light / white).clamp(0.0, 1.0).powf(1.0 / 2.2);
        image::Rgb([(shown * 255.0).round() as u8; 3])
    })
}

fn found(truth: &[Rgba32FImage], today: &[Rgba32FImage], light: &[Rgba32FImage]) -> Found {
    let changed = today.iter().zip(light);
    let changed = changed.map(|(t, l)| compare::seen(Part::Light, t, l));
    Found {
        row: compared(truth, light),
        flicker: (flicker(light) / mean(truth)) / (flicker(truth) / mean(truth)),
        changed: changed.sum::<f32>() / truth.len() as f32,
    }
}

/// The letters of the limits that are missed. `today` is the FLIP of today's engine.
fn missed_limits(found: &Found, today: f32, distance: i32) -> String {
    let Found {
        row,
        flicker,
        changed,
    } = found;
    if distance < 0 {
        return if *changed > 0.01 { "E" } else { "" }.to_owned();
    }
    let most_seen = if distance >= 2 {
        0.5 * today
    } else {
        today + 0.01
    };
    let missed = [
        ("A", !(0.9..=1.1).contains(&row.brightness)),
        ("B", row.brightest > 1.5),
        ("C", row.seen > most_seen),
        ("D", *flicker > 1.25),
    ];
    let letters = missed.iter().filter(|(_, missed)| *missed);
    letters.map(|(letter, _)| *letter).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(brightness: f32, brightest: f32, seen: f32, flicker: f32, changed: f32) -> Found {
        let row = Row {
            brightness,
            brightest,
            difference: 0.0,
            seen,
        };
        Found {
            row,
            flicker,
            changed,
        }
    }

    #[test]
    fn each_limit_is_missed_by_itself() {
        let good = found(1.0, 1.0, 0.1, 1.0, 0.5);
        assert_eq!(missed_limits(&good, 0.2, 2), "");
        assert_eq!(missed_limits(&good, 0.19, 2), "C");
        assert_eq!(missed_limits(&good, 0.095, 1), "");
        assert_eq!(missed_limits(&good, 0.2, -2), "E");
        let bad = found(1.2, 1.6, 0.1, 1.3, 0.0);
        assert_eq!(missed_limits(&bad, 0.2, 4), "ABD");
        assert_eq!(missed_limits(&bad, 0.2, -2), "");
    }
}
