//! REQ-EDITOR-286. Exercise the pane through the same inputs as a user.
use super::*;
use egui::{Key, Modifiers};
use vibe_renderer::PointLight;

fn lamps(dir: &TempDir) -> Shell {
    let mut scene = session(dir, &[]);
    let doc = scene.active_document_mut().expect("scene");
    for name in ["Back", "Middle", "Front"] {
        doc.spawn(name)
            .component("PointLight", &PointLight::default())
            .build();
    }
    scene.gizmo_mode = GizmoMode::Select;
    harness(scene)
}

fn press(shell: &mut Shell, key: Key) {
    shell.key_press(key);
    shell.run();
}

#[test]
fn req_editor_286_one_badge_targets_all_three_in_reverse_scene_order() {
    let dir = TempDir::new().expect("dir");
    let mut shell = lamps(&dir);
    assert!(shell.state().viewport.markers.drawn.is_empty());
    let centre = screen(&shell, Vec3::ZERO);
    click_at(&mut shell, centre, Modifiers::NONE);
    assert!(selection(&shell).is_empty());
    shell.get_by_label("Viewport markers (3)");
    press(&mut shell, Key::ArrowDown);
    press(&mut shell, Key::Enter);
    assert_eq!(selection(&shell), [id(&shell, "Middle")]);
}

#[test]
fn req_editor_286_pivot_hides_the_stack_but_f8_skips_locked_rows() {
    let dir = TempDir::new().expect("dir");
    let mut shell = lamps(&dir);
    let front = id(&shell, "Front");
    let back = id(&shell, "Back");
    let s = &mut shell.state_mut().session;
    s.set_locked(front, true);
    s.set_selection(vec![back]);
    s.gizmo_mode = GizmoMode::Translate;
    shell.run();
    assert!(shell.state().viewport.markers.drawn.is_empty());
    press(&mut shell, Key::F8);
    press(&mut shell, Key::ArrowUp);
    press(&mut shell, Key::Space);
    assert_eq!(selection(&shell), [id(&shell, "Middle")]);
}

#[test]
fn req_editor_286_f8_and_window_select_every_lamp_without_hover_or_edit() {
    let dir = TempDir::new().expect("dir");
    let mut shell = lamps(&dir);
    shell
        .state_mut()
        .session
        .scenes
        .active_scene_mut()
        .expect("scene")
        .mark_clean();
    for (down, name) in ["Front", "Middle", "Back"].into_iter().enumerate() {
        let entity = id(&shell, name);
        shell.remove_cursor();
        press(&mut shell, Key::F8);
        for _ in 0..down {
            press(&mut shell, Key::ArrowDown);
        }
        let label = format!("{name} · Lamp");
        let node = shell.get_by_label_contains(&label);
        assert!(node.accesskit_node().is_focused());
        assert!(node.rect().height() >= 24.0);
        press(&mut shell, Key::Space);
        assert_eq!(selection(&shell), [entity]);
        shell.state_mut().session.set_selection(vec![]);
        click_button(&mut shell, "Window");
        click_button(&mut shell, "Viewport markers F8");
        shell.get_by_label_contains(&label).click();
        shell.run();
        assert_eq!(selection(&shell), [entity]);
    }
    assert!(!shell
        .state()
        .session
        .scenes
        .active_scene()
        .expect("scene")
        .is_dirty());
}

#[test]
fn req_editor_286_context_list_leaves_selection_alone_until_confirmation() {
    let dir = TempDir::new().expect("dir");
    let mut shell = lamps(&dir);
    let at = screen(&shell, Vec3::ZERO);
    menu::right_click_at(&mut shell, at);
    assert!(selection(&shell).is_empty());
    assert!(shell.query_by_label("Reset Camera").is_none());
    press(&mut shell, Key::ArrowDown);
    press(&mut shell, Key::Enter);
    assert_eq!(selection(&shell), [id(&shell, "Middle")]);
    shell.get_by_label("Reset Camera");
    click_button(&mut shell, "Duplicate");
    assert_eq!(
        shell
            .state()
            .session
            .active_document()
            .expect("scene")
            .entities
            .len(),
        4
    );
}

#[test]
fn req_editor_286_toggle_cancel_and_stale_target() {
    let dir = TempDir::new().expect("dir");
    let mut shell = lamps(&dir);
    let back = id(&shell, "Back");
    let front = id(&shell, "Front");
    shell.state_mut().session.set_selection(vec![back]);
    press(&mut shell, Key::F8);
    shell.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    shell.run();
    assert_eq!(selection(&shell), [back, front]);
    press(&mut shell, Key::F8);
    press(&mut shell, Key::Escape);
    assert_eq!(selection(&shell), [back, front]);
    shell.state_mut().session.set_selection(vec![back]);
    press(&mut shell, Key::F8);
    shell
        .state_mut()
        .session
        .active_document_mut()
        .expect("scene")
        .remove_entity(front);
    press(&mut shell, Key::Enter);
    assert_eq!(selection(&shell), [back]);
    assert!(shell
        .query_by_label_contains("Viewport markers (")
        .is_none());
}

