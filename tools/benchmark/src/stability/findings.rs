//! Jumps and flicker, found in the changes of all frames of a walk.

use serde::Serialize;

use super::compare::{Change, PART};

/// A smaller step of a part, in steps of 255, is no jump.
pub const LIMIT: f32 = 2.0;
/// How many times larger than in the frames around it a step has to be. What changes
/// steadily, such as a light that a surface turns to, is no jump.
const STANDS_OUT: f32 = 4.0;
/// Frames before and after that a step is compared with.
const AROUND: usize = 4;
/// Share of a part that has to be seen in both frames.
const SEEN: f32 = 0.25;
/// Parts that change more than this in each frame are counted as flicker.
const FLICKERS: f32 = 0.5;
/// How many of the worst parts are listed.
const LISTED: usize = 10;

/// Parts of the picture side by side that get brighter at once, or darker.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Jump {
    /// The frame in which they are different from the frame before.
    pub frame: usize,
    /// How many parts.
    pub parts: usize,
    /// The mean step of their colour that changed most, in steps of 255.
    pub step: f32,
    /// Left, top, right and bottom, in pixels.
    pub place: [usize; 4],
}

/// The step of one part of the picture in one frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct PartStep {
    /// The frame in which it is different from the frame before.
    pub frame: usize,
    /// Left and top of the part, in pixels.
    pub place: (usize, usize),
    /// The step of its colour that changed most, in steps of 255.
    pub step: f32,
}

/// The plain numbers of a walk, from every change without a rule for what is a jump. Limits
/// are read from these.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Plain {
    /// The share of the picture that could be compared with the frame before: the mean of
    /// all frames, and the least with its frame.
    pub compared: f32,
    pub least_compared: (usize, f32),
    /// The largest step of a single part.
    pub largest_step: PartStep,
    /// The largest step of the whole picture, with its frame.
    pub largest_step_of_all: (usize, f32),
    /// The step of the whole picture in each frame: the mean of all that was compared, of the
    /// colour that changed most.
    pub steps_of_all: Vec<f32>,
}

/// How much the picture changes from frame to frame, in steps of 255.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Flicker {
    /// The mean change of a pixel.
    pub pixels: f32,
    /// The mean change of a part.
    pub parts: f32,
    /// What the hundredth part of all parts reaches or exceeds.
    pub worst_percent: f32,
    /// Parts that change by more than half a step in the mean frame.
    pub flickering: usize,
    /// The worst parts: left, top, and how much they change.
    pub worst: Vec<(usize, usize, f32)>,
}

/// The jumps of a walk, the largest first. `frames[0]` holds the changes from frame 0 to
/// frame 1, for a picture with `across` parts side by side.
pub fn jumps(frames: &[Vec<Change>], across: usize) -> Vec<Jump> {
    let mut found = Vec::new();
    for (i, frame) in frames.iter().enumerate() {
        let mut steps: Vec<f32> = (0..frame.len())
            .map(|part| step_that_stands_out(frames, i, part).unwrap_or(0.0))
            .collect();
        for part in 0..steps.len() {
            if steps[part] != 0.0 {
                found.push(take_neighbours(&mut steps, part, across, i + 1));
            }
        }
    }
    let size = |jump: &Jump| jump.step.abs() * jump.parts as f32;
    found.sort_by(|a, b| size(b).total_cmp(&size(a)).then(a.frame.cmp(&b.frame)));
    found
}

/// The step of a part in a frame, if it is one that the frames around it do not explain.
fn step_that_stands_out(frames: &[Vec<Change>], i: usize, part: usize) -> Option<f32> {
    let change = &frames[i][part];
    let step = change.largest();
    if step.abs() < LIMIT || change.seen < SEEN {
        return None;
    }
    let last = (i + AROUND + 1).min(frames.len());
    let mut around: Vec<f32> = (i.saturating_sub(AROUND)..last)
        .filter(|other| *other != i && frames[*other][part].seen >= SEEN)
        .map(|other| frames[other][part].largest().abs())
        .collect();
    around.sort_by(f32::total_cmp);
    let usual = around.get(around.len() / 2).copied().unwrap_or(0.0);
    (step.abs() > STANDS_OUT * usual).then_some(step)
}

/// Makes one jump of a part and all that touch it and step the same way, up or down, and
/// takes their steps away.
fn take_neighbours(steps: &mut [f32], first: usize, across: usize, frame: usize) -> Jump {
    let mut waiting = vec![first];
    let up = steps[first] > 0.0;
    let (mut parts, mut sum) = (0, 0.0);
    let mut place = [usize::MAX, usize::MAX, 0, 0];
    while let Some(part) = waiting.pop() {
        let step = steps[part];
        if step == 0.0 || (step > 0.0) != up {
            continue;
        }
        steps[part] = 0.0;
        parts += 1;
        sum += step;
        let (x, y) = (part % across, part / across);
        place = [
            place[0].min(x * PART),
            place[1].min(y * PART),
            place[2].max((x + 1) * PART),
            place[3].max((y + 1) * PART),
        ];
        waiting.extend((x > 0).then(|| part - 1));
        waiting.extend((x + 1 < across).then_some(part + 1));
        waiting.extend(part.checked_sub(across));
        waiting.extend(Some(part + across).filter(|below| *below < steps.len()));
    }
    Jump {
        frame,
        parts,
        step: sum / parts as f32,
        place,
    }
}

