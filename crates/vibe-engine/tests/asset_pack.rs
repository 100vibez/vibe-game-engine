//! A game that is given a pack reads its assets from it (REQ-ASSET-013).
//!
//! The tests run an app without a window. The pack is built from files in memory by the
//! build step of REQ-ASSET-012, and is given to the game as bytes or as two files.

mod asset_files;

use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

use asset_files::*;
use vibe_engine::assets::{build_asset_pack, AssetRoot, GltfScene, HdrImage};
use vibe_engine::ecs::{EventReader, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::resource;

const STONE: &str = "textures/stone.png";

/// The pack and the index of these names, read from the files in memory.
fn pack_of(files: &Files, names: &[&str]) -> (Vec<u8>, Vec<u8>) {
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let root = AssetRoot::default();
    build_asset_pack(&root, &files.reader(), names, &mut pack, &mut index)
        .expect("the pack is built");
    (pack.into_inner(), index)
}

/// The pack of the four good files.
fn good_pack() -> (Vec<u8>, Vec<u8>) {
    pack_of(&Files::good(), &[MODEL, WOOD, STONE, DAY])
}

fn app_with((pack, index): (Vec<u8>, Vec<u8>)) -> App {
    Game::new().asset_pack_bytes(pack, index).into_app()
}

/// A folder on the disk for one test, empty.
fn folder(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the old folder is removed");
    }
    fs::create_dir_all(folder.join("textures")).expect("the folder is made");
    folder
}

fn reason_of(app: &App, name: &str) -> String {
    let state = image_state(app, name);
    state.error().unwrap_or("not failed").to_owned()
}

/// Criteria 1, 4 and 5: every asset comes from the pack, also the picture that the model
/// names as a file of its own. The asset root has files of the same names with other
/// content, and a file for a name that the pack does not have: none of them is read.
#[test]
fn req_asset_013_every_asset_is_read_from_the_pack_and_no_file_of_the_root() {
    let root = folder("no_file_of_the_root");
    fs::write(root.join(STONE), b"not a picture").expect("a file");
    fs::write(root.join(WOOD), b"not a picture").expect("a file");
    fs::write(root.join(MISSING), png()).expect("a file");
    let (pack, index) = good_pack();
    let mut app = Game::new()
        .resource(AssetRoot::new(&root))
        .asset_pack_bytes(pack, index)
        .into_app();
    let world = app.world_mut();
    world.spawn(Mesh::asset(MODEL));
    world.spawn(textured(STONE, Some(MISSING)));
    world.spawn(sky(DAY));

    settle(&mut app);

    let models = app.world().resource::<Assets<GltfScene>>();
    let model = handle::<GltfScene>(&app, MODEL);
    assert_eq!(models.get(&model).map(|scene| scene.meshes.len()), Some(1));
    let images = app.world().resource::<Assets<EncodedImage>>();
    let size = |name: &str| {
        let image = images.get(&handle::<EncodedImage>(&app, name));
        image.map(|image| (image.width(), image.height()))
    };
    assert_eq!(size(STONE), Some((4, 2)));
    assert_eq!(size(WOOD), Some((4, 2)));
    let skies = app.world().resource::<Assets<HdrImage>>();
    assert_eq!(skies.load_state(&handle(&app, DAY)), LoadState::Loaded);

    // The file is there under the root, and it is not read in place of the pack.
    let reason = reason_of(&app, MISSING);
    assert!(
        reason.contains("has no asset 'textures/missing.png'"),
        "{reason}"
    );
    assert!(reason.contains("a pack in memory"), "{reason}");
    fs::remove_dir_all(root).expect("the folder is removed");
}

#[derive(Default)]
struct Heard(Vec<String>);
resource!(Heard);

fn listen(
    mut heard: ResMut<Heard>,
    mut loaded: EventReader<AssetLoaded>,
    mut failed: EventReader<AssetFailed>,
) {
    let name = |name: &Option<vibe_engine::assets::AssetPath>| {
        name.as_ref()
            .map_or("no name", |name| name.as_str())
            .to_owned()
    };
    for event in loaded.read() {
        heard.0.push(format!("loaded {}", name(&event.name)));
    }
    for event in failed.read() {
        heard.0.push(format!("failed {}", name(&event.name)));
    }
}

