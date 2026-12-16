//! Play shows the game in the Viewport: the editor starts the game with its channel, shows
//! the game's frames, sends the input to the game while it has the input and takes it back
//! (REQ-EDITOR-250 to REQ-EDITOR-253, ADR-0076, ADR-0103).
//!
//! The games are this test program, started again with one of the tests `program_*` below.
//! They speak the channel as a game made with `Game` does, but make their frames on the CPU,
//! and write each report of input that they get into `inputs.txt` in the project, and each
//! edit of the scene into `edits.txt` (`live_edits.rs`).

use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, NoticeLevel, PlayState};
use vibe_editor::shell::EditorShell;
use vibe_engine::editor_channel::{
    FrameSet, FrameStore, FrameView, Link, Placed, Received, ToEditor, ToGame,
};
use vibe_engine::{EDITOR_CHANNEL, START_SCENE};

use super::{
    editing, has, root_of, session_playing_with, step_until, wait_until, write_types_if_asked,
    PATIENCE,
};
use crate::support::harness_of;

/// The colour of the frames of the games.
const COLOUR: [u8; 4] = [200, 40, 30, 255];

/// The file into which the games write the input, in their working folder: the project.
const INPUTS: &str = "inputs.txt";

/// The file into which the games write each edit of the scene, as a line of JSON.
pub(super) const EDITS: &str = "edits.txt";

/// The file into which the games write the render settings that they get, each as a line of
/// JSON.
pub(super) const RENDER_CHOICES: &str = "render_choices.txt";

/// How far the games draw each entity from where the scene has it, as physics would have
/// moved it.
pub(super) const GAME_SHIFT: glam::Vec3 = glam::Vec3::new(2.0, 0.0, 0.0);

/// Where the camera of the games is: above and in front of the origin, looking at it.
pub(super) const GAME_CAMERA: glam::Vec3 = glam::Vec3::new(0.0, 5.0, 10.0);

/// What the games know of their world: where they draw the entities of the scene of Play, by
/// their ids, and which of them the editor watches.
#[derive(Default)]
struct World {
    places: Vec<(uuid::Uuid, glam::Mat4)>,
    watched: Vec<uuid::Uuid>,
}

impl World {
    /// The entities of the scene of Play, each drawn [`GAME_SHIFT`] from its place.
    fn of_scene() -> Self {
        let scene = std::env::var_os(START_SCENE).map(vibe_scene::SceneDocument::load);
        let Some(Ok(scene)) = scene else {
            return Self::default();
        };
        let shift = glam::Mat4::from_translation(GAME_SHIFT);
        let places = scene.entities.iter();
        let places = places.map(|entity| (entity.id, shift * entity.transform.to_matrix()));
        Self {
            places: places.collect(),
            watched: Vec::new(),
        }
    }

    /// Watches the entities of `ToGame::Watch`, and answers `ToGame::AskPlaces`.
    fn follow(&mut self, link: &mut Link<ToEditor, ToGame>, message: ToGame) {
        match message {
            ToGame::Watch(ids) => self.watched = ids,
            ToGame::AskPlaces => {
                let places = ToEditor::Places(self.places.clone());
                link.send(&places).expect("sent");
            }
            _ => {}
        }
    }

    /// What the games say of a frame of `width` by `height` pixels.
    fn view(&self, width: u32, height: u32) -> FrameView {
        let camera = vibe_renderer::Camera::perspective(60.0, 0.1, 100.0);
        let look =
            glam::camera::rh::view::look_at_mat4(GAME_CAMERA, glam::Vec3::ZERO, glam::Vec3::Y);
        let place = look.inverse();
        let size = glam::Vec2::new(width as f32, height as f32);
        let places = self
            .places
            .iter()
            .filter(|(id, _)| self.watched.contains(id));
        let places = places.map(|&(id, place)| Placed {
            id,
            place,
            parent: glam::Mat4::IDENTITY,
        });
        FrameView {
            camera: Some(vibe_renderer::CameraView::new(&camera, place, size)),
            places: places.collect(),
        }
    }
}

/// The file into which the games write the scene of each restart, as a line of JSON.
pub(super) const RESTARTS: &str = "restarts.txt";

/// The file into which the games write the name of each file that changed, as a line.
pub(super) const CHANGED: &str = "changed.txt";

