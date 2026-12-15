//! The 2D mode of the viewport (REQ-EDITOR-148): the menu item that switches it, the camera
//! that moves and zooms in the plane, the sprites that a click selects by their rectangles,
//! and the gizmo of the plane. Nothing here draws the scene.

use std::f32::consts::FRAC_PI_2;

use vibe_editor::session::{VIEW_2D, VIEW_KEY};
use vibe_editor::viewport::OrbitCamera;
use vibe_renderer::{Camera, PictureRect, Projection, Sprite};
use vibe_scene::SceneDocument;

use super::*;

/// A sprite of 2 by 1 units around its entity, without a picture: a part of 4 by 2 pixels,
/// 2 pixels to a unit.
fn card() -> Sprite {
    Sprite::default()
        .with_rect(PictureRect::new(0, 0, 4, 2))
        .with_pixels_per_unit(2.0)
}

/// A shell with a scene of `sprites`, each a name, a transform and a sprite, in the 2D mode.
fn shell_2d(dir: &TempDir, sprites: &[(&str, Transform, Sprite)]) -> Shell {
    let mut session = session(dir, &[]);
    let document = session.active_document_mut().expect("a scene is open");
    for (name, transform, sprite) in sprites {
        let mut entity = document.spawn_empty(*name).into_entity();
        entity.transform = *transform;
        let data = vibe_scene::ComponentData::from_value(sprite).expect("a sprite");
        entity.components.insert("Sprite".to_string(), data);
        document.add_entity(entity);
    }
    assert!(session.set_2d(true));
    session.gizmo_mode = GizmoMode::Select;
    harness(session)
}

fn camera(harness: &Shell) -> OrbitCamera {
    harness.state().session.camera.clone()
}

/// Drags with `button` from `from` to `to` with `modifiers` held, in steps.
fn drag_with(
    harness: &mut Shell,
    button: egui::PointerButton,
    (from, to): (egui::Pos2, egui::Pos2),
    modifiers: egui::Modifiers,
) {
    harness.event(egui::Event::ModifiersChanged(modifiers));
    harness.hover_at(from);
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers,
    };
    harness.event(press(from, true));
    harness.run();
    for step in [0.25, 0.5, 0.75, 1.0] {
        harness.hover_at(from.lerp(to, step));
        harness.run();
    }
    harness.event(press(to, false));
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run();
}

/// One line of the wheel at `pos`.
fn wheel_at(harness: &mut Shell, pos: egui::Pos2, lines: f32) {
    harness.hover_at(pos);
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, lines),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    for _ in 0..10 {
        harness.step();
    }
}

fn looks_along_minus_z(camera: &OrbitCamera) -> bool {
    camera.forward().abs_diff_eq(Vec3::NEG_Z, 1e-5) && camera.right().abs_diff_eq(Vec3::X, 1e-5)
}

/// Chooses `item` in the menu of the projection.
fn choose(harness: &mut Shell, item: &str) {
    click_button(harness, "Projection");
    click_button(harness, item);
}

/// Criteria 1 and 3: the menu of the projection switches, the scene keeps the mode, and the
/// camera of the 3D mode comes back as it was.
#[test]
fn req_editor_148_the_projection_menu_switches_and_keeps_the_3d_camera() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, &[]));
    harness.state_mut().session.camera.orbit(25.0, 15.0, 0.01);
    harness.run();
    let three_d = camera(&harness);

    choose(&mut harness, "2D");
    let session = &harness.state().session;
    assert!(session.is_2d());
    let document = session.active_document().expect("a scene");
    assert_eq!(document.metadata[VIEW_KEY], VIEW_2D);
    assert!(looks_along_minus_z(&session.camera) && session.camera.orthographic);
    for gone in ["Camera speed", "Switch perspective and orthographic"] {
        assert!(harness.query_by_label(gone).is_none(), "{gone} in 2D");
    }

    let centre = harness.state().viewport.rect.center();
    let to = centre + egui::vec2(60.0, 0.0);
    drag_with(
        &mut harness,
        egui::PointerButton::Middle,
        (centre, to),
        egui::Modifiers::NONE,
    );
    let two_d = camera(&harness);
    choose(&mut harness, "Perspective");
    let back = camera(&harness);
    assert!(!harness.state().session.is_2d());
    assert_eq!(
        (back.target, back.rotation(), back.distance),
        (three_d.target, three_d.rotation(), three_d.distance)
    );
    assert!(harness.query_by_label("Camera speed").is_some());
    choose(&mut harness, "2D");
    assert_eq!(
        camera(&harness).target,
        two_d.target,
        "the 2D camera stays too"
    );
    // A view along an axis is a view of the 3D mode.
    choose(&mut harness, "Top");
    assert!(!harness.state().session.is_2d());
    assert_eq!(
        camera(&harness).axis_view(),
        Some(vibe_editor::viewport::AxisView::Top)
    );
}

