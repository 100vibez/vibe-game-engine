//! Exercise the real folder tree separately so even a short window can hold it.

use egui::{vec2, Key, Rect, Shape};
use egui_kittest::{kittest::Queryable, Harness};
use tempfile::TempDir;
use vibe_assets::AssetRoot;

use super::Content;
use crate::shell::install_theme;

fn tree(width: f32, height: f32, scale: f32, depth: usize, name: &str) -> Harness<'static> {
    let dir = TempDir::new().expect("project");
    let root = dir.path().join("Root");
    let parent = (1..depth).fold(root.clone(), |path, i| path.join(format!("Level{i}")));
    let child = parent.join(name);
    std::fs::create_dir_all(&child).expect("folder");
    let mut content = Content::load(&root, dir.path().join("cache"), &AssetRoot::new(dir.path()));
    content.navigate(child);
    content.current = root;
    content.reveal = false;
    let mut harness = Harness::builder()
        .with_size(vec2(width + 16.0, height))
        .with_pixels_per_point(scale)
        .with_step_dt(0.25)
        .with_context_setup(install_theme)
        .build_ui(move |ui| {
            ui.set_width(width);
            let mut actions = Vec::new();
            super::show(ui, &mut content, &mut actions);
            assert!(actions.is_empty());
        });
    harness.run();
    harness
}

/// Position of the full text and its visible portion. The original elided row retains
/// the same source string, so check the displayed glyphs too.
fn bounds(harness: &Harness<'_>, name: &str) -> (Rect, Rect) {
    for shape in &harness.output().shapes {
        let Shape::Text(text) = &shape.shape else {
            continue;
        };
        let galley = &text.galley;
        if galley.text() == name && !galley.elided {
            let shown: String = galley.rows.iter().map(|r| r.text()).collect();
            assert_eq!(shown, name);
            return (
                Rect::from_min_size(text.pos, galley.size()),
                shape.clip_rect,
            );
        }
    }
    panic!("no full name painted for {name}");
}

#[test]
fn req_editor_294_wraps_at_the_window_edge_even_when_no_label_fits() {
    let name = format!("{}β", "W".repeat(90));
    for scale in [1.0, 2.0] {
        for (width, depth) in [(120.0, 7), (200.0, 3), (400.0, 1)] {
            let mut harness = tree(width, 420.0, scale, depth, &name);
            harness.get_by_label(&name).hover();
            harness.run();
            let (text, clip) = bounds(&harness, &name);
            let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(width + 16.0, 420.0));
            assert!(screen.contains_rect(clip));
            assert!(clip.expand(0.5).contains_rect(text));
            harness.remove_cursor();
            harness.get_by_label(&name).focus();
            harness.run();
            assert_eq!(bounds(&harness, &name), (text, clip));
        }
    }
}

#[test]
fn req_editor_294_fitting_name_is_painted_once_and_tab_leaves_tree() {
    let mut harness = tree(200.0, 200.0, 1.0, 1, "Short");
    harness.get_by_label("Short").hover();
    harness.get_by_label("Short").focus();
    harness.run();
    let names = harness
        .output()
        .shapes
        .iter()
        .filter(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == "Short"));
    assert_eq!(names.count(), 1);
    harness.key_press(Key::Tab);
    harness.run();
    assert!(!harness.get_by_label("Short").is_focused());
}

#[test]
fn req_editor_294_scroll_reaches_last_character_by_keyboard_and_wheel() {
    let name = format!("{}Z", "W".repeat(150));
    let mut harness = tree(120.0, 90.0, 1.0, 1, &name);
    harness.get_by_label(&name).focus();
    harness.run();
    let (text, clip) = bounds(&harness, &name);
    assert!(text.bottom() > clip.bottom());
    for _ in 0..10 {
        harness.key_press(Key::PageDown);
        harness.run();
    }
    let (end, _) = bounds(&harness, &name);
    assert!((end.bottom() - clip.bottom()).abs() < 0.5);
    harness.get_by_label(&name).hover();
    harness.run();
    assert_eq!(bounds(&harness, &name).0, text);
    harness.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -1000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(10);
    assert_eq!(bounds(&harness, &name).0, end);
}