// The programs of the game. Run as tests of their own, they do nothing.

/// Plays for the Viewport until the editor closes the channel.
#[test]
fn program_for_the_viewport() {
    if write_types_if_asked() {
        return;
    }
    if let Some(mut link) = connect() {
        play(&mut link, false);
    }
}

/// Plays for the Viewport, and crashes after its first frame.
#[test]
fn program_that_crashes_in_the_viewport() {
    if write_types_if_asked() {
        return;
    }
    if let Some(mut link) = connect() {
        play(&mut link, true);
    }
}

/// The game's end of the channel, when the editor started it with one.
fn connect() -> Option<Link<ToEditor, ToGame>> {
    let variable = std::env::var(EDITOR_CHANNEL).ok()?;
    Some(Link::connect(&variable).expect("the game reaches the editor"))
}

/// Answers the editor as a game does: frames of [`COLOUR`] at each size, a new frame each
/// time the last was taken; each report of input on a line of [`INPUTS`], each edit on a line
/// of [`EDITS`], the render settings on a line of [`RENDER_CHOICES`], and the scene of each
/// restart on a line of [`RESTARTS`], and the name of each file that changed on a line of
/// [`CHANGED`].
fn play(link: &mut Link<ToEditor, ToGame>, crash: bool) {
    let mut records = Records::create();
    let mut frames = None;
    let mut world = World::of_scene();
    loop {
        let message = match link.receive(PATIENCE) {
            Received::Message(message) => message,
            Received::Nothing | Received::Closed => return,
        };
        match message {
            ToGame::Size { width, height, .. } => {
                let set = frames
                    .as_ref()
                    .map_or(1, |(set, _): &(FrameSet, _)| set.set + 1);
                let made = make_frames(set, width, height);
                link.send(&ToEditor::Frames(made.0.clone())).expect("sent");
                frames = Some(made);
                hand_over(link, (frames.as_ref(), &world), 0);
                if crash {
                    eprintln!("error: the game broke in the Viewport");
                    std::process::exit(3);
                }
            }
            // A frame that the editor holds without a GPU to read it (`game_tools.rs`) is
            // followed by the next as one that it returns.
            ToGame::Taken { slot, .. } | ToGame::Shown { slot, .. } => {
                hand_over(link, (frames.as_ref(), &world), 1 - slot);
            }
            ToGame::Watch(_) | ToGame::AskPlaces => world.follow(link, message),
            // Its frames are in a file, which the editor copies and returns at once.
            ToGame::Stores(_) | ToGame::Refused { .. } => {}
            other => records.write(other),
        }
    }
}

/// The files into which the games write what the editor sends them, for the tests to read.
struct Records {
    inputs: std::fs::File,
    edits: std::fs::File,
    choices: std::fs::File,
    restarts: std::fs::File,
    changed: std::fs::File,
}

impl Records {
    /// Makes the files, empty.
    fn create() -> Self {
        let file = |name: &str| std::fs::File::create(name).expect("a file of the records");
        Self {
            inputs: file(INPUTS),
            edits: file(EDITS),
            choices: file(RENDER_CHOICES),
            restarts: file(RESTARTS),
            changed: file(CHANGED),
        }
    }

    /// Writes `message` into its file, as a line: the input as the game reads it, the rest
    /// as JSON or the path that changed.
    fn write(&mut self, message: ToGame) {
        match message {
            ToGame::Input(report) => writeln!(self.inputs, "{report:?}"),
            ToGame::RenderChoices(got) => writeln!(self.choices, "{}", to_line(&got)),
            ToGame::Edit(edit) => writeln!(self.edits, "{}", to_line(&edit)),
            ToGame::AssetChanged { path } => writeln!(self.changed, "{path}"),
            ToGame::Restart(scene) => writeln!(self.restarts, "{}", to_line(&scene)),
            _ => Ok(()),
        }
        .expect("written");
    }
}

/// `value` as one line of JSON.
fn to_line(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).expect("written as JSON")
}

