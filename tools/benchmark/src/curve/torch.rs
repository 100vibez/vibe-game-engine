//! A lamp that somebody carries: how far the light that bounces is behind it while it moves, how
//! far from the light it would have at rest, how much the picture flickers, and what it costs.

use std::collections::BTreeMap;

use serde::Serialize;
use vibe_engine::core::Transform;
use vibe_engine::math::{Mat4, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::RenderConfig;

use super::film::{named, parts_of, switch, wait_for_rest, LAST};
use super::numbers::{distance, seen, Parts};
use super::scenes::{Place, LAMP};
use super::SIZE;
use crate::stability::compare::{self, Change, Frame};
use crate::stability::findings::{self, Flicker};

/// How fast the lamp is carried, in m/s: a walk.
const SPEED: f32 = 1.5;
/// Frames in a second.
const FRAMES: f32 = 60.0;
/// Places on the way at which the light at rest is known.
const PLACES: usize = 8;
/// Frames between two of them: all lie in the first ten seconds.
const BETWEEN: usize = 75;
/// Frames after a place in which its light is looked for. The way goes on for so long.
const LATE: usize = 300;
/// Frames of the walk.
const WALK: usize = PLACES * BETWEEN + LATE;
/// Frames of the picture at rest whose flicker is measured.
const STILL: usize = 120;

/// What a walk with the lamp shows.
#[derive(Debug, Serialize)]
pub struct Torch {
    pub places: Vec<AtPlace>,
    /// Flicker with the bounced light at rest, and in the walk.
    pub still: Unsteady,
    pub walk: Unsteady,
    /// The same without any bounced light: what the lamp itself and the smoothing do.
    pub still_without: Unsteady,
    pub walk_without: Unsteady,
}

/// The picture when the lamp comes to a place, beside the one with the lamp at rest there.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct AtPlace {
    pub metres: f32,
    /// How far 19 of 20 parts of the picture are from their light at rest, and all together.
    pub distance: (f32, f32),
    /// The same for the bounced light of the lamp alone, all parts together.
    pub bounced: f32,
    /// The bounced light of the lamp as a part of what it is at rest.
    pub strength: f32,
    /// The bounced light of the lamp at rest as a part of all light of the picture.
    pub of_all: f32,
    /// After how many frames the bounced light is most like that of this place, and how far it
    /// is from it then.
    pub behind: (usize, f32),
}

/// How much the picture changes from frame to frame.
#[derive(Debug, Default, Serialize)]
pub struct Unsteady {
    /// As the command `stability` measures it, in pictures with a gamma of 2.2 and no tone curve.
    pub flicker: Flicker,
    /// How far a pixel is from the mean of the frame before and the one after, in steps of 255:
    /// the mean, and what one pixel in a hundred reaches. Light that changes evenly has none.
    pub shakes: (f32, f32),
}

/// The place on `way` after so many metres. The way begins again at its end.
pub fn on_way(way: &[Vec3], metres: f32) -> Vec3 {
    let legs = || way.windows(2).map(|leg| (leg[0], leg[1]));
    let whole: f32 = legs().map(|(from, to)| from.distance(to)).sum();
    let mut left = metres % whole.max(f32::EPSILON);
    for (from, to) in legs() {
        let leg = from.distance(to);
        if left <= leg {
            return from.lerp(to, left / leg.max(f32::EPSILON));
        }
        left -= leg;
    }
    way.last().copied().unwrap_or_default()
}

pub fn metres(frame: usize) -> f32 {
    frame as f32 * SPEED / FRAMES
}

/// The frame in which the lamp is at a place.
fn frame_at(place: usize) -> usize {
    place * BETWEEN + BETWEEN / 2
}

fn carry(renderer: &mut HeadlessRenderer, place: &Place, frame: usize) -> Result<(), String> {
    super::cases::set(renderer, place, frame)
}

/// Everything where it is at the start, but the lamps stay dark.
fn carry_still(renderer: &mut HeadlessRenderer, place: &Place) -> Result<(), String> {
    carry(renderer, place, 0)?;
    super::cases::all_lamps(renderer, 0.0)
}

/// The light of each pixel, 1 for white.
type Pixels = Vec<f32>;