/// The plain numbers of a walk.
pub fn plain(frames: &[Vec<Change>], across: usize) -> Plain {
    if frames.is_empty() {
        return Plain::default();
    }
    let mut plain = Plain {
        least_compared: (0, f32::INFINITY),
        ..Plain::default()
    };
    for (i, parts) in frames.iter().enumerate() {
        let frame = i + 1;
        let seen: f32 = parts.iter().map(|part| part.seen).sum();
        let share = seen / parts.len().max(1) as f32;
        plain.compared += share / frames.len() as f32;
        if share < plain.least_compared.1 {
            plain.least_compared = (frame, share);
        }
        let step = step_of_all(parts, seen);
        plain.steps_of_all.push(step);
        if step.abs() > plain.largest_step_of_all.1.abs() {
            plain.largest_step_of_all = (frame, step);
        }
        let judged = parts.iter().enumerate();
        for (part, change) in judged.filter(|(_, change)| change.seen >= SEEN) {
            if change.largest().abs() > plain.largest_step.step.abs() {
                plain.largest_step = PartStep {
                    frame,
                    place: (part % across * PART, part / across * PART),
                    step: change.largest(),
                };
            }
        }
    }
    plain
}

/// The mean step of all pixels that were compared, of the colour that changed most.
fn step_of_all(parts: &[Change], seen: f32) -> f32 {
    let sum = |c: usize| {
        parts
            .iter()
            .map(|part| part.step[c] * part.seen)
            .sum::<f32>()
    };
    let mean = Change {
        step: std::array::from_fn(|c| sum(c) / seen.max(1e-6)),
        ..Change::default()
    };
    mean.largest()
}

