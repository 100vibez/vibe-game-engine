//! Shaders read from the sources (REQ-RND-074, ADR-0115 option 7.4): a renderer of a build
//! with debug assertions, started with `VIBE_SHADER_SOURCES`, draws with the files of that
//! folder, follows a change of a file at its next frames, and keeps its picture when a file
//! does not compile, with the error in the log.
//!
//! The folder is a process-wide setting, so this program has one test.
#![cfg(debug_assertions)]

#[path = "gpu_driver/mod.rs"]
mod gpu_driver;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use image::RgbaImage;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{DirectionalLight, Material, RenderConfig};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};
use vibe_engine::SHADER_SOURCES;

/// The line of the tone mapping that the test changes.
const LINE: &str =
    "    let color = saturate(apply_tonemapping(hdr, params.mode, params.white_point));";
/// The same line, tinted: no green.
const TINTED: &str =
    "    let color = vec3(1.0, 0.0, 1.0) * saturate(apply_tonemapping(hdr, params.mode, params.white_point));";
/// The same line, with a mistake.
const BROKEN: &str =
    "    let color = saturate(apply_tonemapping(hdr, params.mode, params.white_point)) +;";

/// Keeps what the renderer says, and shows it.
struct Said(Mutex<Vec<String>>);

impl log::Log for Said {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info && metadata.target().starts_with("vibe")
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            let line = format!("{} {}", record.level(), record.args());
            eprintln!("{line}");
            self.0.lock().expect("log lock").push(line);
        }
    }

    fn flush(&self) {}
}

static SAID: Said = Said(Mutex::new(Vec::new()));

/// A copy of the renderer's shaders in a folder of the test.
fn copy_of_the_shaders() -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vibe-renderer/src/shaders");
    let to = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("shader_sources");
    let _ = std::fs::remove_dir_all(&to);
    copy_folder(&from, &to);
    to
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).expect("the shaders").flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy_folder(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).expect("a copy");
        }
    }
}

/// Replaces `old` with `new` in the file `path`.
fn edit(path: &Path, old: &str, new: &str) {
    let text = std::fs::read_to_string(path).expect("the shader");
    assert!(text.contains(old), "{old}");
    std::fs::write(path, text.replace(old, new)).expect("written");
}

/// A grey floor in the light of a sun.
fn scene() -> SceneDocument {
    let mut doc = SceneDocument::new("shader sources");
    doc.spawn("Camera")
        .position_vec(Vec3::new(0.0, 4.0, 8.0))
        .looking_at(Vec3::ZERO)
        .camera_perspective(60.0)
        .build();
    let grey = Material {
        base_color: Vec4::new(0.5, 0.5, 0.5, 1.0),
        roughness: 0.9,
        ..Default::default()
    };
    doc.spawn_plane()
        .scale(40.0, 1.0, 40.0)
        .material(grey)
        .build();
    let towards = Vec3::new(-0.5, -1.0, -0.3).normalize();
    let sun = DirectionalLight::new(towards, Vec3::ONE).with_intensity(2.0);
    doc.spawn("Sun").component("DirectionalLight", &sun).build();
    doc
}

/// The mean of the red and of the green channel.
fn red_and_green(image: &RgbaImage) -> (f64, f64) {
    let count = f64::from(image.width() * image.height());
    let sum = |channel: usize| image.pixels().map(|p| f64::from(p[channel])).sum::<f64>();
    (sum(0) / count, sum(1) / count)
}

/// Draws frames until `done` holds for the picture, for at most five seconds.
fn draw_until(renderer: &mut HeadlessRenderer, done: impl Fn(&RgbaImage) -> bool) -> RgbaImage {
    let start = Instant::now();
    loop {
        let image = renderer.render(1).expect("a frame");
        if done(&image) || start.elapsed() > Duration::from_secs(5) {
            return image;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Whether the picture is grey, as the scene is drawn by the shaders in the program.
fn is_grey(image: &RgbaImage) -> bool {
    let (red, green) = red_and_green(image);
    green > 20.0 && (red - green).abs() < 10.0
}

/// Whether the picture is magenta, as the tinted tone mapping draws it.
fn is_magenta(image: &RgbaImage) -> bool {
    let (red, green) = red_and_green(image);
    green < 1.0 && red > 20.0
}

/// Breaks the tone mapping in `file`, tinted, and returns once the log names the place of
/// the mistake.
fn break_and_see_the_error(renderer: &mut HeadlessRenderer, file: &Path) {
    let text = std::fs::read_to_string(file).expect("the shader");
    let line = text.lines().position(|text| text == TINTED);
    let line = line.expect("the tinted line") + 1;
    edit(file, TINTED, BROKEN);
    let place = format!("tonemapping.wgsl:{line}:");
    let reported = || {
        let said = SAID.0.lock().expect("log lock");
        said.iter().any(|l| l.contains(&place))
    };
    let start = Instant::now();
    while !reported() && start.elapsed() < Duration::from_secs(5) {
        renderer.render(1).expect("a frame without a panic");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(reported(), "the error names {place}");
}

#[test]
fn req_rnd_074_a_changed_shader_changes_the_picture_and_a_broken_one_keeps_it() {
    let folder = copy_of_the_shaders();
    std::env::set_var(SHADER_SOURCES, &folder);
    log::set_logger(&SAID).expect("the only logger");
    log::set_max_level(log::LevelFilter::Info);

    let made = || HeadlessRenderer::new(scene(), RenderConfig::default(), 160, 90);
    let Some(mut renderer) = gpu_driver::open(made) else {
        return;
    };
    let before = renderer.render(4).expect("a frame");
    assert!(is_grey(&before), "grey: {:?}", red_and_green(&before));

    // A change of the file is in the picture a few frames later, with no new renderer.
    let tone_mapping = folder.join("tonemapping.wgsl");
    edit(&tone_mapping, LINE, TINTED);
    let tinted = draw_until(&mut renderer, is_magenta);
    assert!(is_magenta(&tinted), "magenta: {:?}", red_and_green(&tinted));

    // A mistake keeps the last picture, and the log says where it is.
    break_and_see_the_error(&mut renderer, &tone_mapping);
    let kept = renderer.render(4).expect("a frame");
    assert!(
        is_magenta(&kept),
        "still magenta: {:?}",
        red_and_green(&kept)
    );

    // A pass made for the first time while the file is broken, here for another size, draws
    // with the copy in the program.
    renderer.resize(200, 100);
    let copy = renderer.render(4).expect("a frame without a panic");
    assert!(is_grey(&copy), "the program's: {:?}", red_and_green(&copy));

    // Mended, the file is read again, also by the pass that drew with the copy.
    edit(&tone_mapping, BROKEN, TINTED);
    let mended = draw_until(&mut renderer, is_magenta);
    assert!(
        is_magenta(&mended),
        "magenta again: {:?}",
        red_and_green(&mended)
    );
}