fn pixels(renderer: &mut HeadlessRenderer) -> Result<Pixels, String> {
    let picture = renderer.render_hdr(1)?;
    let light = |pixel: &image::Rgba<f32>| pixel.0[..3].iter().sum::<f32>() / 3.0;
    Ok(picture.pixels().map(light).collect())
}

/// The mean of the next pictures.
fn mean(renderer: &mut HeadlessRenderer) -> Result<Pixels, String> {
    let mut sum = pixels(renderer)?;
    for _ in 1..LAST {
        for (sum, now) in sum.iter_mut().zip(pixels(renderer)?) {
            *sum += now;
        }
    }
    Ok(sum.iter().map(|sum| sum / LAST as f32).collect())
}

fn add(a: &[f32], b: &[f32], times: f32) -> Vec<f32> {
    a.iter().zip(b).map(|(a, b)| a + times * b).collect()
}

/// The pictures of a walk and of the lamp at rest.
struct Walk {
    /// The light without the lamp.
    dark: Pixels,
    /// The light with the lamp at rest at each place, and in each frame of the walk.
    rested: Vec<Parts>,
    walked: Vec<Parts>,
    still: Unsteady,
    walk: Unsteady,
}

impl Walk {
    /// Films a walk. `dark` is the light without the lamp that the picture shall have in place of
    /// its own.
    fn film(
        place: &Place,
        renderer: &mut HeadlessRenderer,
        dark: Option<&Pixels>,
    ) -> Result<Self, String> {
        super::cases::all_lamps(renderer, 0.0)?;
        carry_still(renderer, place)?;
        wait_for_rest(renderer)?;
        let own = mean(renderer)?;
        let dark = dark.unwrap_or(&own).clone();
        let more = add(&dark, &own, -1.0);
        super::cases::all_lamps(renderer, 1.0)?;
        let mut rested = Vec::new();
        for at in 0..PLACES {
            carry(renderer, place, frame_at(at))?;
            wait_for_rest(renderer)?;
            rested.push(parts_of(&add(&mean(renderer)?, &more, 1.0), SIZE));
        }
        carry(renderer, place, 0)?;
        wait_for_rest(renderer)?;
        let mut watch = Watch::default();
        for _ in 0..STILL {
            watch.add(&add(&pixels(renderer)?, &more, 1.0));
        }
        let still = watch.found();
        let mut watch = Watch::default();
        let mut walked = Vec::new();
        for frame in 0..WALK {
            carry(renderer, place, frame)?;
            let now = add(&pixels(renderer)?, &more, 1.0);
            watch.add(&now);
            walked.push(parts_of(&now, SIZE));
        }
        Ok(Self {
            dark,
            rested,
            walked,
            still,
            walk: watch.found(),
        })
    }
}

/// Watches how much pictures change, one after the other.
#[derive(Default)]
struct Watch {
    last: Option<Frame>,
    changes: Vec<Vec<Change>>,
    shakes: Shakes,
}

impl Watch {
    fn add(&mut self, light: &[f32]) {
        let shown: Vec<f32> = light.iter().map(|light| seen(*light)).collect();
        let (width, height) = (SIZE.0 as usize, SIZE.1 as usize);
        let now = Frame {
            width,
            height,
            pixels: shown.iter().flat_map(|v| [v.round() as u8; 4]).collect(),
            // The camera and all surfaces stand still.
            depth: vec![0.5; shown.len()],
            view_projection: Mat4::IDENTITY,
        };
        let last = self.last.take();
        self.changes
            .extend(last.map(|last| compare::changes(&last, &now)));
        self.last = Some(now);
        self.shakes.add(shown);
    }

    fn found(self) -> Unsteady {
        let across = compare::parts(SIZE.0 as usize, SIZE.1 as usize).0;
        Unsteady {
            flicker: findings::flicker(&self.changes, across),
            shakes: self.shakes.found(),
        }
    }
}

/// Adds up how far each pixel is from the mean of its neighbours in time.
#[derive(Default)]
struct Shakes {
    last: [Vec<f32>; 2],
    sums: Vec<f32>,
    frames: u32,
}

impl Shakes {
    fn add(&mut self, now: Vec<f32>) {
        let [first, middle] = &self.last;
        if first.len() == now.len() {
            self.sums.resize(now.len(), 0.0);
            for (i, sum) in self.sums.iter_mut().enumerate() {
                *sum += (middle[i] - 0.5 * (first[i] + now[i])).abs();
            }
            self.frames += 1;
        }
        self.last.swap(0, 1);
        self.last[1] = now;
    }