/// Criterion 2: the camera pans in the plane and never turns.
#[test]
fn req_editor_148_drags_pan_in_the_plane() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_2d(&dir, &[]);
    let point = Vec3::new(1.0, 1.0, 0.0);
    let moves = [
        (egui::PointerButton::Middle, egui::Modifiers::NONE),
        (egui::PointerButton::Secondary, egui::Modifiers::NONE),
        (egui::PointerButton::Primary, egui::Modifiers::ALT),
    ];
    for (button, modifiers) in moves {
        let from = screen(&harness, point);
        let to = from + egui::vec2(-50.0, 30.0);
        drag_with(&mut harness, button, (from, to), modifiers);
        let after = screen(&harness, point);
        assert!(
            after.distance(to) < 1.0,
            "{button:?}: {after:?} is not {to:?}"
        );
        assert!(
            looks_along_minus_z(&camera(&harness)),
            "{button:?} turned it"
        );
    }
}

/// Criterion 2: the wheel zooms around the pointer, and so do Alt and the right button; Home
/// puts the camera back.
#[test]
fn req_editor_148_the_wheel_zooms_around_the_pointer() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_2d(&dir, &[]);
    let pointer = screen(&harness, Vec3::new(1.0, 1.0, 0.0)) + egui::vec2(40.0, -20.0);
    let height = camera(&harness).orthographic_height();
    let under = |harness: &Shell| {
        let rect = harness.state().viewport.rect;
        let view = camera(harness).view(glam::Vec2::new(rect.width(), rect.height()));
        let local = pointer - rect.min;
        view.ray((local.x, local.y)).origin.truncate()
    };
    let before = under(&harness);
    wheel_at(&mut harness, pointer, 2.0);
    assert!(camera(&harness).orthographic_height() < height, "zoomed in");
    assert!(
        under(&harness).distance(before) < 1e-3,
        "the point stays under the pointer"
    );
    assert!(looks_along_minus_z(&camera(&harness)));
    // Alt and the right button zoom: down zooms in.
    let zoomed = camera(&harness).orthographic_height();
    let down = (pointer, pointer + egui::vec2(0.0, 40.0));
    drag_with(
        &mut harness,
        egui::PointerButton::Secondary,
        down,
        egui::Modifiers::ALT,
    );
    assert!(camera(&harness).orthographic_height() < zoomed, "zoomed in");
    assert!(looks_along_minus_z(&camera(&harness)));

    // Home puts the camera of the 2D mode back where it starts.
    harness.hover_at(harness.state().viewport.rect.center());
    harness.key_press(egui::Key::Home);
    harness.run();
    let start = OrbitCamera::two_d_start();
    assert_eq!(
        (camera(&harness).target, camera(&harness).distance),
        (start.target, start.distance)
    );
}

