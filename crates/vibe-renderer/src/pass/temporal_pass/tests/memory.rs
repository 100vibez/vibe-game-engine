//! What a still pixel remembers of its history: what the samples of some places miss stays, and light
//! that changes goes on changing (ADR-0186).

use super::*;
use crate::taa::SAMPLE_PLACES;

const WIDTH: usize = 32;
/// The pixel in the middle of the picture.
const MIDDLE: usize = WIDTH * WIDTH / 2 + WIDTH / 2;
const DARK: f32 = 0.1;
const LIT: f32 = 0.8;
/// Frames that have to come out as foretold, as in the shader.
const PROVEN: u32 = 15;

/// A dark picture in which `inside` is lit. With `coloured` false, it has no green and no blue.
fn picture(inside: fn(usize) -> bool, is_lit: bool, coloured: bool) -> Vec<[u16; 4]> {
    let pixel = |i| {
        let light = if is_lit && inside(i) { LIT } else { DARK };
        let others = if coloured { light } else { 0.0 };
        [light, others, others, 1.0].map(f32_to_f16)
    };
    (0..WIDTH * WIDTH).map(pixel).collect()
}

fn in_line(i: usize) -> bool {
    i % WIDTH == WIDTH / 2
}

/// The part of the light of the middle pixel that a frame shows.
fn shown(frame: &[[u16; 4]]) -> f32 {
    (from_half(frame[MIDDLE][0]) - DARK) / (LIT - DARK)
}

/// The place that the pass samples in the frame of this index. `run_frames` starts to count at 1.
fn place_of(index: usize) -> u32 {
    sample_place(index as u32 + 1)
}

/// The marks of the places, and for how many frames they have been right.
fn memory([red, green, blue, _]: [u32; 4]) -> (u32, u32) {
    let bits = (red & 127) | (green & 63) << 7 | (blue & 127) << 13;
    let marks = bits & ((1 << SAMPLE_PLACES) - 1);
    (marks, bits >> SAMPLE_PLACES)
}

// The shader has its own number of places. This needs no GPU.
#[test]
fn the_shader_has_as_many_places_as_the_order_of_the_samples() {
    let shader = include_str!("../../../shaders/temporal.wgsl");
    let line = format!("const PLACES: u32 = {SAMPLE_PLACES}u;");
    assert!(shader.contains(&line), "the shader has no `{line}`");
}

// REQ-RND-021, criterion 9: a thing that the samples of some places miss stays, and the bits of the
// memory come back from the history as they were written, also from colours without light.
#[test]
fn req_rnd_021_a_still_pixel_remembers_which_places_miss_a_thing() {
    // Between them, the two sets have every place once with a mark and once without.
    for (misses, coloured) in [(0xa5c3, true), (0x5a3c, true), (0xa5c3, false)] {
        let [dark, bright] = [false, true].map(|lit| picture(in_line, lit, coloured));
        let is_missed = |frame: usize| misses >> place_of(frame) & 1 == 1;
        let pictures: Vec<&[[u16; 4]]> = (0..400)
            .map(|frame| if is_missed(frame) { &dark[..] } else { &bright })
            .collect();
        let Some(frames) = run_frames(&pictures, WIDTH as u32, 0.0) else {
            return;
        };
        for (frame, (_, history)) in frames.iter().enumerate().skip(240) {
            let found = memory(history[MIDDLE]);
            assert_eq!(
                found,
                (misses, PROVEN),
                "frame {frame}, coloured {coloured}"
            );
        }
        let steps = frames[240..].windows(2);
        let step = |pair: &[Written]| (shown(&pair[1].0) - shown(&pair[0].0)).abs();
        let most = steps.map(step).fold(0.0, f32::max);
        assert!(most < 0.08, "a still line changes by {most} in one frame");
    }
}

/// A thing darker than what is around it, such as a wire before the sky, is missed in frames that are
/// brighter than the history.
#[test]
fn req_rnd_021_a_still_pixel_remembers_a_dark_thing_too() {
    let around = |i| !in_line(i);
    let [thing, missed] =
        [true, false].map(|there| picture(if there { around } else { |_| true }, true, true));
    let is_missed = |frame: usize| 0xa5c3 >> place_of(frame) & 1 == 1;
    let pictures: Vec<&[[u16; 4]]> = (0..400)
        .map(|frame| {
            if is_missed(frame) {
                &missed[..]
            } else {
                &thing
            }
        })
        .collect();
    let Some(frames) = run_frames(&pictures, WIDTH as u32, 0.0) else {
        return;
    };
    for (frame, (_, history)) in frames.iter().enumerate().skip(240) {
        let found = memory(history[MIDDLE]);
        assert_eq!(found, (0xa5c3, PROVEN), "frame {frame}");
    }
}