    fn found(mut self) -> (f32, f32) {
        let frames = self.frames.max(1) as f32;
        let mean = self.sums.iter().sum::<f32>() / self.sums.len().max(1) as f32;
        self.sums.sort_by(f32::total_cmp);
        let at = self.sums.len() * 99 / 100;
        (
            mean / frames,
            self.sums.get(at).copied().unwrap_or(0.0) / frames,
        )
    }
}

/// How far a light is from another, as a part of all of the other.
fn away(now: &[f32], other: &[f32]) -> f32 {
    let sum: f32 = now.iter().zip(other).map(|(a, b)| (a - b).abs()).sum();
    sum / other.iter().sum::<f32>().max(f32::EPSILON)
}

/// Walks with the lamp through a place, once with the light that bounces and once in a black
/// world without it.
pub fn film(
    place: &Place,
    (mut with, mut without): (HeadlessRenderer, HeadlessRenderer),
    layer: Option<HeadlessRenderer>,
) -> Result<Torch, String> {
    let with = match layer {
        Some(mut layer) => {
            switch(with.world_mut(), 0.0)?;
            wait_for_rest(&mut with)?;
            let dark = mean(&mut with)?;
            Walk::film(place, &mut layer, Some(&dark))?
        }
        None => Walk::film(place, &mut with, None)?,
    };
    let without = Walk::film(place, &mut without, Some(&with.dark))?;
    // The light of the lamp that bounced. Both pictures have the same light without the lamp, and
    // the same that comes straight from it.
    let bounced = |all: &Parts, straight: &Parts| add(all, straight, -1.0);
    let pairs = with.walked.iter().zip(&without.walked);
    let walked: Vec<Parts> = pairs
        .map(|(all, straight)| bounced(all, straight))
        .collect();
    // The largest step of the bounced light alone of a part in a frame.
    let steps: Vec<f32> = (1..walked.len())
        .map(|t| (0..walked[t].len()).map(|i| {
            let was = with.walked[t - 1][i];
            (seen(was + walked[t][i] - walked[t - 1][i]) - seen(was)).abs()
        }).fold(0.0, f32::max))
        .collect();
    let most = steps.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or_default();
    println!("  largest step of the bounced light of a part: {:.2} of 255, in frame {}; median frame {:.2}", most.1, most.0 + 1, share(&steps, 0.5));
    let places = (0..PLACES).map(|at| {
        let frame = frame_at(at);
        let rested = bounced(&with.rested[at], &without.rested[at]);
        let later = walked[frame..=frame + LATE].iter();
        let behind = later
            .map(|now| away(now, &rested))
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(&b.1));
        AtPlace {
            metres: metres(frame),
            distance: distance(&with.walked[frame], &with.rested[at]),
            bounced: away(&walked[frame], &rested),
            strength: walked[frame].iter().sum::<f32>() / rested.iter().sum::<f32>(),
            of_all: rested.iter().sum::<f32>() / with.rested[at].iter().sum::<f32>(),
            behind: behind.unwrap_or_default(),
        }
    });
    Ok(Torch {
        places: places.collect(),
        still: with.still,
        walk: with.walk,
        still_without: without.still,
        walk_without: without.walk,
    })
}

impl Torch {
    pub fn print(&self, scene: &str) {
        println!("{scene}: {} at {SPEED} m/s", super::cases::case());
        println!("  after | from its light at rest: 19 of 20 parts, all | bounced light alone: of all, away, strength | behind by");
        for at in &self.places {
            let (frames, left) = at.behind;
            println!(
                "  {:4.1} m | {:5.1} % {:5.1} % | {:5.1} % {:5.1} % {:5.1} % | {frames:3} frames, {:.2} m, then {:.1} % away",
                at.metres,
                100.0 * at.distance.0,
                100.0 * at.distance.1,
                100.0 * at.of_all,
                100.0 * at.bounced,
                100.0 * at.strength,
                metres(frames),
                100.0 * left
            );
        }
        println!("  flicker                  | pixels  parts  worst 1 %  parts above 0.5 | shakes: mean, worst 1 %");
        for (name, found) in [
            ("at rest", &self.still),
            ("at rest, nothing bounces", &self.still_without),
            ("in the walk", &self.walk),
            ("walk, nothing bounces", &self.walk_without),
        ] {
            let (flicker, (mean, worst)) = (&found.flicker, found.shakes);
            println!(
                "  {name:24} | {:6.3} {:6.3} {:10.3} {:16} | {mean:.3} {worst:.3}",
                flicker.pixels, flicker.parts, flicker.worst_percent, flicker.flickering
            );
        }
    }
}

