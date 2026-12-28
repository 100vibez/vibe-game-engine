//! The engine reads the content that `scripts/fetch_demo_content.py` fetches (G14 of the demo
//! plan): each model with its buffers and pictures, each picture of a material, the sky, and
//! each sound, played by the demo game itself.
//!
//! The content is not kept in git (ADR-0023), so these tests are ignored. After a fetch:
//!
//! ```text
//! python3 scripts/fetch_demo_content.py
//! cargo test -p vibe-demo --test fetched_content -- --ignored
//! ```
//!
//! `python3 scripts/fetch_demo_content.py --check` says whether every file of the manifest is
//! in place; these tests read what is there.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use vibe_demo::{game, PROJECT_FOLDER};
use vibe_engine::assets::project::Project;
use vibe_engine::assets::{EncodedImage, GltfLoader, HdrLoader, TextureLoader};
use vibe_engine::audio::{AudioOutput, AudioOutputKind};
use vibe_engine::prelude::*;

/// Why the tests are ignored, and how to run them.
const FETCH_FIRST: &str = "needs the fetched content: run python3 scripts/fetch_demo_content.py, \
     then cargo test -p vibe-demo --test fetched_content -- --ignored";

/// The samples per second of the offline output that the sounds are played to.
const RATE: u32 = 48_000;

/// The folder that the script fetches into: `Content/Fetched` of the demo project.
fn fetched() -> PathBuf {
    let folder = Path::new(PROJECT_FOLDER).join("Content").join("Fetched");
    assert!(
        folder.is_dir(),
        "{} does not exist; this test {FETCH_FIRST}",
        folder.display()
    );
    folder
}

/// The files under `folder` whose extension is one of `extensions`, sorted. Fails when there
/// is none, as a fetch always brings some.
fn files_in(folder: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        let entries = std::fs::read_dir(&next).expect("a folder of the fetched content is read");
        for entry in entries {
            let path = entry.expect("an entry of the folder is read").path();
            if path.is_dir() {
                folders.push(path);
            } else if has_extension(&path, extensions) {
                found.push(path);
            }
        }
    }
    found.sort();
    assert!(
        !found.is_empty(),
        "no {extensions:?} file in {}; this test {FETCH_FIRST}",
        folder.display()
    );
    found
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extensions.contains(&extension.to_ascii_lowercase().as_str()))
}

/// The name of a file as a scene or a source names it: its path in the project.
fn name_in_project(path: &Path) -> String {
    let relative = path
        .strip_prefix(PROJECT_FOLDER)
        .expect("the file is in the project");
    relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

#[test]
#[ignore = "needs the fetched content: python3 scripts/fetch_demo_content.py"]
fn each_model_is_read_with_its_meshes_materials_and_pictures() {
    for path in files_in(&fetched().join("Models"), &["gltf", "glb"]) {
        let model = GltfLoader::load_from_file(&path)
            .unwrap_or_else(|err| panic!("{} is not read: {err}", path.display()));
        let name = path.display();
        assert!(!model.placed_meshes().is_empty(), "{name} places no mesh");
        assert!(!model.materials.is_empty(), "{name} has no material");
        assert!(!model.textures.is_empty(), "{name} has no picture");
        for mesh in &model.meshes {
            for primitive in &mesh.parts {
                let points = primitive.positions.len();
                assert!(points >= 3, "a mesh of {name} has {points} points");
                assert!(
                    primitive.normals.is_some(),
                    "a mesh of {name} has no normals"
                );
                assert!(primitive.uvs.is_some(), "a mesh of {name} has no UVs");
            }
        }
        for texture in &model.textures {
            let picture = texture
                .decode()
                .unwrap_or_else(|err| panic!("a picture of {name} is not read: {err}"));
            assert!(picture.width() > 0 && picture.height() > 0);
        }
    }
}

#[test]
#[ignore = "needs the fetched content: python3 scripts/fetch_demo_content.py"]
fn each_picture_of_a_material_is_read_as_the_renderer_reads_it() {
    for path in files_in(&fetched().join("Materials"), &["png", "jpg", "jpeg"]) {
        let name = path.display();
        let bytes = std::fs::read(&path).expect("the picture is read");
        let encoded = EncodedImage::new(bytes)
            .unwrap_or_else(|err| panic!("{name} is not a picture that the engine reads: {err}"));
        let picture = TextureLoader::load_from_file(&path)
            .unwrap_or_else(|err| panic!("{name} is not decoded: {err}"));
        assert_eq!(
            (encoded.width(), encoded.height()),
            (picture.width(), picture.height()),
            "{name}"
        );
        assert_eq!(picture.width(), 1024, "{name} is not the 1k picture");
    }
}

#[test]
#[ignore = "needs the fetched content: python3 scripts/fetch_demo_content.py"]
fn the_sky_is_read_as_a_picture_of_the_whole_sphere() {
    for path in files_in(&fetched().join("Sky"), &["hdr"]) {
        let name = path.display();
        let sky = HdrLoader::load(&path).unwrap_or_else(|err| panic!("{name} is not read: {err}"));
        let (width, height) = sky.size();
        assert_eq!(width, 2 * height, "{name} is not 2:1");
        let (red, green, blue) = sky.sample(0.5, 0.25);
        let finite = [red, green, blue].iter().all(|value| value.is_finite());
        assert!(
            finite && red + green + blue > 0.0,
            "{name} has no light above"
        );
    }
}

#[test]
#[ignore = "needs the fetched content: python3 scripts/fetch_demo_content.py"]
fn each_sound_plays_in_the_demo_game() {
    let sounds = files_in(&fetched().join("Sounds"), &["ogg", "wav"]);
    let project = Project::open(Path::new(PROJECT_FOLDER)).expect("the demo opens");
    let output = AudioSettings {
        output: AudioOutputKind::Offline { sample_rate: RATE },
        ..AudioSettings::default()
    };
    let mut app = game(project).resource(output).into_app();
    let sources: Vec<(String, Entity)> = sounds
        .iter()
        .map(|path| {
            let name = name_in_project(path);
            let source = AudioSource::new(name.clone()).not_spatial();
            (name, app.world_mut().spawn(source))
        })
        .collect();

    let silent = wait_until_all_play(&mut app, &sources);
    assert!(silent.is_empty(), "these sounds do not play: {silent:?}");

    let mut output = app.world_mut().resource_mut::<AudioOutput>();
    let mixed = output
        .render(RATE as usize / 4)
        .expect("the output is offline");
    let loudest = mixed
        .iter()
        .flatten()
        .fold(0.0_f32, |most, s| most.max(s.abs()));
    assert!(loudest > 0.01, "the sounds are silent: {loudest}");
}

/// Runs frames until each source plays, for at most a few seconds of frames. Gives the names
/// of the sounds that still do not.
fn wait_until_all_play(app: &mut App, sources: &[(String, Entity)]) -> Vec<String> {
    let silent = |app: &App| -> Vec<String> {
        let output = app.world().resource::<AudioOutput>();
        let waiting = sources
            .iter()
            .filter(|(_, entity)| !output.is_playing(*entity));
        waiting.map(|(name, _)| name.clone()).collect()
    };
    // Sounds load on the loading threads (REQ-AUDIO-006), so the wait is in time, not in frames.
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        app.update();
        if silent(app).is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    silent(app)
}