/// Criterion 3: the states, the events and the marks on entities are those of files
/// (REQ-ASSET-005 to 008). A failed asset is asked for once.
#[test]
fn req_asset_013_states_events_and_marks_are_those_of_files() {
    let mut app = app_with(good_pack());
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Collect, listen);
    let good = app.world_mut().spawn(textured(WOOD, None));
    let bad = app.world_mut().spawn(textured(WOOD, Some(MISSING)));
    app.update();
    let waited = has::<WaitingForAssets>(&app, good) || image_state(&app, WOOD).is_loaded();

    settle(&mut app);
    app.world_mut().spawn(textured(STONE, Some(MISSING)));
    settle(&mut app);
    app.update();

    assert!(waited);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    assert!(!has::<WaitingForAssets>(&app, good));
    assert!(!has::<FailedAssets>(&app, good));
    assert!(has::<FailedAssets>(&app, bad));
    assert!(!has::<WaitingForAssets>(&app, bad));
    let mut heard = app.world().resource::<Heard>().0.clone();
    heard.sort();
    let events = [
        "failed textures/missing.png",
        "loaded textures/stone.png",
        "loaded textures/wood.png",
    ];
    assert_eq!(heard, events);
}

/// Criterion 6: reading from the pack is within the budget, as reading a file is
/// (REQ-ASSET-009). With a budget of zero, a frame takes one finished asset.
#[test]
fn req_asset_013_a_budget_of_zero_takes_one_asset_in_each_frame() {
    let files = Files::default();
    let names: Vec<String> = (0..5)
        .map(|index| format!("textures/{index}.png"))
        .collect();
    for name in &names {
        files.write(name, png());
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (pack, index) = pack_of(&files, &names);
    let mut app = Game::new()
        .asset_pack_bytes(pack, index)
        .resource(AssetBudget(Duration::ZERO))
        .into_app();
    for name in &names {
        app.world_mut().spawn(textured(name, None));
    }
    let loaded = |app: &App| app.world().resource::<Assets<EncodedImage>>().len();

    // The threads can finish a picture before the first frame takes what is finished.
    app.update();
    let first = loaded(&app);
    assert!(first <= 1);

    wait_for_finished(&mut app, 5 - first);
    for frame in first + 1..=5 {
        app.update();
        assert_eq!(loaded(&app), frame);
    }
    assert!(app.world().resource::<AssetQueue>().is_idle());
}

/// A gate in front of a reader: a read waits while the gate is closed, but not longer than
/// ten seconds, so that a read on the main thread makes the test fail and not hang.
#[derive(Clone, Default)]
struct Gate {
    closed: Arc<(Mutex<bool>, Condvar)>,
    /// The threads that read, one entry for each read.
    readers: Arc<Mutex<Vec<ThreadId>>>,
}

impl Gate {
    fn set(&self, closed: bool) {
        let (lock, changed) = &*self.closed;
        *lock.lock().expect("the gate") = closed;
        changed.notify_all();
    }

    /// `reader` behind this gate.
    fn in_front_of(&self, reader: AssetReader) -> AssetReader {
        let gate = self.clone();
        AssetReader::new(move |file| {
            gate.readers
                .lock()
                .expect("the readers")
                .push(thread::current().id());
            let (lock, opened) = &*gate.closed;
            let closed = lock.lock().expect("the gate");
            let wait = Duration::from_secs(10);
            drop(opened.wait_timeout_while(closed, wait, |closed| *closed));
            reader.read(file)
        })
    }

    fn readers(&self) -> Vec<ThreadId> {
        self.readers.lock().expect("the readers").clone()
    }
}

/// Criterion 6: reading from the pack runs off the main thread, as reading a file does
/// (REQ-ASSET-009). The reader of the pack that the game made is put behind a gate: while
/// it has not returned, frames go on, and the asset is loading.
#[test]
fn req_asset_013_frames_go_on_while_the_pack_is_read() {
    let mut app = app_with(good_pack());
    let gate = Gate::default();
    gate.set(true);
    let of_the_pack = app.world().resource::<AssetReader>().clone();
    app.insert_resource(gate.in_front_of(of_the_pack));
    let entity = app.world_mut().spawn(textured(WOOD, None));

    for _ in 0..5 {
        app.update();
        assert_eq!(image_state(&app, WOOD), LoadState::Loading);
        assert!(has::<WaitingForAssets>(&app, entity));
    }
    assert_eq!(app.world().resource::<AssetQueue>().reading(), 1);

    gate.set(false);
    settle(&mut app);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    assert!(!has::<WaitingForAssets>(&app, entity));
    let readers = gate.readers();
    // The picture, and the settings beside it, which the pack does not have.
    assert_eq!(readers.len(), 2);
    assert!(
        !readers.contains(&thread::current().id()),
        "the pack was read on the main thread"
    );
}

/// Criterion 7: the pack is given as two files, with the same result as from memory.
#[test]
fn req_asset_013_the_pack_is_given_as_files() {
    let out = folder("pack_as_files");
    let (pack, index) = good_pack();
    let (pack_file, index_file) = (out.join("game.vpack"), out.join("game.vidx"));
    fs::write(&pack_file, pack).expect("the pack is written");
    fs::write(&index_file, index).expect("the index is written");
    let mut app = Game::new().asset_pack(&pack_file, &index_file).into_app();
    app.world_mut().spawn(Mesh::asset(MODEL));
    app.world_mut().spawn(textured(STONE, Some(MISSING)));

    settle(&mut app);

    assert_eq!(image_state(&app, STONE), LoadState::Loaded);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    let reason = reason_of(&app, MISSING);
    assert!(reason.contains("game.vpack"), "{reason}");
    fs::remove_dir_all(out).expect("the folder is removed");
}

/// Criterion 8: an asset whose bytes were changed in the pack fails, by its hash, and the
/// other assets of the pack are loaded.
#[test]
fn req_asset_013_a_changed_asset_fails_and_the_others_load() {
    let (mut pack, index) = good_pack();
    // The assets are in the order of their names, so the last bytes are those of WOOD.
    let last = pack.len() - 1;
    pack[last] ^= 0xff;
    let mut app = app_with((pack, index));
    app.world_mut().spawn(textured(STONE, Some(WOOD)));

    settle(&mut app);

    assert_eq!(image_state(&app, STONE), LoadState::Loaded);
    let reason = reason_of(&app, WOOD);
    assert!(
        reason.contains("'textures/wood.png'") && reason.contains("is damaged"),
        "{reason}"
    );
}

/// Criterion 8: a pack that is cut short gives failed assets, not wrong data.
#[test]
fn req_asset_013_a_pack_that_is_cut_short_fails_the_asset() {
    let (mut pack, index) = good_pack();
    pack.truncate(pack.len() - 20);
    let mut app = app_with((pack, index));
    app.world_mut().spawn(textured(STONE, Some(WOOD)));

    settle(&mut app);

    assert_eq!(image_state(&app, STONE), LoadState::Loaded);
    assert!(reason_of(&app, WOOD).contains("is damaged"));
}

/// A pack that cannot be opened: here its index is of another build. Every asset fails
/// with a reason that names the pack, and no file is read in its place.
#[test]
fn req_asset_013_a_pack_that_cannot_be_opened_fails_every_asset() {
    let root = folder("pack_not_opened");
    fs::write(root.join(STONE), png()).expect("a file");
    let (pack, _) = good_pack();
    let (_, other_index) = pack_of(&Files::good(), &[WOOD]);
    let mut app = Game::new()
        .resource(AssetRoot::new(&root))
        .asset_pack_bytes(pack, other_index)
        .into_app();
    app.world_mut().spawn(textured(STONE, None));

    settle(&mut app);

    let reason = reason_of(&app, STONE);
    assert!(
        reason.contains("the asset pack 'a pack in memory' cannot be read"),
        "{reason}"
    );
    fs::remove_dir_all(root).expect("the folder is removed");
}