/// TRIAL: how far the light at rest is from the first one after the lamp was switched many times,
/// and after a sun that went away in small steps and came back.
pub fn drift(place: &Place, renderer: &mut HeadlessRenderer) -> Result<(), String> {
    wait_for_rest(renderer)?;
    let first = parts_of(&mean(renderer)?, SIZE);
    let mut say = |renderer: &mut HeadlessRenderer, what: &str| -> Result<(), String> {
        wait_for_rest(renderer)?;
        let now = parts_of(&mean(renderer)?, SIZE);
        let (most, all) = distance(&now, &first);
        let more = now.iter().sum::<f32>() / first.iter().sum::<f32>() - 1.0;
        println!("{:6} {what:24} {:5.1} % {:5.1} % {:+5.1} %", place.name, 100.0 * most, 100.0 * all, 100.0 * more);
        Ok(())
    };
    say(renderer, "nothing changed")?;
    for (times, wait) in [(1, 400), (10, 45), (40, 17), (10, 200)] {
        for _ in 0..times {
            for on in [0.0, 1.0] {
                switch(renderer.world_mut(), on)?;
                renderer.run(wait)?;
            }
        }
        say(renderer, &format!("{times} x off, on, {wait} frames"))?;
    }
    for frame in (0..600).chain((0..600).rev()) {
        super::cases::set_sun(renderer, place, 2.5 * frame as f32 / 60.0);
        renderer.run(1)?;
    }
    say(renderer, "sun 25 degrees and back")
}

/// TRIAL: the steps of all pixels in the frames after a lamp went on, to find the one in which its
/// layer goes into the light at rest.
pub fn fold(place: &Place, renderer: &mut HeadlessRenderer) -> Result<(), String> {
    switch(renderer.world_mut(), 0.0)?;
    wait_for_rest(renderer)?;
    switch(renderer.world_mut(), 1.0)?;
    let shown = |all: Vec<f32>| all.into_iter().map(seen).collect::<Vec<f32>>();
    let mut last = shown(pixels(renderer)?);
    let mut steps = Vec::new();
    for frame in 1..700 {
        let now = shown(pixels(renderer)?);
        let mut away: Vec<f32> = now.iter().zip(&last).map(|(a, b)| (a - b).abs()).collect();
        let mean = away.iter().sum::<f32>() / away.len() as f32;
        away.sort_by(f32::total_cmp);
        let (most, worst) = (away[away.len() - 1], away[away.len() * 99 / 100]);
        eprintln!("shown {frame} mean {mean:.5} 1% {worst:.5} most {most:.5}");
        steps.push([mean, worst, most]);
        last = now;
    }
    println!("{}: filmed {} frames", place.name, steps.len());
    Ok(())
}

