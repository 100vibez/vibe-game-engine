//! How much of a thin thing a still pixel holds, and how that begins and ends (ADR-0205).

use super::memory::*;
use super::*;

/// How much of the history the middle pixel holds, in steps from 0 to 7.
fn hold(bench: &Bench) -> u32 {
    let [_, _, blue, _] = bench.history()[MIDDLE];
    blue >> 5 & 7
}

/// Runs `frames` in which half of the places miss a line. Gives the light of the middle pixel in the
/// frames that miss it, each with how much was held.
fn missing_light(bench: &mut Bench, frames: std::ops::Range<usize>) -> Vec<(u32, f32)> {
    let [dark, bright] = [false, true].map(|lit| picture(in_line, lit, true));
    let mut light = Vec::new();
    for index in frames {
        let is_missed = HALF >> place_of(index) & 1 == 1;
        let pixels = if is_missed { &dark } else { &bright };
        let frame = bench.run(index as u64 + 1, pixels);
        if is_missed {
            light.push((hold(bench), shown(&frame)));
        }
    }
    light
}

// REQ-RND-021, criterion 13: what is held of a thin thing grows step by step.
#[test]
fn req_rnd_021_a_thin_thing_does_not_become_bright_at_once() {
    let Some(mut bench) = Bench::new([WIDTH as u32; 2], 0.0) else {
        return;
    };
    let light = missing_light(&mut bench, 0..320);
    let steps: Vec<u32> = light.iter().map(|(hold, _)| *hold).collect();
    assert_eq!((steps[0], steps.last()), (0, Some(&7)));
    // At most two places that count lie between two frames that miss the line, with their own.
    let is_even = steps.windows(2).all(|pair| pair[1] <= pair[0] + 3);
    assert!(is_even, "{steps:?}");
    let mean = |of: std::ops::RangeInclusive<u32>| {
        let held = light.iter().filter(|(hold, _)| of.contains(hold));
        let held: Vec<f32> = held.map(|(_, light)| *light).collect();
        held.iter().sum::<f32>() / held.len() as f32
    };
    let (first, all) = (mean(1..=3), mean(7..=7));
    assert!(
        first < 0.5 * all,
        "{first} of the light comes at once, and {all} in the end"
    );
}

// REQ-RND-021, criterion 12: when a project lets go of thin things, they fade over 32 frames.
#[test]
fn req_rnd_021_thin_things_fade_when_they_are_let_go() {
    let Some(mut bench) = Bench::new([WIDTH as u32; 2], 0.0) else {
        return;
    };
    let resting = missing_light(&mut bench, 0..320).split_off(100);
    bench.resources.settings.config.keep_thin_things = false;
    let last = 320 + usize::from(FADE_FRAMES);
    let mut fading = vec![resting[resting.len() - 1]];
    fading.extend(missing_light(&mut bench, 320..last));
    let largest = |light: &[(u32, f32)]| {
        let steps = light.windows(2).map(|pair| (pair[1].1 - pair[0].1).abs());
        steps.fold(0.0, f32::max)
    };
    let (rest, fade) = (largest(&resting), largest(&fading));
    assert!(resting.iter().all(|(_, light)| *light > 0.2), "{resting:?}");
    assert!(
        fade < rest,
        "{fade} goes at once, and {rest} comes and goes at rest"
    );
    let gone = missing_light(&mut bench, last..last + 32);
    assert!(gone.iter().all(|(_, light)| *light < 0.01), "{gone:?}");
}

// ADR-0186: right after a cut, that the history is inside the limits says nothing about a place.
#[test]
fn req_rnd_021_the_first_frames_after_a_cut_prove_nothing() {
    let Some(mut bench) = Bench::new([WIDTH as u32; 2], 0.0) else {
        return;
    };
    let still = picture(in_line, true, true);
    // The first frame has no history, and gives it one frame.
    for frame in 1..=20 {
        bench.run(frame, &still);
        let (marks, proof) = memory(bench.history()[MIDDLE]);
        let expected = frame.saturating_sub(8).min(u64::from(PROVEN)) as u32;
        assert_eq!((marks, proof), (0, expected), "frame {frame}");
    }
}

/// The line before a ground of stripes, whose limits are as wide as those of a real picture.
fn on_stripes(is_lit: bool) -> Vec<[u16; 4]> {
    let light = |i: usize| match i % 2 {
        _ if is_lit && in_line(i) => LIT,
        0 => 0.14,
        _ => 0.06,
    };
    let pixel = |i| [light(i), light(i), light(i), 1.0].map(f32_to_f16);
    (0..WIDTH * WIDTH).map(pixel).collect()
}

// REQ-RND-021, criterion 13: in a slow drift, the marks change one by one. One that is wrong by little
// takes away a part of the proof.
#[test]
fn req_rnd_021_one_place_that_changes_does_not_end_the_memory() {
    const CHANGE: usize = 320;
    let Some(mut bench) = Bench::new([WIDTH as u32; 2], 0.0) else {
        return;
    };
    let [missed, seen] = [false, true].map(on_stripes);
    // A place that saw the line misses it from now on.
    let lost = 1 << (!HALF).trailing_zeros();
    let (mut marks, mut least) = (0, PROVEN);
    for frame in 0..CHANGE + 32 {
        let misses = if frame < CHANGE { HALF } else { HALF | lost };
        let is_missed = misses >> place_of(frame) & 1 == 1;
        bench.run(frame as u64 + 1, if is_missed { &missed } else { &seen });
        let proof;
        (marks, proof) = memory(bench.history()[MIDDLE]);
        if frame >= CHANGE {
            least = least.min(proof);
        }
    }
    assert_eq!(marks, HALF | lost, "the new mark is learnt");
    assert!(
        (10..PROVEN).contains(&least),
        "the proof goes down to {least}"
    );
}

// ADR-0186: the memory lies in the last bits of the light, which must not make it brighter or darker.
#[test]
fn req_rnd_021_the_memory_does_not_change_the_light() {
    let pixels: Vec<_> = (0..SIZE * SIZE)
        .map(|i| light(i % SIZE, i / SIZE))
        .collect();
    let Some(mut bench) = Bench::new([SIZE; 2], 0.0) else {
        return;
    };
    for frame in 1..=200 {
        bench.run(frame, &pixels);
    }
    let history = bench.history();
    let middle = SQUARE / 2;
    let more: Vec<f32> = (0..SQUARES * SQUARES)
        .map(|i| (i % SQUARES * SQUARE + middle, i / SQUARES * SQUARE + middle))
        .map(|(x, y)| {
            let i = (y * SIZE + x) as usize;
            f32::from_bits(history[i][1]) / from_half(pixels[i][1]) - 1.0
        })
        .collect();
    let most = more.iter().fold(0.0f32, |most, more| most.max(more.abs()));
    // Half of a step of the 16-bit floats that the picture has.
    assert!(most < 1.0 / 2048.0, "{most}");
}
