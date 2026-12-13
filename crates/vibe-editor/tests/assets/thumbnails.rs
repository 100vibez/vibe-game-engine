//! REQ-EDITOR-019, criteria 2 and 4: how the pictures of images are made, kept and read
//! again.
//!
//! The pane offers three things to watch: the project's cache folder, in which the
//! background thread writes each picture it makes; the frames, which the test runs one by one;
//! and the textures that egui holds, whose names end with the file's name and whose size is
//! that of the picture.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_fonts, EditorShell};

use super::{
    harness_for, session, toolbar_button, tree_row, wait_for_thumbnail, write_image, Shell, SIZE,
    THUMBNAIL_TIMEOUT,
};

/// How long a test waits to see that nothing more is written.
const WATCH: Duration = Duration::from_millis(500);
/// The size of the picture of an image of 32 by 32 pixels.
const PICTURE: [usize; 2] = [128, 128];

fn cache_dir(content: &Path) -> PathBuf {
    let root = content.parent().expect("project root");
    root.join(".vibe").join("Cache").join("thumbnails")
}

/// The files in the project's cache folder of thumbnails.
fn cached_files(content: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(cache_dir(content)) else {
        return Vec::new();
    };
    entries.map(|entry| entry.expect("entry").path()).collect()
}

/// Waits, without running a frame, until `done` holds, or fails after a while.
fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < THUMBNAIL_TIMEOUT, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A shell on `session` that has drawn its first frame only.
fn first_frame(session: EditorSession) -> Shell {
    Harness::builder()
        .with_size(SIZE)
        .with_step_dt(0.25)
        .with_context_setup(install_fonts)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        )
}

/// A new session with the project of `content` open, as at a new start of the editor.
fn reopen(dir: &TempDir, content: &Path) -> EditorSession {
    let preferences = dir.path().join("config").join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences);
    let root = content.parent().expect("project root");
    session.open_project(root).expect("project opens");
    session
}

/// A shell on `session` that shows the Textures folder, with the picture of brick.png.
fn showing_brick(session: EditorSession) -> Shell {
    let mut harness = harness_for(session, 0.25);
    tree_row(&harness, "Textures").click();
    harness.run();
    wait_for_thumbnail(&mut harness, "brick.png");
    harness
}

/// The sizes of the textures that egui holds for the picture of `file`.
fn picture_sizes(harness: &Shell, file: &str) -> Vec<[usize; 2]> {
    let textures = harness.ctx.tex_manager();
    let textures = textures.read();
    textures
        .allocated()
        .filter(|(_, meta)| meta.name.ends_with(file))
        .map(|(_, meta)| meta.resolution)
        .collect()
}

#[test]
fn req_editor_019_pictures_are_made_on_a_background_thread() {
    let dir = TempDir::new().expect("temp dir");
    let (session, content) = session(&dir);
    // Large enough that decoding and shrinking it takes longer than a frame.
    let large = image::RgbaImage::from_fn(4000, 4000, |x, y| {
        image::Rgba([(x % 256) as u8, (y % 256) as u8, 90, 255])
    });
    large
        .save(content.join("large.png"))
        .expect("image is written");
    let mut harness = first_frame(session);

    // The frame asked for the picture and did not wait for it.
    assert!(cached_files(&content).is_empty(), "made in the frame");
    assert!(harness.query_by_label("Thumbnail of large.png").is_none());
    // No frame runs while the test waits: another thread makes the picture and writes it to
    // the cache folder.
    wait_until("the picture is made", || cached_files(&content).len() == 1);
    wait_for_thumbnail(&mut harness, "large.png");
}

#[test]
fn req_editor_019_a_picture_is_read_from_the_cache_folder_while_the_image_is_unchanged() {
    let dir = TempDir::new().expect("temp dir");
    let (session, content) = session(&dir);
    drop(showing_brick(session));
    let kept = cached_files(&content);
    assert_eq!(kept.len(), 1, "the picture of brick.png is kept: {kept:?}");

    // A kept picture of 2 by 2 pixels: shown, it can only come from the cache folder.
    // The first 24 bytes name the version of the image.
    let mut marker = std::fs::read(&kept[0]).expect("kept picture is read");
    marker.truncate(24);
    marker.extend(2u32.to_le_bytes());
    marker.extend(2u32.to_le_bytes());
    marker.extend([255u8; 16]);
    std::fs::write(&kept[0], marker).expect("kept picture is replaced");
    let harness = showing_brick(reopen(&dir, &content));
    assert_eq!(picture_sizes(&harness, "brick.png"), [[2, 2]]);
    drop(harness);

    // A changed image is made again from the file.
    write_image(&content.join("Textures/brick.png"), [20, 160, 60]);
    let harness = showing_brick(reopen(&dir, &content));
    assert_eq!(picture_sizes(&harness, "brick.png"), [PICTURE]);
}

/// Changes brick.png to an image of another shape, whose time is what `time` makes of that of the
/// kept picture, presses Refresh, and waits for the new picture.
fn refresh_after_a_change(time: impl Fn(SystemTime) -> SystemTime) {
    let dir = TempDir::new().expect("temp dir");
    let (session, content) = session(&dir);
    let mut harness = showing_brick(session);
    let kept = std::fs::metadata(&cached_files(&content)[0]).expect("a picture is kept");

    let path = content.join("Textures/brick.png");
    let wide = image::RgbaImage::from_pixel(64, 16, image::Rgba([200, 30, 30, 255]));
    wide.save(&path).expect("image is written");
    let file = std::fs::File::options().write(true).open(&path);
    file.and_then(|file| file.set_modified(time(kept.modified()?)))
        .expect("the time of the image is set");

    toolbar_button(&harness, "Refresh").click();
    harness.run();
    let start = Instant::now();
    while picture_sizes(&harness, "brick.png") != [[128, 32]] {
        assert!(start.elapsed() < THUMBNAIL_TIMEOUT, "no new picture");
        std::thread::sleep(Duration::from_millis(10));
        harness.run();
    }
}

/// The clock of a file system has steps of some milliseconds, so an image can change at the
/// same time as its picture was kept (#592).
#[test]
fn req_editor_019_an_image_that_changed_in_the_same_moment_is_read_again() {
    refresh_after_a_change(|kept| kept);
}

/// A copy can bring its old time along (#592).
#[test]
fn req_editor_019_an_older_file_in_the_place_of_the_image_is_read_again() {
    refresh_after_a_change(|kept| kept - Duration::from_secs(3600));
}

#[test]
fn req_editor_019_refresh_reads_the_pictures_again_from_the_files() {
    let dir = TempDir::new().expect("temp dir");
    let (session, content) = session(&dir);
    let mut harness = showing_brick(session);
    assert_eq!(picture_sizes(&harness, "brick.png"), [PICTURE]);

    // An image four times as wide as it is high has a picture of 128 by 32 pixels.
    let wide = image::RgbaImage::from_pixel(64, 16, image::Rgba([200, 30, 30, 255]));
    wide.save(content.join("Textures/brick.png"))
        .expect("image is written");
    std::thread::sleep(WATCH);
    harness.run();
    assert_eq!(
        picture_sizes(&harness, "brick.png"),
        [PICTURE],
        "not watched"
    );

    toolbar_button(&harness, "Refresh").click();
    harness.run();
    let start = Instant::now();
    while picture_sizes(&harness, "brick.png") != [[128, 32]] {
        assert!(start.elapsed() < THUMBNAIL_TIMEOUT, "no new picture");
        std::thread::sleep(Duration::from_millis(10));
        harness.run();
    }
}