/// The flicker of a walk.
pub fn flicker(frames: &[Vec<Change>], across: usize) -> Flicker {
    let count = frames.first().map_or(0, Vec::len);
    // The place of each part, the change of its pixels and of its mean.
    let mut parts: Vec<(usize, f32, f32)> = (0..count)
        .filter_map(|part| {
            let seen: Vec<&Change> = frames
                .iter()
                .map(|frame| &frame[part])
                .filter(|change| change.seen >= SEEN)
                .collect();
            let frames = seen.len() as f32;
            let pixels = seen.iter().map(|change| change.pixels).sum::<f32>();
            let steps = seen
                .iter()
                .map(|change| change.largest().abs())
                .sum::<f32>();
            (frames > 0.0).then(|| (part, pixels / frames, steps / frames))
        })
        .collect();
    if parts.is_empty() {
        return Flicker::default();
    }
    parts.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
    let mean =
        |of: fn(&(usize, f32, f32)) -> f32| parts.iter().map(of).sum::<f32>() / parts.len() as f32;
    let listed = parts.iter().take(LISTED);
    Flicker {
        pixels: mean(|part| part.1),
        parts: mean(|part| part.2),
        worst_percent: parts[parts.len() / 100].2,
        flickering: parts.iter().filter(|part| part.2 > FLICKERS).count(),
        worst: listed
            .map(|(part, _, change)| (part % across * PART, part / across * PART, *change))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACROSS: usize = 10;

    fn still(frames: usize) -> Vec<Vec<Change>> {
        let part = Change {
            step: [0.0; 3],
            pixels: 0.0,
            seen: 1.0,
        };
        vec![vec![part; ACROSS * 5]; frames]
    }

    #[test]
    fn a_jump_has_its_frame_its_place_and_its_size() {
        let mut frames = still(20);
        for part in [23, 24, 33] {
            frames[7][part].step = [6.0, 12.0, -1.0];
        }
        // Alone, and smaller.
        frames[12][9].step = [0.0, 0.0, -5.0];
        let found = jumps(&frames, ACROSS);
        let first = Jump {
            frame: 8,
            parts: 3,
            step: 12.0,
            place: [3 * PART, 2 * PART, 5 * PART, 4 * PART],
        };
        assert_eq!(found[0], first);
        assert_eq!(
            (found[1].frame, found[1].parts, found[1].step),
            (13, 1, -5.0)
        );
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn a_steady_change_and_a_small_step_are_no_jumps() {
        let mut frames = still(20);
        for frame in &mut frames {
            frame[3].step = [5.0; 3];
        }
        frames[9][40].step = [LIMIT * 0.9; 3];
        assert_eq!(jumps(&frames, ACROSS), []);
    }

    #[test]
    fn a_part_that_was_hardly_seen_before_is_no_jump() {
        let mut frames = still(20);
        frames[9][40].step = [50.0; 3];
        frames[9][40].seen = 0.1;
        assert_eq!(jumps(&frames, ACROSS), []);
    }

    #[test]
    fn two_jumps_that_do_not_touch_are_two() {
        let mut frames = still(20);
        // The end of a row and the start of the next are not side by side.
        frames[5][19].step = [9.0; 3];
        frames[5][20].step = [9.0; 3];
        assert_eq!(jumps(&frames, ACROSS).len(), 2);
    }

    #[test]
    fn flicker_is_the_mean_change_of_each_part() {
        let mut frames = still(20);
        for (i, frame) in frames.iter_mut().enumerate() {
            let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
            frame[12].step = [3.0 * sign, 1.0, 0.0];
            frame[12].pixels = 3.5;
        }
        let found = flicker(&frames, ACROSS);
        assert_eq!(found.flickering, 1);
        assert_eq!(found.worst[0], (2 * PART, PART, 3.0));
        assert_eq!(found.worst_percent, 3.0);
        assert!((found.parts - 3.0 / 50.0).abs() < 1e-6);
        assert!((found.pixels - 3.5 / 50.0).abs() < 1e-6);
        assert_eq!(flicker(&still(5), ACROSS).flickering, 0);
        assert_eq!(flicker(&[], ACROSS), Flicker::default());
    }

    #[test]
    fn parts_that_step_the_other_way_are_another_jump() {
        let mut frames = still(20);
        frames[7][23].step = [10.0; 3];
        frames[7][24].step = [-10.0; 3];
        let steps: Vec<f32> = jumps(&frames, ACROSS)
            .iter()
            .map(|jump| jump.step)
            .collect();
        assert_eq!(steps, [10.0, -10.0]);
    }

    #[test]
    fn frames_in_which_a_part_was_not_seen_say_nothing_about_a_step() {
        let mut frames = still(20);
        for (i, frame) in frames.iter_mut().enumerate() {
            frame[3].step = [3.0; 3];
            // It is seen in every third frame.
            if i % 3 != 0 {
                frame[3] = Change::default();
            }
        }
        assert_eq!(jumps(&frames, ACROSS), []);
        // One pixel that was seen says nothing either.
        let mut frames = still(20);
        frames[9][3].step = [9.0; 3];
        for i in [6, 7, 8, 10, 11, 12] {
            frames[i][3].step = [9.0; 3];
            frames[i][3].seen = 0.01;
        }
        assert_eq!(jumps(&frames, ACROSS).len(), 1);
    }

    #[test]
    fn the_share_that_was_compared_is_told_with_its_worst_frame() {
        let mut frames = still(10);
        for frame in &mut frames[..5] {
            frame[..25].fill(Change::default());
        }
        frames[7].fill(Change::default());
        let found = plain(&frames, ACROSS);
        assert!((found.compared - 0.65).abs() < 1e-6, "{found:?}");
        assert_eq!(found.least_compared, (8, 0.0));
        assert_eq!(plain(&[], ACROSS), Plain::default());
    }

    /// None of these is a jump by the rule, or not the first of the list.
    #[test]
    fn the_largest_step_of_a_part_needs_no_rule_for_jumps() {
        // One part steps by 60 beside many that step by 3.
        let mut frames = still(20);
        for part in 0..40 {
            frames[4][part].step = [3.0; 3];
        }
        frames[12][47].step = [0.0, -60.0, 0.0];
        let one = PartStep {
            frame: 13,
            place: (7 * PART, 4 * PART),
            step: -60.0,
        };
        assert_eq!(plain(&frames, ACROSS).largest_step, one);
        // Brightness that rises by 20 in each of five frames.
        let mut ramp = still(20);
        for frame in &mut ramp[5..10] {
            frame[3].step = [20.0; 3];
        }
        assert_eq!(jumps(&ramp, ACROSS), []);
        assert_eq!(plain(&ramp, ACROSS).largest_step.step, 20.0);
        // What was hardly seen before says nothing.
        ramp[12][8] = Change {
            step: [90.0; 3],
            pixels: 90.0,
            seen: 0.1,
        };
        assert_eq!(plain(&ramp, ACROSS).largest_step.step, 20.0);
    }

    #[test]
    fn an_even_step_of_the_whole_picture_is_told() {
        let mut frames = still(20);
        for part in &mut frames[8] {
            part.step = [1.5, 1.0, 0.5];
        }
        // What was not seen does not count.
        frames[8][0] = Change::default();
        let found = plain(&frames, ACROSS);
        assert_eq!(jumps(&frames, ACROSS), []);
        assert_eq!(found.largest_step_of_all, (9, 1.5));
        assert_eq!(found.steps_of_all.len(), 20);
        assert_eq!(found.steps_of_all[7], 0.0);
        // Steps up and down cancel out in the whole and not in a part.
        for (i, part) in frames[3].iter_mut().enumerate() {
            part.step = [if i % 2 == 0 { 1.0 } else { -1.0 }; 3];
        }
        assert_eq!(plain(&frames, ACROSS).steps_of_all[3], 0.0);
    }
}
