//! What a curve says: how far each picture is from the last one, and when that is little enough.

use serde::Serialize;

/// Light that a picture with a gamma of 2.2 shows as 26 of 255. The distance of a darker part is
/// counted as if it had this light: a tenth of nearly nothing cannot be seen.
const DARK: f32 = 0.0066;
/// The share of the parts that have to be near their final light: all but 1 in 20.
const MOST_PARTS: f32 = 0.95;
/// A change of a part from one picture to the next that counts, in steps of 255.
const HALF_A_STEP: f32 = 0.5;

/// The light of the parts of a picture, 1 for white.
pub type Parts = Vec<f32>;

/// One picture of a curve.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Point {
    /// How far 19 of 20 parts are from their final light at most, as a part of that light.
    pub distance: f32,
    /// How far all parts are together: the light that is missing or too much, as a part of all.
    pub mean: f32,
    /// The largest change of a part since the picture before, in steps of 255.
    pub step: f32,
    /// `distance` and `mean` from the path-traced light, if there is any.
    pub traced: Option<(f32, f32)>,
}

/// The curve of a change and what can be read from it. Frames count from 1, the first picture
/// after the change. 0 means that no picture was farther away.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Curve {
    /// How much the change is seen: the largest and the mean difference between the picture before
    /// it and the final one, in steps of 255. `None` where there was no picture before.
    pub seen: Option<(f32, f32)>,
    /// The first frame from which on the picture stays within 10, 5 and 2 % of its final light.
    pub within: [u32; 3],
    /// The last frame in which a part changed by more than half a step.
    pub last_change: u32,
    /// The largest step of a part after the first picture.
    pub largest_step: f32,
    /// The frame in which the engine rested.
    pub rests: u32,
    /// How far the final light is from the path-traced one, as `Point::traced`.
    pub traced: Option<(f32, f32)>,
    pub points: Vec<Point>,
}

/// A light as a picture with a gamma of 2.2 and no tone curve shows it, from 0 to 255.
pub fn seen(light: f32) -> f32 {
    255.0 * light.clamp(0.0, 1.0).powf(1.0 / 2.2)
}

fn differences<'a>(a: &'a [f32], b: &'a [f32]) -> impl Iterator<Item = f32> + 'a {
    a.iter().zip(b).map(|(a, b)| (seen(*a) - seen(*b)).abs())
}

fn largest(a: &[f32], b: &[f32]) -> f32 {
    differences(a, b).fold(0.0, f32::max)
}

/// How far 19 of 20 parts of `now` are from `last` at most, and all together.
pub fn distance(now: &[f32], last: &[f32]) -> (f32, f32) {
    let away = now.iter().zip(last).map(|(now, last)| (now - last).abs());
    let sum: f32 = last.iter().map(|last| last.max(DARK)).sum();
    let mean = away.clone().sum::<f32>() / sum.max(DARK);
    let mut parts: Vec<f32> = away.zip(last).map(|(d, last)| d / last.max(DARK)).collect();
    parts.sort_by(f32::total_cmp);
    let at = (parts.len() as f32 * MOST_PARTS).ceil() as usize;
    (parts.get(at.max(1) - 1).copied().unwrap_or(0.0), mean)
}

/// The number of the last point for which `far` holds, counted from 1, or 0.
fn last_that(points: &[Point], far: impl Fn(&Point) -> bool) -> u32 {
    points.iter().rposition(far).map_or(0, |i| i as u32 + 1)
}

impl Curve {
    /// The curve of `pictures`, with the picture before them, if there was one, and the final one.
    /// `traced` is the path-traced light.
    pub fn new(
        (before, pictures, last): (Option<&Parts>, &[Parts], &Parts),
        traced: Option<&Parts>,
        rests: u32,
    ) -> Self {
        let from_traced = |now: &Parts| traced.map(|traced| distance(now, traced));
        let mut points = Vec::with_capacity(pictures.len());
        for (i, now) in pictures.iter().enumerate() {
            let (distance, mean) = distance(now, last);
            let earlier = if i == 0 { before } else { pictures.get(i - 1) };
            let step = earlier.map_or(0.0, |earlier| largest(earlier, now));
            points.push(Point {
                distance,
                mean,
                step,
                traced: from_traced(now),
            });
        }
        let within = [0.1, 0.05, 0.02].map(|limit| last_that(&points, |p| p.distance > limit));
        Self {
            seen: before.map(|before| {
                let mean = differences(before, last).sum::<f32>() / last.len().max(1) as f32;
                (largest(before, last), mean)
            }),
            within,
            last_change: last_that(&points, |p| p.step > HALF_A_STEP),
            largest_step: points.iter().skip(1).fold(0.0, |most, p| most.max(p.step)),
            rests,
            traced: from_traced(last),
            points,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_says_when_the_picture_stays_near_its_final_light() {
        // The second picture is near by chance: it does not stay there.
        let pictures: Vec<Parts> = [0.5, 0.98, 0.8, 0.92, 0.97, 0.99, 1.0]
            .map(|light| vec![light * 0.2; 20])
            .to_vec();
        let curve = Curve::new((Some(&vec![0.0; 20]), &pictures, &vec![0.2; 20]), None, 9);
        assert_eq!(curve.within, [3, 4, 5]);
        assert_eq!((curve.rests, curve.points.len()), (9, 7));
        let (most, mean) = curve.seen.expect("a picture before");
        assert!((most - mean).abs() < 1e-3 && most > 100.0);
        assert!(curve.points[0].step > curve.largest_step);
    }

    #[test]
    fn one_part_in_twenty_may_be_far_away_and_the_mean_shows_it() {
        let mut now = vec![0.2; 20];
        now[3] = 0.4;
        let (parts, mean) = distance(&now, &[0.2; 20]);
        assert_eq!(parts, 0.0);
        assert!((mean - 0.05).abs() < 1e-5);
        now[4] = 0.4;
        assert!((distance(&now, &[0.2; 20]).0 - 1.0).abs() < 1e-5);
    }

    #[test]
    fn what_nobody_can_see_is_not_far_away() {
        let (parts, _) = distance(&[1e-5; 4], &[0.0; 4]);
        assert!(parts < 0.02, "{parts}");
    }

    #[test]
    fn the_last_change_is_the_last_that_can_be_seen() {
        let light = |steps: f32| vec![((100.0 + steps) / 255.0).powf(2.2); 4];
        let pictures = [light(0.0), light(1.0), light(2.0), light(2.1), light(2.2)];
        let curve = Curve::new((None, &pictures, &pictures[4]), Some(&pictures[4]), 5);
        assert_eq!(
            (curve.traced, curve.points[4].traced),
            (Some((0.0, 0.0)), Some((0.0, 0.0)))
        );
        assert_eq!((curve.last_change, curve.seen), (3, None));
        assert!((curve.largest_step - 1.0).abs() < 1e-2);
    }
}