// REQ-RND-021, criterion 10: when the light of such a thing goes out, the first frame at a place that
// used to see it ends the memory.
#[test]
fn req_rnd_021_a_thing_that_goes_out_is_gone_with_the_first_place_that_saw_it() {
    const OUT: usize = 320;
    let [dark, bright] = [false, true].map(|lit| picture(in_line, lit, true));
    for start in 0..SAMPLE_PLACES as usize {
        let out = OUT + start;
        let is_missed = |frame: usize| 0xa5c3 >> place_of(frame) & 1 == 1;
        let pictures: Vec<&[[u16; 4]]> = (0..out + 32)
            .map(|frame| {
                if is_missed(frame) || frame >= out {
                    &dark[..]
                } else {
                    &bright
                }
            })
            .collect();
        let Some(frames) = run_frames(&pictures, WIDTH as u32, 0.0) else {
            return;
        };
        let seen = (out..out + 32).find(|frame| !is_missed(*frame));
        let seen = seen.expect("half of the places see the line");
        let (picture, history) = &frames[seen];
        assert_eq!(
            memory(history[MIDDLE]).1,
            0,
            "out in frame {out}, seen in {seen}"
        );
        let left = shown(picture);
        assert!(left < 0.01, "out in frame {out}: {left} is left in {seen}");
    }
}

// REQ-RND-021, criterion 9: where half of the samples hit a thing, the history is in between, and
// past the limits to both sides although nothing changes.
#[test]
fn req_rnd_021_a_thing_that_half_of_the_samples_hit_is_calm() {
    let [dark, bright] = [false, true].map(|lit| picture(|_| true, lit, true));
    // An edge, with the history inside its limits: at two of the places.
    let edge = picture(in_line, true, true);
    let pictures: Vec<&[[u16; 4]]> = (0..640)
        .map(|frame| match place_of(frame) {
            3 | 12 => &edge[..],
            place if 0xa5c3 >> place & 1 == 1 => &dark,
            _ => &bright,
        })
        .collect();
    let Some(frames) = smoothed_frames(&pictures, WIDTH as u32, 0.0) else {
        return;
    };
    let light: Vec<f32> = frames[320..].iter().map(|frame| shown(frame)).collect();
    let most = light.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    let most = most.fold(0.0, f32::max);
    assert!(most < 0.1, "a still thing changes by {most} in one frame");
}

/// The part of the light that is shown while a thing is on and while it is off, if it is on for the
/// first `on` of every `period` frames. The first of them is the first or the fifth frame of a round.
fn blinking(inside: fn(usize) -> bool, period: f32, on: f32, fifth: bool) -> Option<[f32; 2]> {
    let [dark, bright] = [false, true].map(|lit| picture(inside, lit, true));
    // `run_frames` starts to count at 1.
    let late = if fifth { 13 } else { 1 };
    let is_on = |frame: usize| (frame + late) as f32 % period < on;
    let pictures: Vec<&[[u16; 4]]> = (0..640)
        .map(|frame| if is_on(frame) { &bright[..] } else { &dark })
        .collect();
    let frames = smoothed_frames(&pictures, WIDTH as u32, 0.0)?;
    Some([true, false].map(|lit| {
        let seen: Vec<f32> = (160..640)
            .filter(|frame| is_on(*frame) == lit)
            .map(|frame| shown(&frames[frame]))
            .collect();
        seen.iter().sum::<f32>() / seen.len() as f32
    }))
}

// REQ-RND-021, criterion 11: light that repeats is not taken for what the samples miss, whether its
// period fits to a round of the samples or not.
#[test]
fn req_rnd_021_light_that_blinks_goes_on_blinking() {
    let blinks = [
        (2.0, 1.0),
        (4.0, 2.0),
        (8.0, 4.0),
        (16.0, 8.0),
        (16.5, 8.0),
        (17.0, 8.0),
        (32.0, 16.0),
    ];
    // A flash of one frame, and one dark frame.
    let short = [(8.0, 1.0), (16.0, 1.0), (16.0, 15.0), (17.0, 16.0)];
    let all = blinks.into_iter().chain(short);
    for (period, on, fifth) in
        all.flat_map(|(period, on)| [(period, on, false), (period, on, true)])
    {
        let Some([lit, unlit]) = blinking(|_| true, period, on, fifth) else {
            return;
        };
        let name = format!("{on} of {period} frames, fifth {fifth}");
        // A flash that meets the place of the last one cannot be told from a thing that the samples miss.
        let is_short = on == 1.0 && period > 2.0;
        let is_long = period - on == 1.0 && period > 2.0;
        let (least, most) = (
            if is_short { 0.8 } else { 0.9 },
            if is_long { 0.2 } else { 0.08 },
        );
        assert!(lit > least, "wide, {name}: {lit} of the light is there");
        assert!(unlit < most, "wide, {name}: {unlit} is left in the dark");
        let [lit, unlit] = blinking(in_line, period, on, fifth).expect("there is a GPU");
        // Smoothing shows only a part of a thin thing that has just come.
        let least = if is_short { 0.02 } else { 0.15 };
        assert!(lit > least, "line, {name}: {lit} of the light is there");
        assert!(unlit < most, "line, {name}: {unlit} is left in the dark");
    }
}