/// Criterion 4: a click selects a sprite anywhere in its rectangle, at the place, turn and
/// scale of its entity, and nothing beside it.
#[test]
fn req_editor_148_a_click_selects_a_sprite_by_its_rectangle() {
    let dir = TempDir::new().expect("temp dir");
    // Turned a quarter and twice as wide: 4 units along Y, 1 along X, standing on its
    // anchor at the middle of its lower edge, which is now at its right.
    let tall = Transform {
        position: Vec3::new(-3.0, 0.0, 0.0),
        rotation: Quat::from_rotation_z(FRAC_PI_2),
        scale: Vec3::new(2.0, 1.0, 1.0),
    };
    let mut harness = shell_2d(
        &dir,
        &[
            ("Card", Transform::IDENTITY, card()),
            ("Tall", tall, card().with_anchor([0.5, 1.0])),
        ],
    );
    let (card, tall) = (id(&harness, "Card"), id(&harness, "Tall"));
    let clicks = [
        (Vec3::new(0.9, 0.45, 0.0), vec![card]),
        (Vec3::new(-0.9, -0.45, 0.0), vec![card]),
        (Vec3::new(1.1, 0.0, 0.0), vec![]),
        (Vec3::new(0.0, 0.55, 0.0), vec![]),
        (Vec3::new(-3.5, 1.9, 0.0), vec![tall]),
        (Vec3::new(-3.9, -1.9, 0.0), vec![tall]),
        (Vec3::new(-2.9, 0.0, 0.0), vec![]),
        (Vec3::new(-3.5, 2.1, 0.0), vec![]),
    ];
    for (point, expected) in clicks {
        harness.state_mut().session.clear_selection();
        click_in_scene(&mut harness, point, egui::Modifiers::NONE);
        assert_eq!(selection(&harness), expected, "a click at {point}");
    }
}

/// Criterion 4: where sprites overlap, the one drawn in front is selected: the nearer, and of
/// two at the same depth the later.
#[test]
fn req_editor_148_where_sprites_overlap_the_one_in_front_is_selected() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_2d(
        &dir,
        &[
            ("Front", Transform::from_xyz(0.0, 0.0, 1.0), card()),
            ("Back", Transform::IDENTITY, card()),
            ("Later", Transform::from_xyz(0.5, 0.0, 1.0), card()),
        ],
    );
    let ids = ["Front", "Back", "Later"].map(|name| id(&harness, name));
    let clicks = [(-0.8, ids[0]), (0.8, ids[2]), (1.3, ids[2])];
    for (x, expected) in clicks {
        harness.state_mut().session.clear_selection();
        click_in_scene(&mut harness, Vec3::new(x, 0.0, 0.0), egui::Modifiers::NONE);
        assert_eq!(selection(&harness), [expected], "a click at x = {x}");
    }
}

/// Criterion 4: the rectangle of a sprite that shows all of its picture has the size of the
/// picture, also where the picture is transparent.
#[test]
fn req_editor_148_the_whole_picture_counts_also_where_it_is_transparent() {
    let dir = TempDir::new().expect("temp dir");
    // 20 by 10 pixels, transparent but for its left half.
    let file = dir.path().join("half.png");
    let picture = image::RgbaImage::from_fn(20, 10, |x, _| {
        image::Rgba([255, 0, 0, if x < 10 { 255 } else { 0 }])
    });
    picture.save(&file).expect("a picture");
    let sprite = Sprite::new(file.to_string_lossy()).with_pixels_per_unit(10.0);
    let mut harness = shell_2d(&dir, &[("Half", Transform::IDENTITY, sprite)]);
    let half = id(&harness, "Half");
    click_in_scene(
        &mut harness,
        Vec3::new(0.9, 0.4, 0.0),
        egui::Modifiers::NONE,
    );
    assert_eq!(selection(&harness), [half], "the transparent half counts");
    harness.state_mut().session.clear_selection();
    click_in_scene(
        &mut harness,
        Vec3::new(1.1, 0.0, 0.0),
        egui::Modifiers::NONE,
    );
    assert!(selection(&harness).is_empty());
}

