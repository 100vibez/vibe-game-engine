//! The pictures and the time of the showcase scene, next to the Archive that it is made from.
//! It is not a level of the game: no exit leads to it, and it has no kept picture.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use vibe_demo::{FETCHED_CONTENT, PROJECT_FOLDER};
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::scene::{EntityIdMap, SceneDocument};

use super::{prepare, View};

/// The folder that the pictures and the times are written to. Nothing runs without it.
const OUT: &str = "VIBE_SHOWCASE_OUT";

const SIZE: (u32, u32) = (2560, 1440);

/// Frames whose times are read, after the picture has settled.
const TIMED: usize = 300;

const ARCHIVE: &str = "Content/Scenes/Archive.vscene";
const SHOWCASE: &str = "Content/Showcase/SunlitArchive.vscene";

/// Across the first room of shelves: the window on the left, its sunlight on the right.
const fn into_the_light(name: &'static str, scene: &'static str) -> View {
    View {
        name,
        scene,
        eye: Vec3::new(3.9, 1.7, -18.3),
        target: Vec3::new(-0.1, 1.5, -22.8),
    }
}

/// From the far corner up to the window, almost against the sun.
const fn against_the_sun(name: &'static str, scene: &'static str) -> View {
    View {
        name,
        scene,
        eye: Vec3::new(3.6, 1.5, -26.0),
        target: Vec3::new(-4.9, 3.6, -20.0),
    }
}

/// Along the hall, the view `archive_rooms` of the Archive.
const fn along_the_hall(name: &'static str, scene: &'static str) -> View {
    View {
        name,
        scene,
        eye: Vec3::new(0.0, 1.65, -20.3),
        target: Vec3::new(0.0, 1.7, -32.0),
    }
}

const VIEWS: [View; 6] = [
    into_the_light("light_before", ARCHIVE),
    into_the_light("light_after", SHOWCASE),
    against_the_sun("sun_before", ARCHIVE),
    against_the_sun("sun_after", SHOWCASE),
    along_the_hall("hall_before", ARCHIVE),
    along_the_hall("hall_after", SHOWCASE),
];

/// The scene of a view, settled, with the lamps of the lever lit or not.
fn settled(view: &View, lit: bool) -> HeadlessRenderer {
    let file = Path::new(PROJECT_FOLDER).join(view.scene);
    let scene = SceneDocument::load(&file).expect("the scene is read");
    let powered: Vec<_> = (scene.entities.iter())
        .filter(|entity| entity.has_component("PoweredLight"))
        .map(|entity| entity.id)
        .collect();
    let mut renderer = prepare(view, scene, SIZE);
    if !lit {
        let world = renderer.world_mut();
        let ids = world.resource::<EntityIdMap>();
        let lamps: Vec<Entity> = (powered.iter())
            .map(|id| ids.get_entity(*id).expect("a lamp"))
            .collect();
        for lamp in lamps {
            assert!(world.start_inactive(lamp));
        }
    }
    renderer.run(1).expect("the first frame");
    while renderer.probes_rest() != Some(true) {
        assert!(renderer.frame_index() < 4096, "{} settles", view.name);
        renderer.run(1).expect("a frame");
    }
    renderer.run(32).expect("temporal smoothing settles");
    renderer
}

/// How much the picture changes between frames that follow each other, although nothing
/// moves: the largest change of a colour, of 255, the largest part of the pixels that changed
/// by more than 2. Writes a picture of the largest change of each pixel, 8 times as bright,
/// to `map_file`.
fn flicker(renderer: &mut HeadlessRenderer, map_file: &Path) -> (u8, f64) {
    let mut last = renderer.render(1).expect("a picture");
    let mut map = last.clone();
    map.pixels_mut().for_each(|pixel| pixel.0 = [0, 0, 0, 255]);
    let (mut most, mut part) = (0, 0.0_f64);
    for _ in 0..16 {
        let next = renderer.render(1).expect("a picture");
        let mut changed = 0;
        for ((a, b), shown) in last.pixels().zip(next.pixels()).zip(map.pixels_mut()) {
            let channels = a.0.iter().zip(b.0).map(|(a, b)| a.abs_diff(b));
            let change = channels.max().unwrap_or(0);
            most = most.max(change);
            changed += usize::from(change > 2);
            let bright = shown.0[0].max(change.saturating_mul(8));
            shown.0 = [bright, bright, bright, 255];
        }
        part = part.max(changed as f64 / f64::from(SIZE.0 * SIZE.1));
        last = next;
    }
    map.save(map_file).expect("the map is written");
    (most, part)
}