/// A file of two frames of [`COLOUR`] at the size, as `FrameStore::File` describes it.
fn make_frames(set: u32, width: u32, height: u32) -> (FrameSet, PathBuf) {
    let row_bytes = (width * 4).next_multiple_of(256);
    let name = format!("vibe-test-frames-{}-{set}.rgba", std::process::id());
    let path = std::env::temp_dir().join(name);
    let mut row = COLOUR.repeat(width as usize);
    row.resize(row_bytes as usize, 0);
    let bytes = row.repeat(height as usize * 2);
    std::fs::write(&path, bytes).expect("the frames are written");
    let frames = FrameSet {
        set,
        width,
        height,
        slots: 2,
        store: FrameStore::File {
            path: path.clone(),
            row_bytes,
        },
    };
    (frames, path)
}

fn hand_over(
    link: &mut Link<ToEditor, ToGame>,
    (frames, world): (Option<&(FrameSet, PathBuf)>, &World),
    slot: u32,
) {
    let Some((frames, _)) = frames else {
        return;
    };
    let frame = ToEditor::Frame {
        set: frames.set,
        slot,
        number: 0,
        view: world.view(frames.width, frames.height),
    };
    link.send(&frame).expect("sent");
}

// The tests.

/// The reports of input that the game got, one on a line.
fn inputs(session: &EditorSession) -> Vec<String> {
    let file = root_of(session).join(INPUTS);
    let text = std::fs::read_to_string(file).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

/// Waits until the game got a report of input that contains `text`.
fn wait_for_input(session: &EditorSession, text: &str) {
    let start = Instant::now();
    while !inputs(session).iter().any(|line| line.contains(text)) {
        assert!(
            start.elapsed() < PATIENCE,
            "no {text:?} in {:?}",
            inputs(session)
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A session that plays `program` in the Viewport, told a size, up to the game's first
/// report of input: the focus.
fn playing(dir: &TempDir, program: &str) -> EditorSession {
    let session = session_playing_with(dir, Some(program));
    play_in_viewport(session)
}

/// Plays the scene of `session` in the Viewport, told a size, up to the game's first report of
/// input: the focus.
pub(super) fn play_in_viewport(mut session: EditorSession) -> EditorSession {
    assert!(session.play());
    wait_until(&mut session, |s, _| s.game_in_viewport());
    session.set_game_view([64, 32], 2.0);
    // The size is told once the game said hello.
    wait_until(&mut session, |s, _| !inputs(s).is_empty());
    session
}

#[test]
fn req_editor_250_play_starts_the_game_for_the_viewport_with_the_channel() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = playing(&dir, "viewport::program_for_the_viewport");
    assert_eq!(session.play_state(), PlayState::Playing);
    assert!(session.game_in_viewport());
    assert!(session.game_has_input(), "Play gives the game the input");
    assert_eq!(inputs(&session), ["Focused(true)"]);
    assert!(session.game_starting(), "until the Viewport shows a frame");

    assert!(session.stop());
    assert!(!session.game_in_viewport());
    assert!(!session.game_running());
}

#[test]
fn req_editor_250_play_in_a_window_starts_the_game_without_the_channel() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_playing_with(&dir, Some("viewport::program_for_the_viewport"));
    session.preferences.play.in_window = true;
    assert!(session.play());
    wait_until(&mut session, |s, n| {
        has(n, NoticeLevel::Info, "Starting the game") || !s.game_running()
    });
    assert!(!session.game_in_viewport());
    // Without the channel the program has nothing to do, and ends.
    wait_until(&mut session, editing);
}

#[test]
fn req_editor_250_a_game_that_crashes_in_the_viewport_ends_play_with_a_message() {
    let dir = TempDir::new().expect("temp dir");
    let mut session =
        session_playing_with(&dir, Some("viewport::program_that_crashes_in_the_viewport"));
    assert!(session.play());
    wait_until(&mut session, |s, _| s.game_in_viewport());
    session.set_game_view([64, 32], 2.0);
    let notices = wait_until(&mut session, editing);
    assert!(
        has(&notices, NoticeLevel::Error, "The game ended with"),
        "{notices:#?}"
    );
    assert!(has(
        &notices,
        NoticeLevel::Error,
        "the game broke in the Viewport"
    ));
    assert!(!session.game_in_viewport());
    assert!(!session.game_running());
}

#[test]
fn req_editor_250_the_viewport_shows_the_frames_of_the_game() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = playing(&dir, "viewport::program_for_the_viewport");
    let (_, _, device, queue) = crate::support::viewport::gpu();
    let mut shown = 0;
    let start = Instant::now();
    let mut texture = None;
    while shown < 3 {
        assert!(start.elapsed() < PATIENCE, "{shown} frames shown");
        session.update_game();
        let frame = session.show_game_frame(|frames, slot| frames.show(&device, &queue, slot));
        if let Some(frame) = frame {
            shown += 1;
            texture = Some(frame);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let texture = texture.expect("a frame");
    assert_eq!((texture.width(), texture.height()), (64, 32));
    assert_eq!(read_pixel(&device, &queue, &texture), COLOUR);
    assert!(session.game_frame_shown());
    assert!(
        !session.game_starting(),
        "the first frame ends the start of Play"
    );
    let notices = session.take_notices();
    let plays = notices
        .iter()
        .any(|n| n.message.starts_with("The game plays in the Viewport"));
    assert!(plays, "{notices:#?}");
    let toast = session.toasts().last().map(|t| t.toast.line.clone());
    assert!(toast.is_some_and(|t| t.starts_with("It plays in the Viewport after")));
    session.stop();
}

/// The first pixel of `texture`.
fn read_pixel(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> [u8; 4] {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout::default(),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the copy is done");
    let bytes = buffer.slice(..).get_mapped_range().expect("mapped");
    [bytes[0], bytes[1], bytes[2], bytes[3]]
}

/// The primary button goes down (`pressed`) or up at `pos`.
fn press_at(harness: &mut crate::support::Shell, pos: egui::Pos2, pressed: bool) {
    harness.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
}

/// The centre of the Viewport pane, as the shell laid it out.
fn viewport_centre(shell: &EditorShell) -> egui::Pos2 {
    shell.viewport.rect.center()
}

#[test]
fn req_editor_251_252_the_input_goes_to_the_game_and_back_with_the_release_keys() {
    let dir = TempDir::new().expect("temp dir");
    let session = playing(&dir, "viewport::program_for_the_viewport");
    let mut harness = harness_of(EditorShell::new(session));
    harness.run();
    assert!(harness.query_by_label("The game has the input").is_some());
    assert!(harness.query_by_label("Shift+F1").is_some());
    // No GPU shows a frame here: Play is still starting (REQ-EDITOR-102).
    assert!(harness.query_all_by_label("Starting the game").count() > 0);

    harness.key_press(egui::Key::W);
    harness.run();
    wait_for_input(&harness.state().session, "Key { key: W, pressed: true }");

    // The release keys: the game is told that it lost the focus.
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F1);
    harness.run();
    assert!(!harness.state().session.game_has_input());
    assert!(harness.query_by_label("The editor has the input").is_some());
    wait_for_input(&harness.state().session, "Focused(false)");
    let before = inputs(&harness.state().session).len();
    harness.key_press(egui::Key::A);
    harness.run();
    std::thread::sleep(Duration::from_millis(200));
    let after = inputs(&harness.state().session);
    assert_eq!(after.len(), before, "no key goes to the game: {after:?}");
    assert!(!after.iter().any(|line| line.contains("F1")), "{after:?}");

    // A click into the Viewport stays with the editor, whose tools work on the game's
    // picture (REQ-EDITOR-273); the release keys give the input to the game again.
    let centre = viewport_centre(harness.state());
    harness.hover_at(centre);
    press_at(&mut harness, centre, true);
    harness.run();
    assert!(!harness.state().session.game_has_input());
    press_at(&mut harness, centre, false);
    harness.run();
    assert!(harness
        .query_by_label("or a click here gives it to the game")
        .is_some());
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F1);
    harness.run();
    assert!(harness.state().session.game_has_input());
    assert!(harness.query_by_label("The game has the input").is_some());
    wait_for_input(&harness.state().session, "Focused(true)");
    press_at(&mut harness, centre, true);
    harness.run();
    wait_for_input(
        &harness.state().session,
        "MouseButton { button: Left, pressed: true }",
    );

    // A click outside the Viewport gives it back; the editor gets the click.
    harness.get_by_label("Hierarchy").click();
    harness.run();
    assert!(!harness.state().session.game_has_input());
    step_until(&mut harness, |shell| shell.session.game_running());
    harness.get_by_label("Stop").click();
    harness.run();
    assert_eq!(harness.state().session.play_state(), PlayState::Editing);
}