/// Criterion 5: the square in the middle of the gizmo moves in the plane, and an arrow along
/// its axis; Z stays.
#[test]
fn req_editor_148_the_gizmo_moves_in_the_plane() {
    let dir = TempDir::new().expect("temp dir");
    let at = Transform::from_xyz(0.0, 0.0, 2.0);
    let mut harness = shell_2d(&dir, &[("Card", at, card())]);
    let card_id = id(&harness, "Card");
    harness.state_mut().session.set_selection(vec![card_id]);

    // The square in the middle moves in X and Y.
    click_button(&mut harness, "Move tool");
    drag_in_scene(
        &mut harness,
        Vec3::new(0.0, 0.0, 2.0),
        Vec3::new(1.0, -0.5, 2.0),
    );
    assert_near(
        transform(&harness, "Card").position,
        Vec3::new(1.0, -0.5, 2.0),
        0.02,
    );
    // The arrow of X moves along X only.
    drag_in_scene(
        &mut harness,
        Vec3::new(2.0, -0.5, 2.0),
        Vec3::new(2.5, 0.5, 2.0),
    );
    assert_near(
        transform(&harness, "Card").position,
        Vec3::new(1.5, -0.5, 2.0),
        0.02,
    );
}

/// Criterion 5: the ring turns about Z and the square in the middle scales X and Y.
#[test]
fn req_editor_148_the_gizmo_turns_and_scales_in_the_plane() {
    let dir = TempDir::new().expect("temp dir");
    let centre = Vec3::new(1.5, -0.5, 2.0);
    let at = Transform::from_xyz(centre.x, centre.y, centre.z);
    let mut harness = shell_2d(&dir, &[("Card", at, card())]);
    let card_id = id(&harness, "Card");
    harness.state_mut().session.set_selection(vec![card_id]);

    // The ring turns about Z; where the rings of X and Y would be seen edge on, nothing.
    click_button(&mut harness, "Rotate tool");
    drag_in_scene(
        &mut harness,
        centre + Vec3::new(0.0, 0.6, 0.0),
        centre + Vec3::new(0.6, 0.6, 0.0),
    );
    assert_eq!(
        transform(&harness, "Card").rotation,
        Quat::IDENTITY,
        "no ring of X"
    );
    let radius = 1.2;
    drag_in_scene(
        &mut harness,
        centre + Vec3::X * radius,
        centre + Vec3::Y * radius,
    );
    let (axis, angle) = transform(&harness, "Card").rotation.to_axis_angle();
    assert!(
        axis.abs_diff_eq(Vec3::Z, 1e-3) && (angle - FRAC_PI_2).abs() < 0.05,
        "{axis} {angle}"
    );

    // The square in the middle scales X and Y together: a drag of a handle's length to the
    // right doubles them.
    click_button(&mut harness, "Scale tool");
    let size = 1.5;
    drag_in_scene(&mut harness, centre, centre + Vec3::X * size);
    let scale = transform(&harness, "Card").scale;
    assert_near(scale, Vec3::new(2.0, 2.0, 1.0), 0.03);
    assert_eq!(transform(&harness, "Card").position.z, 2.0);
}

/// Criteria 6 and 7: a scene keeps its mode in its file, and opens in it, over the place of
/// its camera; each tab has its own mode, and a new scene is 3D.
#[test]
fn req_editor_148_a_scene_opens_in_its_mode_and_each_tab_has_its_own() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Level");
    let lens = Camera {
        projection: Projection::Orthographic {
            height: 12.0,
            near: 0.1,
            far: 100.0,
        },
        is_active: true,
    };
    scene
        .spawn("Camera")
        .position_vec(Vec3::new(4.0, 3.0, 10.0))
        .camera(lens)
        .build();
    scene.metadata.insert(VIEW_KEY.to_string(), VIEW_2D.into());
    let file = dir.path().join("level.vscene");
    std::fs::write(&file, serde_json::to_string(&scene).expect("text")).expect("a file");

    let mut harness = harness(session(&dir, &[]));
    let three_d = camera(&harness);
    harness.state_mut().session.open_scene(&file);
    harness.run();
    let opened = camera(&harness);
    assert!(harness.state().session.is_2d() && opened.two_d);
    assert_eq!(opened.target.truncate(), glam::Vec2::new(4.0, 3.0));
    assert!((opened.orthographic_height() - 12.0).abs() < 1e-3);

    // The first tab is 3D, with its camera as it was.
    let first = harness
        .state()
        .session
        .scenes
        .iter()
        .next()
        .expect("a tab")
        .tab_id();
    harness.state_mut().session.activate_scene(first);
    harness.run();
    assert!(!camera(&harness).two_d);
    assert_eq!(camera(&harness).target, three_d.target);

    harness.state_mut().session.new_scene();
    harness.run();
    assert!(!harness.state().session.is_2d() && !camera(&harness).two_d);
}

