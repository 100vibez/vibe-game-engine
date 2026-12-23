//! Quality records for the two filters. Run explicitly, writing reference and actual pictures.
use std::path::{Path, PathBuf};

use vibe_renderer::rays::{RayPreference, RayShadowDenoiser};

use super::{area, lid, Harness};

pub(super) fn directory() -> PathBuf {
    let path =
        PathBuf::from(std::env::var_os("VIBE_RAY_SHADOW_EVIDENCE").expect("evidence directory"));
    std::fs::create_dir_all(&path).expect("evidence directory");
    path
}

pub(super) fn picture(path: &Path, values: &[f32], size: (u32, u32)) {
    let pixels = values
        .iter()
        .map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8)
        .collect();
    image::GrayImage::from_raw(size.0, size.1, pixels)
        .expect("shadow picture")
        .save(path)
        .expect("picture saved");
}

pub(super) fn light_picture(h: &Harness, path: &Path) {
    let hdr = h.hdr();
    let mut image = image::RgbImage::new(hdr.width(), hdr.height());
    for (x, y, output) in image.enumerate_pixels_mut() {
        let input = hdr.get_pixel(x, y);
        *output = image::Rgb(std::array::from_fn(|i| {
            let light = input[i].max(0.0);
            ((light / (1.0 + light)).powf(1.0 / 2.2) * 255.0).round() as u8
        }));
    }
    image.save(path).expect("lit picture saved");
}

/// Mean absolute error, penumbra RMSE, and frame-to-frame change within the reference penumbra.
fn metrics(actual: &[f32], reference: &[f32], previous: &[f32]) -> [f64; 3] {
    let mut abs = 0.0_f64;
    let mut squared = 0.0_f64;
    let mut flicker = 0.0_f64;
    let mut n = 0;
    for ((&value, &truth), &old) in actual.iter().zip(reference).zip(previous) {
        if !truth.is_finite() {
            continue;
        }
        let error = f64::from(value - truth);
        abs += error.abs();
        if (0.05..0.95).contains(&truth) {
            squared += error * error;
            flicker += f64::from((value - old).abs());
            n += 1;
        }
    }
    [
        abs / actual.len() as f64,
        (squared / n.max(1) as f64).sqrt(),
        flicker / n.max(1) as f64,
    ]
}

fn edge(values: &[f32], size: (u32, u32)) -> f32 {
    let width = size.0 as usize;
    let rows = size.1 as usize / 4;
    let mut previous = 0.0;
    for x in 0..width {
        let average = values
            .chunks_exact(width)
            .skip(rows)
            .take(rows * 2)
            .map(|row| row[x])
            .sum::<f32>()
            / (rows * 2) as f32;
        if average >= 0.5 {
            return x as f32 - (average - 0.5) / (average - previous).max(0.00001);
        }
        previous = average;
    }
    width as f32
}

pub(super) fn residual_flicker(
    actual: &[f32],
    truth: &[f32],
    previous: &[f32],
    previous_truth: &[f32],
) -> f64 {
    let mut sum = 0.0;
    let mut count = 0;
    for (((&value, &reference), &old), &old_reference) in
        actual.iter().zip(truth).zip(previous).zip(previous_truth)
    {
        if reference.is_finite()
            && old_reference.is_finite()
            && ((0.05..0.95).contains(&reference) || (0.05..0.95).contains(&old_reference))
        {
            sum += f64::from(((value - reference) - (old - old_reference)).abs());
            count += 1;
        }
    }
    sum / count.max(1) as f64
}

fn area_comparison(
    directory: &Path,
    filter: RayShadowDenoiser,
    distance: f32,
    motion: area::Motion,
) {
    let size = (384, 216);
    let Some(mut h) = Harness::new(size, RayPreference::Hardware, filter) else {
        panic!("comparison needs ray hardware");
    };
    let scene = area::Area::new(&mut h, distance);
    let first = scene.pose(&mut h, motion, 0);
    h.warm();
    let name = format!("area-{distance:.0}-{motion:?}-{filter:?}");
    let mut previous = h.visibility().expect("visibility");
    let mut previous_reference = area::reference(size, first);
    for frame in 0..24 {
        let pose = scene.pose(&mut h, motion, frame);
        h.draw();
        let actual = h.visibility().expect("visibility");
        let reference = if matches!(motion, area::Motion::Still) {
            previous_reference.clone()
        } else {
            area::reference(size, pose)
        };
        let [mae, rmse, raw_flicker] = metrics(&actual, &reference, &previous);
        let flicker = residual_flicker(&actual, &reference, &previous, &previous_reference);
        let current_edge = edge(&reference, size);
        let edge_error = current_edge - edge(&actual, size);
        let speed = current_edge - edge(&previous_reference, size);
        let lag = if speed.abs() >= 0.5 {
            edge_error / speed
        } else {
            f32::NAN
        };
        println!("QUALITY,{name},{frame},{mae:.6},{rmse:.6},{raw_flicker:.6},{flicker:.6},{edge_error:.6},{speed:.6},{lag:.6}");
        if frame == 23 {
            picture(
                &directory.join(format!("{name}-reference.png")),
                &reference,
                size,
            );
            picture(
                &directory.join(format!("{name}-visibility.png")),
                &actual,
                size,
            );
            light_picture(&h, &directory.join(format!("{name}-lit.png")));
        }
        previous = actual;
        previous_reference = reference;
    }
}

