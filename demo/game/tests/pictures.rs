//! A picture of each level, from a fixed view, is compared with the one kept in
//! `tests/pictures/` (the check of milestone M3 in `devlog/roadmap/demo-game.md`).
//!
//! The levels are drawn as the game draws them, with the render settings of the project, with the
//! fetched content and a GPU, so the tests are ignored:
//!
//! ```text
//! python3 scripts/fetch_demo_content.py
//! cargo test -p vibe-demo --test pictures -- --ignored
//! ```
//!
//! The kept pictures are small (160 by 90 pixels, each the average of 4 by 4 pixels of the
//! picture drawn), so that the differences between two GPUs in single pixels do not count,
//! and a missing texture, model or sky, or a level that changed, does. The pictures drawn are
//! written to `target/demo-pictures/` to look at. When a level or the renderer changes on
//! purpose, inspect the result and replace only the picture of the affected view. This command
//! replaces the Room picture.
//!
//! ```text
//! VIBE_UPDATE_DEMO_PICTURE=room cargo test -p vibe-demo --test pictures -- --ignored
//! ```
//!
//! For the Archive choose `archive_rooms_before`, `archive_rooms_after`,
//! `archive_lever_before` or `archive_lever_after`. Run the comparison again
//! with the variable unset. Time the four views separately on an Apple M5.
//!
//! ```text
//! VIBE_MEASURE_ARCHIVE=1 cargo test -p vibe-demo --release --test pictures req_demo_016_measure_archive_frames -- --ignored --nocapture
//! ```

#[path = "pictures/archive.rs"]
mod archive;
#[path = "pictures/shadows.rs"]
mod shadows;

use std::path::{Path, PathBuf};

use vibe_demo::PROJECT_FOLDER;
use vibe_engine::assets::AssetRoot;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::RenderConfig;
use vibe_engine::scene::SceneDocument;
use vibe_engine::{read_render_choices, rendering_file};

/// The size of the picture drawn.
const DRAWN: (u32, u32) = (640, 360);

/// How many pixels of the picture drawn make one pixel of the kept picture, in each
/// direction.
const BLOCK: u32 = 4;

/// Frames drawn before the picture, so that temporal smoothing and the probes settle.
const FRAMES: u32 = 30;

/// The largest average difference of a colour from the kept picture, from 0 to 1.
const MEAN_LIMIT: f32 = 0.03;

/// A pixel of the kept picture differs when one of its colours is this much off, and the
/// part of the pixels that may differ.
const PIXEL_LIMIT: f32 = 0.1;
const DIFFERING_LIMIT: f32 = 0.02;

/// A level and the view of its picture: from where, and towards which point.
struct View {
    name: &'static str,
    scene: &'static str,
    eye: Vec3,
    target: Vec3,
}

/// The climb and summit of the Tower, the courtyard from beside the arcade, by the start, with the
/// ledge, the well, the plate and the gate, and the room towards its exit.
const VIEWS: [View; 4] = [
    View {
        name: "tower_start",
        scene: "Content/Scenes/Tower.vscene",
        eye: Vec3::new(3., 2.8, 5.),
        target: Vec3::new(0., 1.7, -1.),
    },
    View {
        name: "tower_top",
        scene: "Content/Scenes/Tower.vscene",
        eye: Vec3::new(0., 16.1, -21.),
        target: Vec3::new(0., 0., -40.),
    },
    View {
        name: "courtyard",
        scene: "Content/Scenes/Courtyard.vscene",
        eye: Vec3::new(4.3, 1.9, 4.8),
        target: Vec3::new(-1.5, 1.0, -12.0),
    },
    View {
        name: "room",
        scene: "Content/Scenes/Room.vscene",
        eye: Vec3::new(0.0, 1.62, 3.0),
        target: Vec3::new(0.0, 1.2, -5.0),
    },
];

/// A picture of 8-bit colours, row after row.
struct Picture {
    width: u32,
    height: u32,
    rgb: Vec<u8>,
}

impl Picture {
    /// The colour of a pixel, each from 0 to 1.
    fn color(&self, x: u32, y: u32) -> [f32; 3] {
        let at = ((y * self.width + x) * 3) as usize;
        [0, 1, 2].map(|c| f32::from(self.rgb[at + c]) / 255.0)
    }

    /// The picture as a binary PPM file (P6), which any viewer of pictures opens.
    fn ppm(&self) -> Vec<u8> {
        let mut bytes = format!("P6\n{} {}\n255\n", self.width, self.height).into_bytes();
        bytes.extend_from_slice(&self.rgb);
        bytes
    }

    /// Reads a binary PPM file as [`Picture::ppm`] writes it.
    fn read_ppm(bytes: &[u8]) -> Self {
        let start = String::from_utf8_lossy(&bytes[..bytes.len().min(32)]);
        let mut fields = start.split_ascii_whitespace();
        assert_eq!(fields.next(), Some("P6"), "a binary PPM file");
        let mut number = || {
            let field = fields.next().and_then(|field| field.parse::<u32>().ok());
            field.expect("a number of the header")
        };
        let (width, height) = (number(), number());
        let header = format!("P6\n{width} {height}\n255\n").len();
        Self {
            width,
            height,
            rgb: bytes[header..].to_vec(),
        }
    }
}