/// Criterion 8: during Play the mode cannot change.
#[test]
fn req_editor_148_the_mode_does_not_change_during_play() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_2d(&dir, &[]);
    assert!(harness.state_mut().session.play());
    harness.run();
    click_button(&mut harness, "Projection");
    assert!(is_disabled(&harness, "2D") && is_disabled(&harness, "Perspective"));
    assert!(!harness.state_mut().session.set_2d(false));
    assert!(harness.state().session.is_2d());
}

/// Criterion 2: Focus centres the selection in the plane and keeps the camera on it.
#[test]
fn req_editor_148_focus_shows_the_rectangle_of_a_sprite_in_the_plane() {
    let dir = TempDir::new().expect("temp dir");
    let big = Sprite::default()
        .with_rect(PictureRect::new(0, 0, 8, 4))
        .with_pixels_per_unit(1.0);
    let at = Transform::from_xyz(10.0, 5.0, 3.0);
    let mut harness = shell_2d(&dir, &[("Big", at, big)]);
    let big = id(&harness, "Big");
    harness.state_mut().session.set_selection(vec![big]);
    harness.hover_at(harness.state().viewport.rect.center());
    harness.key_press(egui::Key::F);
    harness.run();
    let camera = camera(&harness);
    assert_eq!(camera.target, Vec3::new(10.0, 5.0, 0.0));
    assert!(looks_along_minus_z(&camera));
    let rect = harness.state().viewport.rect;
    let height = camera.orthographic_height();
    let width = height * rect.width() / rect.height();
    assert!(
        height > 4.0 && width > 8.0,
        "{width} by {height} shows 8 by 4"
    );
}

/// Criterion 2: a model dropped from the Assets pane lands on the plane Z = 0 under the
/// pointer, also with the camera far from it.
#[test]
fn req_editor_148_a_dropped_model_lands_on_the_plane() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = super::drop::project_session(&dir);
    assert!(session.set_2d(true));
    session.camera.distance = 150.0;
    let mut harness = harness(session);
    let target = Vec3::new(30.0, -20.0, 0.0);
    let from = super::drop::tile_centre(&harness, "robot.glb");
    let to = screen(&harness, target);
    drag(&mut harness, from, to);
    assert_near(transform(&harness, "robot").position, target, 0.3);
}

/// Criterion 1: in a narrow pane the View menu switches too, and has no camera speed in 2D.
#[test]
fn req_editor_148_the_view_menu_of_a_narrow_pane_switches() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, &[]));
    harness.set_size(egui::vec2(900.0, 700.0));
    harness.run();
    click_button(&mut harness, "View");
    assert!(harness.query_by_label("Camera speed").is_some());
    harness.get_by_label("2D").click();
    harness.run();
    assert!(harness.state().session.is_2d());
    assert!(
        harness.query_by_label("Camera speed").is_none(),
        "no speed in 2D"
    );
}

/// Criterion 1: the item 2D is shown as chosen in the 2D mode.
#[test]
fn req_editor_148_the_menu_shows_the_2d_mode_as_chosen() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_2d(&dir, &[]);
    click_button(&mut harness, "Projection");
    assert!(is_shown_selected(&harness, "2D"));
    assert!(!is_shown_selected(&harness, "Perspective"));
}