fn lid_comparison(directory: &Path, filter: RayShadowDenoiser, distance: f32) {
    let size = (768, 768);
    let Some(mut h) = Harness::new(size, RayPreference::Hardware, filter) else {
        panic!("comparison needs ray hardware");
    };
    let (lamp, lid_entity) = lid::stage(&mut h, distance);
    let reference = lid::reference(size, distance);
    let name = format!("lid-{distance:.1}-{filter:?}");
    let mut average = vec![0.0; reference.len()];
    let mut previous = h.visibility().expect("lid visibility");
    for frame in 0..24 {
        h.draw();
        let actual = h.visibility().expect("lid visibility");
        let [mae, rmse, flicker] = metrics(&actual, &reference, &previous);
        println!("QUALITY,{name},{frame},{mae:.6},{rmse:.6},{flicker:.6}");
        for (sum, &value) in average.iter_mut().zip(&actual) {
            *sum += value / 24.0;
        }
        previous = actual;
    }
    picture(
        &directory.join(format!("{name}-reference.png")),
        &reference,
        size,
    );
    picture(
        &directory.join(format!("{name}-visibility.png")),
        &previous,
        size,
    );
    picture(
        &directory.join(format!("{name}-average.png")),
        &average,
        size,
    );
    light_picture(&h, &directory.join(format!("{name}-lit.png")));
    for (index, (got, want)) in lid::peaks(&average, size)
        .into_iter()
        .zip(lid::peaks(&reference, size))
        .enumerate()
    {
        println!("STAR,{name},{index},{got:.6},{want:.6}");
    }
    lid::open(&mut h, lamp, lid_entity);
    h.draw();
    let open = h.visibility().expect("open lid");
    let minimum = open.iter().copied().fold(1.0, f32::min);
    println!("OPEN,{name},{minimum:.6}");
    light_picture(&h, &directory.join(format!("{name}-open.png")));
}

fn moving_lid(directory: &Path, filter: RayShadowDenoiser, distance: f32) {
    let size = (768, 768);
    let Some(mut h) = Harness::new(size, RayPreference::Hardware, filter) else {
        panic!("comparison needs ray hardware");
    };
    let (lamp, lid_entity) = lid::stage(&mut h, distance);
    let movement = lid::carry(&mut h, lamp, lid_entity, 0);
    h.warm();
    let name = format!("lid-{distance:.1}-Walk-{filter:?}");
    let mut previous = h.visibility().expect("carried lid visibility");
    let mut prior_truth = lid::reference_at(size, distance, movement);
    for frame in 0..24 {
        let movement = lid::carry(&mut h, lamp, lid_entity, frame);
        h.draw();
        let actual = h.visibility().expect("carried lid visibility");
        let truth = lid::reference_at(size, distance, movement);
        let [mae, rmse, change] = metrics(&actual, &truth, &previous);
        let flicker = residual_flicker(&actual, &truth, &previous, &prior_truth);
        let (peak, energy) = lid::small_star(&actual, size, distance, movement);
        let (ref_peak, ref_energy) = lid::small_star(&truth, size, distance, movement);
        println!("LIDWALK,{name},{frame},{mae:.6},{rmse:.6},{change:.6},{flicker:.6},{peak:.6},{ref_peak:.6},{energy:.6},{ref_energy:.6}");
        if frame == 23 {
            picture(
                &directory.join(format!("{name}-reference.png")),
                &truth,
                size,
            );
            picture(
                &directory.join(format!("{name}-visibility.png")),
                &actual,
                size,
            );
            light_picture(&h, &directory.join(format!("{name}-lit.png")));
        }
        previous = actual;
        prior_truth = truth;
    }
}

#[test]
#[ignore = "writes the filter comparison and high-sample references"]
fn measure_req_rnd_027_sized_lamp_filter_quality() {
    let directory = directory();
    let selected = std::env::var("VIBE_RAY_SHADOW_QUALITY_FILTER").ok();
    let chosen = |filter| {
        selected
            .as_ref()
            .is_none_or(|name| *name == format!("{filter:?}"))
    };
    if chosen(RayShadowDenoiser::Adaptive) {
        for distance in [1.0, 10.0, 30.0] {
            area_comparison(
                &directory,
                RayShadowDenoiser::Adaptive,
                distance,
                area::Motion::Still,
            );
        }
        area_comparison(
            &directory,
            RayShadowDenoiser::Adaptive,
            10.0,
            area::Motion::Camera,
        );
        for distance in [3.0, 8.0] {
            lid_comparison(&directory, RayShadowDenoiser::Adaptive, distance);
        }
    }
    for filter in [RayShadowDenoiser::Adaptive, RayShadowDenoiser::AdaptiveFour] {
        if !chosen(filter) {
            continue;
        }
        for motion in [area::Motion::Sway, area::Motion::Turn, area::Motion::Walk] {
            area_comparison(&directory, filter, 10.0, motion);
        }
        for distance in [3.0, 8.0] {
            moving_lid(&directory, filter, distance);
        }
    }
}