/// The turn of a camera that looks from `eye` towards `target`: along its local -Z.
fn looking(eye: Vec3, target: Vec3) -> Quat {
    let ahead = (target - eye).normalize();
    let yaw = (-ahead.x).atan2(-ahead.z);
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(ahead.y.asin())
}

/// The configuration of the game: the render settings of the project.
fn render_config() -> RenderConfig {
    let file = rendering_file(&Path::new(PROJECT_FOLDER).join("Config"));
    let choices = read_render_choices(&file).expect("the render settings are read");
    choices.expect("the project has render settings").config()
}

/// Create a renderer with the project settings and place the camera.
fn prepare(view: &View, scene: SceneDocument, size: (u32, u32)) -> HeadlessRenderer {
    // The camera is under the player, and is placed against it.
    let player = scene.entities.iter().find(|entity| entity.name == "Player");
    let player = player.expect("the level has a player").transform.position;
    let (width, height) = size;
    let mut renderer = HeadlessRenderer::new(scene, render_config(), width, height)
        .unwrap_or_else(|err| panic!("the level is not drawn: {err}"));
    renderer
        .world_mut()
        .insert_resource(AssetRoot::new(PROJECT_FOLDER));
    renderer.move_camera(view.eye - player, looking(view.eye, view.target));
    renderer
}

fn draw(view: &View) -> Picture {
    let file = Path::new(PROJECT_FOLDER).join(view.scene);
    let scene = SceneDocument::load(&file).expect("the level is read");
    let mut renderer = prepare(view, scene, DRAWN);
    picture(&mut renderer, view.name, FRAMES)
}

fn picture(renderer: &mut HeadlessRenderer, name: &str, frames: u32) -> Picture {
    let (width, height) = DRAWN;
    let image = renderer.render(frames).expect("a picture");
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("../demo-pictures");
    std::fs::create_dir_all(&folder).expect("the folder of the pictures is made");
    let drawn = folder.join(format!("{name}.png"));
    image.save(&drawn).expect("the picture is written");
    let rgb = image.as_raw().chunks(4).flat_map(|p| [p[0], p[1], p[2]]);
    let picture = Picture {
        width,
        height,
        rgb: rgb.collect(),
    };
    small(&picture)
}

/// The picture with each block of [`BLOCK`] by [`BLOCK`] pixels made one, of their average.
fn small(picture: &Picture) -> Picture {
    let (width, height) = (picture.width / BLOCK, picture.height / BLOCK);
    let mut rgb = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0.0_f32; 3];
            for (dx, dy) in (0..BLOCK).flat_map(|dx| (0..BLOCK).map(move |dy| (dx, dy))) {
                let color = picture.color(x * BLOCK + dx, y * BLOCK + dy);
                sum = [0, 1, 2].map(|c| sum[c] + color[c]);
            }
            let count = (BLOCK * BLOCK) as f32;
            rgb.extend(sum.map(|s| (s / count * 255.0).round() as u8));
        }
    }
    Picture { width, height, rgb }
}

/// The file of the kept picture of a level.
fn kept(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures");
    folder.join(format!("{name}.ppm"))
}

/// The average difference of the colours, and the part of the pixels that differ.
fn compare(drawn: &Picture, kept: &Picture) -> (f32, f32) {
    assert_eq!((drawn.width, drawn.height), (kept.width, kept.height));
    let (mut total, mut differing) = (0.0, 0);
    for (x, y) in (0..kept.height).flat_map(|y| (0..kept.width).map(move |x| (x, y))) {
        let (a, b) = (drawn.color(x, y), kept.color(x, y));
        let off = [0, 1, 2].map(|c| (a[c] - b[c]).abs());
        total += off.iter().sum::<f32>() / 3.0;
        differing += usize::from(off.iter().any(|d| *d > PIXEL_LIMIT));
    }
    let pixels = (kept.width * kept.height) as f32;
    (total / pixels, differing as f32 / pixels)
}

#[test]
#[ignore = "needs the fetched content and a GPU: python3 scripts/fetch_demo_content.py"]
fn each_level_looks_as_its_kept_picture() {
    // A separate ignored writer could run alongside the comparison under `--ignored`.
    if let Some(name) = std::env::var_os("VIBE_UPDATE_DEMO_PICTURE") {
        if archive::update(&name) {
            return;
        }
        let view = VIEWS
            .iter()
            .find(|view| name == view.name)
            .unwrap_or_else(|| panic!("unknown demo view {name:?}"));
        std::fs::write(kept(view.name), draw(view).ppm()).expect("the kept picture is written");
        return;
    }

    for view in &VIEWS {
        check(view.name, &draw(view));
    }
    archive::check_views();
}

fn check(name: &str, drawn: &Picture) {
    let bytes = std::fs::read(kept(name)).unwrap_or_else(|err| panic!("cannot read {name}: {err}"));
    let (mean, differing) = compare(drawn, &Picture::read_ppm(&bytes));
    assert!(
        mean < MEAN_LIMIT && differing < DIFFERING_LIMIT,
        "{name}: the colours differ by {mean:.3} on average, and {:.1}% of the pixels \
         differ; the picture drawn is in target/demo-pictures/",
        differing * 100.0
    );
}