#[test]
fn req_editor_286_duplicate_children_show_ancestry_and_inherit_lock() {
    let dir = TempDir::new().expect("dir");
    let mut s = session(&dir, &[]);
    let doc = s.active_document_mut().expect("scene");
    let parent = doc.spawn("Group").build();
    for _ in 0..2 {
        doc.spawn("Light")
            .parent(parent)
            .component("PointLight", &PointLight::default())
            .build();
    }
    s.set_locked(parent, true);
    let mut shell = harness(s);
    click_in_scene(&mut shell, Vec3::ZERO, Modifiers::NONE);
    assert!(shell
        .query_by_label_contains("Viewport markers (")
        .is_none());
    press(&mut shell, Key::F8);
    for n in [2, 3] {
        let name = format!("Group / Light · Lamp · #{n} · Not selected · Locked");
        assert!(is_disabled(&shell, &name));
    }
    assert!(shell.get_by_label("Close").accesskit_node().is_focused());
    press(&mut shell, Key::Enter);
    assert!(selection(&shell).is_empty());
}

#[test]
fn req_editor_286_no_depth_budget_on_membership_or_accessible_count() {
    let dir = TempDir::new().expect("dir");
    let mut s = session(&dir, &[]);
    let doc = s.active_document_mut().expect("scene");
    for i in 0..100 {
        doc.spawn(format!("Lamp {i}")).build();
    }
    let mut shell = harness(s);
    shell.get_by_label("100 viewport markers");
    press(&mut shell, Key::F8);
    shell.get_by_label("Viewport markers (100)");
    assert_eq!(
        shell.query_all_by_label_contains(" · Empty · ").count(),
        100
    );
}

#[test]
fn req_editor_286_list_suppresses_navigation_and_closes_for_play() {
    let dir = TempDir::new().expect("dir");
    let mut shell = lamps(&dir);
    let centre = screen(&shell, Vec3::ZERO);
    shell.hover_at(centre);
    press(&mut shell, Key::F8);
    press(&mut shell, Key::W);
    assert_eq!(shell.state().session.gizmo_mode, GizmoMode::Select);
    assert!(shell.state_mut().session.play());
    shell.run();
    press(&mut shell, Key::F8);
    assert!(shell
        .query_by_label_contains("Viewport markers (")
        .is_none());
    assert!(shell.state().viewport.markers.drawn.is_empty());
}

#[test]
fn req_editor_286_four_in_2d_order_zoom_and_pivot() {
    let dir = TempDir::new().expect("dir");
    let mut s = session(&dir, &[]);
    let doc = s.active_document_mut().expect("scene");
    for (name, z) in [("A", 0.0), ("B", 1.0), ("C", 1.0), ("D", -1.0)] {
        doc.spawn(name).position(0.0, 0.0, z).build();
    }
    s.set_2d(true);
    s.gizmo_mode = GizmoMode::Select;
    let mut shell = harness(s);
    for scale in [1.0, 1.5, 2.0] {
        shell.set_pixels_per_point(scale);
        shell.run();
        let badge = shell.get_by_label("4 viewport markers").rect();
        assert_eq!(badge.size(), egui::vec2(36.0, 24.0));
        press(&mut shell, Key::F8);
        for name in ["C", "B", "A", "D"] {
            let label = format!("{name} · Empty");
            let row = shell.get_by_label_contains(&label);
            assert!(row.accesskit_node().is_focused(), "{name}");
            press(&mut shell, Key::ArrowDown);
        }
        press(&mut shell, Key::Escape);
    }
    let entity = id(&shell, "A");
    let s = &mut shell.state_mut().session;
    s.set_selection(vec![entity]);
    s.gizmo_mode = GizmoMode::Translate;
    shell.run();
    assert!(shell.query_by_label("4 viewport markers").is_none());
    press(&mut shell, Key::F8);
    shell.get_by_label("Viewport markers (4)");
    press(&mut shell, Key::Escape);
    let s = &mut shell.state_mut().session;
    s.gizmo_mode = GizmoMode::Select;
    let d = s.active_document_mut().expect("scene");
    d.get_entity_mut(entity).expect("A").transform.position.x = 0.25;
    s.camera.distance = 1.0;
    shell.run();
    shell.get_by_label("3 viewport markers");
    assert_eq!(shell.state().viewport.markers.drawn.len(), 1);
}

