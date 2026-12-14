//! The projection (REQ-EDITOR-144), the view mode (REQ-EDITOR-145) and the counts of the
//! picture (REQ-EDITOR-146).

use tempfile::TempDir;
use vibe_editor::session::ViewMode;
use vibe_editor::viewport::AxisView;

use super::{assert_same_picture, follow_camera, game_of};
use crate::support::demo;
use crate::support::viewport::{differing, shell_with, Viewport};

/// The viewport and the game go on drawing while the camera changes, as a game does whose
/// camera changes: each settles once, in perspective, and then needs only the pictures of
/// temporal smoothing for each other projection, since the probes keep what they measured.
#[test]
fn req_editor_144_an_orthographic_picture_is_the_one_that_a_game_draws() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = demo::session(&dir);
    session.show_grid = false;
    session.camera.distance = 8.0;
    let mut shell = shell_with(session, demo::scene());
    let mut viewport = Viewport::new();
    let (perspective, pictures) = viewport.settle(&mut shell);
    let mut game = game_of(&shell.session);
    assert_same_picture(&perspective, &game.render(pictures).expect("a picture"));

    shell.session.camera.orthographic = true;
    let (orthographic, pictures) = viewport.settle(&mut shell);
    assert!(differing(&perspective, &orthographic) > 500);
    follow_camera(&mut game, &shell.session);
    assert_same_picture(&orthographic, &game.render(pictures).expect("a picture"));

    shell.session.camera.look_along(AxisView::Top);
    let (top, pictures) = viewport.settle(&mut shell);
    follow_camera(&mut game, &shell.session);
    assert_same_picture(&top, &game.render(pictures).expect("a picture"));
}

#[test]
fn req_editor_145_a_view_mode_draws_its_view_and_lit_draws_the_scene_again() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = demo::session(&dir);
    session.show_grid = false;
    let mut shell = shell_with(session, demo::scene());
    let mut viewport = Viewport::new();
    let (lit, _) = viewport.settle(&mut shell);

    for mode in [ViewMode::Depth, ViewMode::Overdraw] {
        shell.session.view_mode = mode;
        let (view, _) = viewport.settle(&mut shell);
        assert!(differing(&lit, &view) > 5000, "{mode:?}");
    }
    shell.session.view_mode = ViewMode::Lit;
    let (again, _) = viewport.settle(&mut shell);
    assert_same_picture(&again, &lit);
}

#[test]
fn req_editor_146_the_counts_are_those_of_the_last_picture() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = demo::session(&dir);
    session.show_grid = false;
    let mut shell = shell_with(session, demo::scene());
    let mut viewport = Viewport::new();
    viewport.render(&mut shell);
    let stats = shell.viewport.stats.clone();
    assert!(stats.draw_calls > 0 && stats.triangles > 0, "{stats:?}");
    assert!(stats.adapter.contains(" · "), "{}", stats.adapter);

    let document = shell.session.active_document_mut().expect("a scene");
    document.entities.retain(|entity| entity.name != "Panel");
    viewport.render(&mut shell);
    assert!(shell.viewport.stats.triangles < stats.triangles);
}
