//! What a still pixel remembers of its history: what the samples of some places miss stays, and light
//! that changes goes on changing (ADR-0186).

use super::*;
use crate::taa::SAMPLE_PLACES;

pub(super) const WIDTH: usize = 32;
/// The pixel in the middle of the picture.
pub(super) const MIDDLE: usize = WIDTH * WIDTH / 2 + WIDTH / 2;
const DARK: f32 = 0.1;
pub(super) const LIT: f32 = 0.8;
/// Frames that have to come out as foretold, as in the shader.
pub(super) const PROVEN: u32 = 15;

/// A dark picture in which `inside` is lit. With `coloured` false, it has no green and no blue.
pub(super) fn picture(inside: fn(usize) -> bool, is_lit: bool, coloured: bool) -> Vec<[u16; 4]> {
    let pixel = |i| {
        let light = if is_lit && inside(i) { LIT } else { DARK };
        let others = if coloured { light } else { 0.0 };
        [light, others, others, 1.0].map(f32_to_f16)
    };
    (0..WIDTH * WIDTH).map(pixel).collect()
}

pub(super) fn in_line(i: usize) -> bool {
    i % WIDTH == WIDTH / 2
}

/// The part of the light of the middle pixel that a frame shows.
pub(super) fn shown(frame: &[[u16; 4]]) -> f32 {
    (from_half(frame[MIDDLE][0]) - DARK) / (LIT - DARK)
}

/// The place that the pass samples in the frame of this index. `run_frames` starts to count at 1.
pub(super) fn place_of(index: usize) -> u32 {
    sample_place(index as u32 + 1)
}