fn median(mut times: Vec<Duration>) -> f64 {
    times.sort_unstable();
    times[times.len() / 2].as_secs_f64() * 1000.0
}

/// The median time of each pass on the GPU and of whole frames by the clock, in ms. The clock
/// waits for the GPU after each frame, and runs with the timers off.
fn times(renderer: &mut HeadlessRenderer) -> String {
    let mut clock = Vec::with_capacity(TIMED);
    for _ in 0..TIMED {
        let start = Instant::now();
        renderer.run(1).expect("a frame");
        clock.push(start.elapsed());
    }
    renderer.set_measuring(true);
    let mut passes: BTreeMap<String, Vec<Duration>> = BTreeMap::new();
    let mut sums = Vec::with_capacity(TIMED);
    let mut newest = None;
    while sums.len() < TIMED {
        renderer.run(1).expect("a frame");
        let Some(times) = renderer.frame_times() else {
            continue;
        };
        if newest.replace(times.frame) == Some(times.frame) {
            continue;
        }
        let mut sum = Duration::ZERO;
        for pass in &times.passes {
            // On an Apple GPU, a pass without work has no time.
            let Some(gpu) = pass.gpu else { continue };
            sum += gpu;
            passes.entry(pass.name.clone()).or_default().push(gpu);
        }
        sums.push(sum);
    }
    renderer.set_measuring(false);
    let mut rows: Vec<(String, f64)> = (passes.into_iter())
        .map(|(name, times)| (name, median(times)))
        .collect();
    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut text = format!(
        "  clock {:.3}\n  gpu, sum of the passes {:.3}\n",
        median(clock),
        median(sums)
    );
    for (name, time) in rows {
        text += &format!("    {name} {time:.3}\n");
    }
    text
}

/// The fetched files that a scene names. `levels.rs` holds those of the Archive to the manifest.
fn fetched(scene: &str) -> BTreeSet<String> {
    let file = Path::new(PROJECT_FOLDER).join(scene);
    let text = std::fs::read_to_string(file).expect("the scene is read");
    let names = text.split('"').filter_map(|name| name.split_once("?path="));
    let names = names.map(|(_, path)| path);
    let names = names.filter(|path| path.starts_with(FETCHED_CONTENT));
    names.map(str::to_owned).collect()
}

#[test]
fn the_showcase_needs_no_content_that_the_archive_does_not() {
    let (archive, showcase) = (fetched(ARCHIVE), fetched(SHOWCASE));
    assert!(!showcase.is_empty(), "the showcase names fetched files");
    let more: Vec<_> = showcase.difference(&archive).collect();
    assert!(more.is_empty(), "only the showcase names {more:?}");
}

/// Draws and times each view, and writes the pictures and `times.txt`:
///
/// ```text
/// VIBE_SHOWCASE_OUT=<folder> cargo test -p vibe-demo --release --test pictures \
///     the_showcase_next_to_the_archive -- --ignored --nocapture
/// ```
///
/// Without the folder it fails, because a measurement that measured nothing must not pass.
#[test]
#[ignore = "needs the fetched content and a GPU, and a folder in VIBE_SHOWCASE_OUT"]
fn the_showcase_next_to_the_archive() {
    let out = std::env::var_os(OUT).map(PathBuf::from);
    let out = out.expect("nothing was measured: VIBE_SHOWCASE_OUT names the folder to write to");
    std::fs::create_dir_all(&out).expect("the folder is made");
    let mut report = String::new();
    for (view, lit) in VIEWS.iter().flat_map(|view| [(view, false), (view, true)]) {
        let mut renderer = settled(view, lit);
        let name = format!("{}_{}", view.name, if lit { "lit" } else { "dark" });
        let picture = renderer.render(1).expect("a picture");
        let file = out.join(format!("{name}.png"));
        picture.save(file).expect("the picture is written");
        let map_file = out.join(format!("{name}_changes.png"));
        let (most, part) = flicker(&mut renderer, &map_file);
        let gpu = renderer.gpu();
        report += &format!("{name}, {gpu}, {} x {}\n", SIZE.0, SIZE.1);
        report += &format!("  between frames: at most {most} of 255, {part:.6} of the pixels\n");
        report += &times(&mut renderer);
    }
    print!("{report}");
    std::fs::write(out.join("times.txt"), report).expect("the times are written");
}