/// The GPU's times of the passes while the lamp rests and while it is carried: prints the frame
/// and each pass that takes longer in the walk.
pub fn times(
    place: &Place,
    config: RenderConfig,
    (width, height): (u32, u32),
) -> Result<(), String> {
    let mut renderer = HeadlessRenderer::new(place.document.clone(), config, width, height)?;
    super::film::prepare(place, &mut renderer);
    carry(&mut renderer, place, 0)?;
    wait_for_rest(&mut renderer)?;
    if std::env::var("VX_CLOCK").is_ok() {
        // Whole frames by the clock, four times in turn: at rest and in the walk.
        let mut found = [Vec::new(), Vec::new()];
        for _ in 0..4 {
            for (walks, found) in found.iter_mut().enumerate() {
                carry(&mut renderer, place, 0)?;
                wait_for_rest(&mut renderer)?;
                let start = std::time::Instant::now();
                for frame in 0..300 {
                    if walks > 0 { carry(&mut renderer, place, frame)?; }
                    renderer.run(1)?;
                }
                renderer.probes_rest();
                found.push(start.elapsed().as_secs_f32() * 1e3 / 300.0);
            }
        }
        println!("{:6} ms a frame by the clock: at rest {:.2?} in the walk {:.2?}", place.name, found[0], found[1]);
        return Ok(());
    }
    renderer.set_measuring(true);
    let still = passes(&mut renderer, WALK, |_, _| Ok(()))?;
    let walk = passes(&mut renderer, WALK, |renderer, frame| {
        carry(renderer, place, frame)
    })?;
    println!(
        "{}: ms of the GPU at {width}×{height}, median (95th percentile)",
        place.name
    );
    for (name, walk) in &walk {
        let none = vec![0.0];
        let still = still.get(name).unwrap_or(&none);
        if share(walk, 0.5) - share(still, 0.5) > 0.02 || name == FRAME {
            println!(
                "  {name:24} at rest {:6.2} ({:.2})   in the walk {:6.2} ({:.2})",
                share(still, 0.5),
                share(still, 0.95),
                share(walk, 0.5),
                share(walk, 0.95)
            );
        }
    }
    Ok(())
}

/// The name under which all passes of a frame are counted together.
const FRAME: &str = "all passes";

/// The GPU's ms of each pass in the frames that are drawn.
fn passes(
    renderer: &mut HeadlessRenderer,
    frames: usize,
    mut before: impl FnMut(&mut HeadlessRenderer, usize) -> Result<(), String>,
) -> Result<BTreeMap<String, Vec<f32>>, String> {
    let mut found: BTreeMap<String, Vec<f32>> = BTreeMap::new();
    let first = renderer.frame_index();
    let mut newest = 0;
    for frame in 0..frames {
        before(renderer, frame)?;
        renderer.run(1)?;
        let Some(times) = renderer.frame_times() else {
            continue;
        };
        if times.frame < first || times.frame == newest {
            continue;
        }
        newest = times.frame;
        let mut all = 0.0;
        for pass in &times.passes {
            let ms = pass.gpu.map_or(0.0, |time| time.as_secs_f32() * 1e3);
            all += ms;
            found.entry(pass.name.clone()).or_default().push(ms);
        }
        found.entry(FRAME.to_string()).or_default().push(all);
    }
    Ok(found)
}

/// What a share of the values does not exceed.
fn share(values: &[f32], share: f32) -> f32 {
    let mut values = values.to_vec();
    values.sort_by(f32::total_cmp);
    let at = (values.len() as f32 * share) as usize;
    values
        .get(at.min(values.len().max(1) - 1))
        .copied()
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_is_walked_at_its_speed_and_begins_again() {
        let way = [
            Vec3::ZERO,
            Vec3::X * 3.0,
            Vec3::new(3.0, 0.0, 1.0),
            Vec3::ZERO,
        ];
        assert_eq!(on_way(&way, 1.5), Vec3::X * 1.5);
        assert!(on_way(&way, 3.5).distance(Vec3::new(3.0, 0.0, 0.5)) < 1e-5);
        let whole = 4.0 + 10.0_f32.sqrt();
        assert!(on_way(&way, whole + 1.0).distance(Vec3::X) < 1e-4);
        assert_eq!(metres(60), SPEED);
        assert!(frame_at(PLACES - 1) + LATE <= WALK);
    }

    #[test]
    fn light_that_changes_evenly_does_not_shake() {
        let shakes = |lights: &[f32]| {
            let mut shakes = Shakes::default();
            lights.iter().for_each(|light| shakes.add(vec![*light; 4]));
            shakes.found()
        };
        assert!(shakes(&[100.0, 101.0, 102.0, 103.0]).0 < 1e-3);
        let (mean, worst) = shakes(&[100.0, 102.0, 100.0, 102.0]);
        assert!((mean - 2.0).abs() < 1e-2 && (worst - 2.0).abs() < 1e-2);
    }

    #[test]
    fn a_light_is_away_by_its_part_of_the_other() {
        assert!((away(&[0.5, 1.5], &[1.0, 1.0]) - 0.5).abs() < 1e-6);
        assert_eq!(share(&[3.0, 1.0, 2.0], 0.5), 2.0);
    }
}
