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

/// Parts of the picture side by side that change at once.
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
        .filter(|other| *other != i)
        .map(|other| frames[other][part].largest().abs())
        .collect();
    around.sort_by(f32::total_cmp);
    let usual = around.get(around.len() / 2).copied().unwrap_or(0.0);
    (step.abs() > STANDS_OUT * usual).then_some(step)
}

/// Makes one jump of a part and all that touch it, and takes their steps away.
fn take_neighbours(steps: &mut [f32], first: usize, across: usize, frame: usize) -> Jump {
    let mut waiting = vec![first];
    let (mut parts, mut sum) = (0, 0.0);
    let mut place = [usize::MAX, usize::MAX, 0, 0];
    while let Some(part) = waiting.pop() {
        let step = std::mem::take(&mut steps[part]);
        if step == 0.0 {
            continue;
        }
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
}
