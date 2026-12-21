//! The channel between the editor and a game in its Viewport (REQ-CORE-019, REQ-INPUT-019).

use std::time::{Duration, Instant};

use vibe_core::{KeyCode, MouseButton, WindowReport};

use super::play::{run_with, Player};
use super::*;
use crate::prelude::*;

/// How long a test waits for a message before it fails.
pub(super) const PATIENCE: Duration = Duration::from_secs(60);

/// The two ends of a channel, connected and past the hello.
pub(super) fn connected() -> (Link<ToGame, ToEditor>, Link<ToEditor, ToGame>) {
    let listener = GameListener::open().expect("a port");
    let variable = listener.variable().expect("the address");
    let game = Link::connect(&variable).expect("the game connects");
    let editor = accept(&listener);
    let hello = next(&editor);
    listener.check_hello(&hello).expect("the hello of the game");
    (editor, game)
}

/// The editor's end of the first game that connects to `listener`.
pub(super) fn accept(listener: &GameListener) -> Link<ToGame, ToEditor> {
    let start = Instant::now();
    loop {
        if let Some(link) = listener.accept().expect("the listener works") {
            return link;
        }
        assert!(start.elapsed() < PATIENCE, "no game connected");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The next message that `link` receives.
pub(super) fn next<
    Out: serde::Serialize,
    In: serde::de::DeserializeOwned + Send + std::fmt::Debug + 'static,
>(
    link: &Link<Out, In>,
) -> In {
    match link.receive(PATIENCE) {
        Received::Message(message) => message,
        other => panic!("no message: {other:?}"),
    }
}

#[test]
fn req_core_019_each_message_is_a_line_of_json() {
    let to_game = [
        (
            ToGame::Size {
                width: 1280,
                height: 720,
                scale: 2.0,
            },
            r#"{"Size":{"width":1280,"height":720,"scale":2.0}}"#,
        ),
        (
            ToGame::Input(WindowReport::Key {
                key: KeyCode::W,
                pressed: true,
            }),
            r#"{"Input":{"Key":{"key":"W","pressed":true}}}"#,
        ),
        (
            ToGame::Taken { set: 1, slot: 0 },
            r#"{"Taken":{"set":1,"slot":0}}"#,
        ),
    ];
    for (message, text) in to_game {
        assert_eq!(serde_json::to_string(&message).expect("written"), text);
        assert_eq!(serde_json::from_str::<ToGame>(text).expect("read"), message);
    }
    let frames = ToEditor::Frames(FrameSet {
        set: 1,
        width: 2,
        height: 1,
        slots: 2,
        store: FrameStore::File {
            path: "/tmp/f".into(),
            row_bytes: 256,
        },
    });
    let text = r#"{"Frames":{"set":1,"width":2,"height":1,"slots":2,"store":{"File":{"path":"/tmp/f","row_bytes":256}}}}"#;
    assert_eq!(serde_json::to_string(&frames).expect("written"), text);
    let cursor = ToEditor::Cursor { held: true };
    assert_eq!(
        serde_json::to_string(&cursor).expect("written"),
        r#"{"Cursor":{"held":true}}"#
    );
}

#[test]
fn req_core_019_the_editor_knows_its_game_by_the_key_and_the_version() {
    let (mut editor, game) = connected();
    editor
        .send(&ToGame::Taken { set: 1, slot: 1 })
        .expect("sent");
    assert_eq!(next(&game), ToGame::Taken { set: 1, slot: 1 });

    let listener = GameListener::open().expect("a port");
    let other_key = ToEditor::Hello {
        version: CHANNEL_VERSION,
        key: "another".to_owned(),
    };
    assert!(listener.check_hello(&other_key).is_err());
    let variable = listener.variable().expect("the address");
    let key = variable.split_once(' ').expect("a key").1.to_owned();
    let other_version = ToEditor::Hello {
        version: CHANNEL_VERSION + 1,
        key: key.clone(),
    };
    let refused = listener.check_hello(&other_version).expect_err("refused");
    assert!(refused.contains("version"), "{refused}");
    let previous = ToEditor::Hello {
        version: CHANNEL_VERSION - 1,
        key: key.clone(),
    };
    assert!(listener.check_hello(&previous).is_err());
    let not_hello = ToEditor::Cursor { held: false };
    assert!(listener.check_hello(&not_hello).is_err());
    let hello = ToEditor::Hello {
        version: CHANNEL_VERSION,
        key,
    };
    assert_eq!(listener.check_hello(&hello), Ok(()));
}

#[test]
fn req_core_019_the_game_sees_the_channel_closed_when_the_editor_drops_it() {
    let (editor, game) = connected();
    assert_eq!(game.try_receive(), Received::Nothing);
    drop(editor);
    assert_eq!(game.receive(PATIENCE), Received::Closed);
}

#[test]
fn req_core_019_a_value_that_is_not_an_address_and_a_key_is_refused() {
    for value in ["", "127.0.0.1:1", "not-an-address key"] {
        let refused = Link::connect(value).err().expect("refused");
        assert!(refused.to_string().contains(EDITOR_CHANNEL), "{refused}");
    }
}

/// The input of the editor goes through the gate of the window loop: a key counts only while
/// the editor says that the game has the focus.
#[test]
fn req_input_019_the_keys_of_the_editor_count_only_while_the_game_has_the_focus() {
    let mut app = crate::Game::new().into_app();
    let mut player = Player::default();
    let key = |pressed| {
        ToGame::Input(WindowReport::Key {
            key: KeyCode::W,
            pressed,
        })
    };
    let frame = |app: &mut App, player: &mut Player, message| {
        player.apply(app.world_mut(), message);
        app.update();
        app.world().resource::<Keyboard>().pressed(KeyCode::W)
    };
    assert!(frame(&mut app, &mut player, key(true)), "with the focus");
    assert!(!frame(&mut app, &mut player, key(false)));
    let lost = ToGame::Input(WindowReport::Focused(false));
    assert!(!frame(&mut app, &mut player, lost));
    assert!(
        !frame(&mut app, &mut player, key(true)),
        "without the focus"
    );
    let back = ToGame::Input(WindowReport::Focused(true));
    assert!(!frame(&mut app, &mut player, back));
    assert!(
        frame(&mut app, &mut player, key(true)),
        "with the focus again"
    );
}

#[test]
fn req_input_019_the_pointer_of_the_editor_moves_the_pointer_of_the_game() {
    let mut app = crate::Game::new().into_app();
    let mut player = Player::default();
    for report in [
        WindowReport::PointerMoved { x: 10.0, y: 20.0 },
        WindowReport::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        },
    ] {
        player.apply(app.world_mut(), ToGame::Input(report));
    }
    app.update();
    let mouse = app.world().resource::<Mouse>();
    assert_eq!(mouse.position(), (10.0, 20.0));
    assert!(mouse.pressed(MouseButton::Left));
}

/// A camera that looks at a white cube, which fills the middle of the picture.
pub(super) fn cube_scene() -> SceneDocument {
    let mut doc = SceneDocument::new("cube");
    doc.spawn("Camera")
        .position_vec(Vec3::new(0.0, 0.0, 3.0))
        .looking_at(Vec3::ZERO)
        .camera_perspective(60.0)
        .build();
    let light = DirectionalLight::new(Vec3::new(0.0, -0.5, -1.0).normalize(), Vec3::ONE);
    doc.spawn("Sun")
        .component("DirectionalLight", &light)
        .build();
    let white = Material {
        base_color: Vec4::ONE,
        ..Default::default()
    };
    doc.spawn("Cube").mesh_cube().material(white).build();
    doc
}

/// The editor returns the frame of `slot` of the first set.
fn taken(slot: u32) -> ToGame {
    ToGame::Taken { set: 1, slot }
}

/// The game draws two more frames while the first waits for the editor, and no fourth before
/// the editor returns one. Returns the three slots the editor still holds.
fn three_frames_unshown_at_most(editor: &mut Link<ToGame, ToEditor>, slot: u32) -> Vec<u32> {
    let mut slots = vec![slot];
    for _ in 0..2 {
        let ToEditor::Frame { set: 1, slot, .. } = next(editor) else {
            panic!("another frame of the set");
        };
        assert!(!slots.contains(&slot), "another slot");
        slots.push(slot);
    }
    let quiet = Duration::from_millis(300);
    assert_eq!(editor.receive(quiet), Received::Nothing, "three wait");
    let first = slots.remove(0);
    editor.send(&taken(first)).expect("sent");
    let ToEditor::Frame { set: 1, slot, .. } = next(editor) else {
        panic!("a frame after the editor returned one");
    };
    assert!(!slots.contains(&slot), "the editor still holds slot {slot}");
    slots.push(slot);
    slots
}

/// The editor's end of the test below: asks for frames, checks them and closes the channel.
fn play_as_editor(listener: &GameListener) -> std::path::PathBuf {
    let mut editor = accept(listener);
    listener.check_hello(&next(&editor)).expect("the hello");
    let size = |width, height| ToGame::Size {
        width,
        height,
        scale: 2.0,
    };
    editor.send(&size(64, 48)).expect("sent");
    let ToEditor::Frames(frames) = next(&editor) else {
        panic!("the frames come first");
    };
    assert_eq!((frames.set, frames.width, frames.height), (1, 64, 48));
    let ToEditor::Frame { set: 1, slot, .. } = next(&editor) else {
        panic!("then a frame of the set");
    };
    let mut receiver = FileFrameReceiver::open(&frames).expect("the frames open");
    let pixels = receiver.rgba(slot).expect("the frame is read");
    assert_eq!(pixels.len(), 64 * 48 * 4);
    let middle = &pixels[(24 * 64 + 32) * 4..][..4];
    let corner = &pixels[..4];
    assert_ne!(middle, corner, "the cube is in the middle");

    let slots = three_frames_unshown_at_most(&mut editor, slot);

    // Send the size before returning any slot. Otherwise the game can queue another
    // frame at the old size before it receives the resize.
    editor.send(&size(32, 16)).expect("sent");
    for slot in slots {
        editor.send(&taken(slot)).expect("sent");
    }
    let received = next(&editor);
    let ToEditor::Frames(resized) = received else {
        panic!("the frames of the new size, got {received:?}");
    };
    assert_eq!((resized.set, resized.width, resized.height), (2, 32, 16));
    assert!(matches!(next(&editor), ToEditor::Frame { set: 2, .. }));
    let FrameStore::File { path, .. } = frames.store else {
        panic!("frames in a file, as no others were offered");
    };
    path
}

#[test]
fn req_core_019_the_game_draws_frames_without_a_window_and_the_editor_receives_them() {
    if crate::render::test_gpu::headless(1, 1).is_none() {
        return;
    }
    let folder = tempfile_folder();
    let listener = GameListener::open().expect("a port");
    let variable = listener.variable().expect("the address");
    let editor = std::thread::spawn(move || play_as_editor(&listener));

    let app = crate::Game::new().scene_document(cube_scene()).into_app();
    let link = Link::connect(&variable).expect("the game connects");
    let sender = Box::new(FileFrameSender::new(folder.clone()));
    // Returns when the editor has closed the channel.
    run_with(app, link, sender);

    let first_file = editor.join().expect("the editor's end passed");
    assert!(!first_file.exists(), "the game removes its frames");
    assert_eq!(
        std::fs::read_dir(&folder).map(Iterator::count).ok(),
        Some(0)
    );
    let _ = std::fs::remove_dir(&folder);
}

/// The frames that a game ran, counted where the test can read them after the game ended.
struct FrameCount(std::sync::Arc<std::sync::atomic::AtomicU64>);
vibe_core::resource!(FrameCount);

/// Counts the frames and asks to end in the third.
fn end_in_frame_three(count: Res<FrameCount>, mut end: ResMut<vibe_core::EndRequest>) {
    let frames = count.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    if frames == 3 {
        end.ask();
    }
}

/// A game in the Viewport that asks to end ends after that frame, while the editor keeps the
/// channel open; the editor sees the channel close, as when the program of a game ends.
#[test]
fn req_core_024_a_game_in_the_viewport_that_asks_to_end_ends() {
    let (mut editor, link) = connected();
    let size = ToGame::Size {
        width: 64,
        height: 48,
        scale: 1.0,
    };
    editor.send(&size).expect("sent");
    // The editor waits for the end of the game, and closes the channel only after it waited
    // in vain, so that a game that does not end fails the test.
    let editor = std::thread::spawn(move || editor.receive(PATIENCE) == Received::Closed);

    let count = std::sync::Arc::default();
    let mut app = App::new();
    app.insert_resource(FrameCount(std::sync::Arc::clone(&count)));
    app.add_system(end_in_frame_three);
    run_with(app, link, Box::new(FileFrameSender::default()));

    assert!(editor.join().expect("the editor's end"), "the game ended");
    assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst), 3);
}

/// An empty folder of its own for a test.
pub(super) fn tempfile_folder() -> std::path::PathBuf {
    let name = format!("vibe-frames-test-{}", uuid::Uuid::new_v4().simple());
    let folder = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}