/// The marks of the places, and for how many frames they have been right.
pub(super) fn memory([red, green, blue, _]: [u32; 4]) -> (u32, u32) {
    let bits = (red & 255) | (green & 127) << 8 | (blue & 255) << 15;
    let marks = bits & ((1 << SAMPLE_PLACES) - 1);
    (marks, bits >> SAMPLE_PLACES & 15)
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

/// The largest change in one frame of a thing that half of the samples hit, so that the history is in
/// between and past the limits to both sides although nothing changes. At the places of `edges` it is
/// an edge, with the history inside its limits: these places get no mark.
fn change_of_half_a_thing(edges: &[u32]) -> Option<f32> {
    let [dark, bright] = [false, true].map(|lit| picture(|_| true, lit, true));
    let edge = picture(in_line, true, true);
    let pictures: Vec<&[[u16; 4]]> = (0..640)
        .map(|frame| match place_of(frame) {
            place if edges.contains(&place) => &edge[..],
            place if HALF >> place & 1 == 1 => &dark,
            _ => &bright,
        })
        .collect();
    let frames = smoothed_frames(&pictures, WIDTH as u32, 0.0)?;
    let light: Vec<f32> = frames[320..].iter().map(|frame| shown(frame)).collect();
    let most = light.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    Some(most.fold(0.0, f32::max))
}

// REQ-RND-021, criterion 9
#[test]
fn req_rnd_021_a_thing_that_half_of_the_samples_hit_is_calm() {
    let Some(most) = change_of_half_a_thing(&[3, 12]) else {
        return;
    };
    assert!(most < 0.1, "a still thing changes by {most} in one frame");
}

// ADR-0186: with more than 14 marks, it is the light itself that changes, and nothing is held.
#[test]
fn req_rnd_021_with_marks_at_more_than_14_places_nothing_is_held() {
    let Some(most) = change_of_half_a_thing(&[3]) else {
        return;
    };
    assert!(
        most > 0.5,
        "with 15 marks, the light changes by only {most}"
    );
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
        println!("wide, {name}: {lit} lit, {unlit} dark");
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

/// The places that miss the line in these tests: half of them.
pub(super) const HALF: u32 = 0xa5c3;

fn half_misses(index: usize) -> bool {
    HALF >> place_of(index) & 1 == 1
}

/// The light of the middle pixel, on a ground of `ground` and with a line of `line` that half of the
/// places miss: in each frame that misses it, once the marks have been right for long.
fn in_missing_frames(line: f32, ground: f32) -> Option<Vec<f32>> {
    let picture = |line: f32| -> Vec<[u16; 4]> {
        let light = |i| if in_line(i) { line } else { ground };
        let pixel = |i| [light(i), light(i), light(i), 1.0].map(f32_to_f16);
        (0..WIDTH * WIDTH).map(pixel).collect()
    };
    let (there, missed) = (picture(line), picture(ground));
    let pictures: Vec<&[[u16; 4]]> = (0..400)
        .map(|frame| if half_misses(frame) { &missed } else { &there }.as_slice())
        .collect();
    let frames = smoothed_frames(&pictures, WIDTH as u32, 0.0)?;
    let late = (240..400).filter(|frame| half_misses(*frame));
    Some(
        late.map(|frame| from_half(frames[frame][MIDDLE][0]))
            .collect(),
    )
}

// ADR-0186: light above white is cut, so that a lamp that goes out is gone, and a faint difference
// is cut, so that light that fades on a wall does not jump.
#[test]
fn req_rnd_021_light_above_white_and_faint_differences_are_not_held() {
    // Something between the two is held: the limits below can fail.
    let Some(held) = in_missing_frames(LIT, DARK) else {
        return;
    };
    assert!(held.iter().all(|light| *light > 1.5 * DARK), "{held:?}");
    // What counts is the smoothed pixel, which can be below white although the line is above it.
    for (line, ground, limit) in [(1000.0, DARK, 1.0), (0.55, 0.5, 0.501)] {
        let light = in_missing_frames(line, ground).expect("there is a GPU");
        let most = light.into_iter().fold(0.0, f32::max);
        assert!(
            most < limit,
            "a line of {line} before {ground} leaves {most} in a frame that misses it"
        );
    }
}

// REQ-RND-021, criterion 6: motion, a pause and a new size end the memory. Else the first frames after
// them would hold light that is gone.
#[test]
fn req_rnd_021_motion_a_pause_and_a_new_size_empty_the_memory() {
    const BEFORE: usize = 240;
    let [dark, bright] = [false, true].map(|lit| picture(in_line, lit, true));
    let of = |index| if half_misses(index) { &dark } else { &bright };
    for what in ["nothing", "motion", "a pause", "a new size"] {
        let Some(mut bench) = Bench::new([WIDTH as u32; 2], 0.0) else {
            return;
        };
        for index in 0..BEFORE {
            bench.run(index as u64 + 1, of(index));
        }
        let (_, proof) = memory(bench.history()[MIDDLE]);
        assert_eq!(proof, PROVEN, "before {what}");
        let mut next = BEFORE;
        match what {
            "motion" => {
                bench.move_by(1.0 / WIDTH as f32);
                bench.run(next as u64 + 1, of(next));
                assert_eq!(memory(bench.history()[MIDDLE]), (0, 0));
                bench.move_by(0.0);
                next += 1;
            }
            "a pause" => next += 5,
            "a new size" => bench.resize([WIDTH as u32, WIDTH as u32 / 2]),
            _ => {}
        }
        // Until the marks could have been right for long again.
        let frames = next..next + PROVEN as usize;
        let (pixels, middle) = match what {
            "a new size" => (WIDTH * WIDTH / 2, MIDDLE - WIDTH * WIDTH / 4),
            _ => (WIDTH * WIDTH, MIDDLE),
        };
        let mut most: f32 = 0.0;
        for index in frames {
            let frame = bench.run(index as u64 + 1, &of(index)[..pixels]);
            if half_misses(index) {
                most = most.max(from_half(frame[middle][0]));
            }
        }
        let is_held = most > 1.05 * DARK;
        assert_eq!(is_held, what == "nothing", "after {what}: {most}");
    }
}

// REQ-RND-021, criterion 12: without the memory, a still pixel remembers nothing and holds nothing, from the
// thirty-second frame on. With it again, it learns as a new pixel does.
#[test]
fn req_rnd_021_without_the_memory_nothing_is_held() {
    let [dark, bright] = [false, true].map(|lit| picture(in_line, lit, true));
    let Some(mut bench) = Bench::new([WIDTH as u32; 2], 0.0) else {
        return;
    };
    let keep = |bench: &mut Bench, keep| bench.resources.settings.config.keep_thin_things = keep;
    let mut frame = 0;
    let mut run = |bench: &mut Bench| {
        let pixels = if half_misses(frame) { &dark } else { &bright };
        frame += 1;
        let shown = shown(&bench.run(frame as u64, pixels));
        (
            half_misses(frame - 1),
            shown,
            memory(bench.history()[MIDDLE]),
        )
    };
    for _ in 0..240 {
        run(&mut bench);
    }
    assert_eq!(run(&mut bench).2 .1, PROVEN, "the memory is on by default");
    keep(&mut bench, false);
    // They fade first, see `held.rs`.
    for _ in 0..FADE_FRAMES {
        run(&mut bench);
    }
    for _ in 0..64 {
        let (is_missed, light, memory) = run(&mut bench);
        assert_eq!(memory, (0, 0));
        assert!(!is_missed || light < 0.01, "{light} is held");
    }
    keep(&mut bench, true);
    for _ in 0..240 {
        run(&mut bench);
    }
    assert_eq!(run(&mut bench).2 .1, PROVEN, "it learns again");
}

/// Light in every pixel of a square that changes for a single frame, again and again.
struct Flash {
    /// Whether it is lit for that frame, or dark.
    lit: bool,
    period: usize,
    start: usize,
}

impl Flash {
    fn is_now(&self, frame: usize) -> bool {
        frame % self.period == self.start
    }

    fn light(&self, frame: usize) -> f32 {
        if self.is_now(frame) == self.lit {
            LIT
        } else {
            DARK
        }
    }
}

/// How many flashes the pass does not show, with every start of the periods in which the memory
/// loses the most. Nothing without a GPU.
fn lost_flashes(keep_thin_things: bool) -> Option<usize> {
    // A square has all pixels around the one in its middle.
    const TILE: usize = 6;
    const TILES: usize = 16;
    const SIDE: usize = TILE * TILES;
    const LEARNT: usize = 160;
    let starts = [16, 24, 32].map(|period| (0..period).map(move |start| (period, start)));
    let flashes: Vec<Flash> = (starts.into_iter().flatten())
        .flat_map(|(period, start)| [true, false].map(|lit| Flash { lit, period, start }))
        .collect();
    let mut bench = Bench::new([SIDE as u32; 2], 0.0)?;
    bench.resources.settings.config.keep_thin_things = keep_thin_things;
    let mut lost = 0;
    for frame in 0..LEARNT + 480 {
        let pixel = |i: usize| {
            let tile = i / SIDE / TILE * TILES + i % SIDE / TILE;
            let light = flashes.get(tile).map_or(DARK, |flash| flash.light(frame));
            [light, light, light, 1.0].map(f32_to_f16)
        };
        let pixels: Vec<_> = (0..SIDE * SIDE).map(pixel).collect();
        let shown = bench.run(frame as u64 + 1, &pixels);
        for (tile, flash) in flashes.iter().enumerate() {
            let [row, column] = [tile / TILES, tile % TILES].map(|at| at * TILE + TILE / 2);
            let light = from_half(shown[row * SIDE + column][0]);
            let is_lit = light > f32::midpoint(LIT, DARK);
            lost += usize::from(frame >= LEARNT && flash.is_now(frame) && is_lit != flash.lit);
        }
    }
    Some(lost)
}

// REQ-RND-021, criterion 12: light that lasts one frame can be lost with the memory. Without it, every
// flash and every dark frame is shown.
#[test]
fn req_rnd_021_without_the_memory_no_flash_is_lost() {
    let Some(lost) = lost_flashes(true) else {
        return;
    };
    // 51 on an Apple M5. It was 87 before ADR-0205.
    println!("the memory loses {lost}");
    assert!(
        (1..80).contains(&lost),
        "the memory loses {lost} flashes, or none, and then they test nothing"
    );
    assert_eq!(lost_flashes(false), Some(0));
}