#[test]
fn req_editor_286_badge_precedes_geometry_locked_stack_passes_through() {
    for two_d in [false, true] {
        let dir = TempDir::new().expect("dir");
        let mut s = session(&dir, &[]);
        let doc = s.active_document_mut().expect("scene");
        let geometry = if two_d {
            doc.spawn("Card")
                .component("Sprite", &two_d::card())
                .build()
        } else {
            doc.spawn_cube().build()
        };
        let a = doc.spawn("A").build();
        let b = doc.spawn("B").build();
        s.set_2d(two_d);
        s.gizmo_mode = GizmoMode::Select;
        let mut h = harness(s);
        click_in_scene(&mut h, Vec3::ZERO, Modifiers::NONE);
        h.get_by_label("Viewport markers (2)");
        assert!(selection(&h).is_empty());
        press(&mut h, Key::Escape);
        h.state_mut().session.set_locked(a, true);
        h.state_mut().session.set_locked(b, true);
        h.run();
        click_in_scene(&mut h, Vec3::ZERO, Modifiers::NONE);
        assert_eq!(selection(&h), [geometry]);
    }
}

#[test]
fn req_editor_286_outside_press_and_drag_do_not_choose_a_marker() {
    let dir = TempDir::new().expect("dir");
    let mut h = lamps(&dir);
    let entity = id(&h, "Back");
    h.state_mut().session.set_selection(vec![entity]);
    press(&mut h, Key::F8);
    let corner = h.state().viewport.rect.left_bottom() + egui::vec2(8.0, -10.0);
    click_at(&mut h, corner, Modifiers::NONE);
    assert_eq!(selection(&h), [entity]);
    assert!(h.query_by_label_contains("Viewport markers (").is_none());
    let centre = screen(&h, Vec3::ZERO);
    drag(&mut h, corner, centre);
    assert_eq!(selection(&h), [entity]);
    assert!(h.query_by_label_contains("Viewport markers (").is_none());
}

#[test]
fn req_editor_286_badge_count_and_ring_are_inside_the_painted_bounds() {
    let dir = TempDir::new().expect("dir");
    let mut scene = session(&dir, &[]);
    let doc = scene.active_document_mut().expect("scene");
    for i in 0..100 {
        doc.spawn(format!("Item {i}")).build();
    }
    scene.gizmo_mode = GizmoMode::Select;
    scene.set_selection(vec![id_in(&scene, "Item 1")]);
    let mut h = Harness::builder()
        .with_size(SIZE)
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(scene),
        );
    h.run();
    let bounds = h.get_by_label("100 viewport markers").rect();
    let img = h.render().expect("offscreen picture");
    let p = bounds.center();
    let pixel = |x: i32, y: i32| {
        img.get_pixel((p.x as i32 + x) as u32, (p.y as i32 + y) as u32)
            .0
    };
    let orange = |p: [u8; 4]| p[0] > 220 && p[1] > 130 && p[1] < 190 && p[2] < 80;
    assert!(orange(pixel(0, -11)) && orange(pixel(0, 10)));
    assert!(orange(pixel(-17, 0)) && orange(pixel(16, 0)));
    assert!(!orange(pixel(-20, 0)) && !orange(pixel(19, 0)));
    assert!(h.output().shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t)
        if t.galley.text()=="99+" && bounds.contains_rect(egui::Rect::from_min_size(t.pos,t.galley.size())))));
    let fill = pixel(-12, -7);
    assert!(fill[0] < 30 && fill[1] < 30 && fill[2] < 30 && fill[3] == 255);
}

#[test]
fn req_editor_286_hidden_group_and_tab_switch() {
    let dir = TempDir::new().expect("dir");
    let mut h = lamps(&dir);
    h.state_mut()
        .session
        .preferences
        .markers
        .set_shown(vibe_editor::preferences::MarkerGroup::Lights, false);
    press(&mut h, Key::F8);
    assert!(h.query_by_label_contains("Viewport markers (").is_none());
    click_button(&mut h, "Window");
    assert!(is_disabled(&h, "Viewport markers F8"));
    press(&mut h, Key::Escape);
    h.state_mut()
        .session
        .preferences
        .markers
        .set_shown(vibe_editor::preferences::MarkerGroup::Lights, true);
    press(&mut h, Key::F8);
    h.get_by_label("Viewport markers (3)");
    h.state_mut().session.new_scene();
    h.state_mut()
        .session
        .active_document_mut()
        .expect("new scene")
        .spawn("Other")
        .build();
    press(&mut h, Key::Enter);
    assert!(selection(&h).is_empty());
    assert!(h.query_by_label_contains("Viewport markers (").is_none());
}
