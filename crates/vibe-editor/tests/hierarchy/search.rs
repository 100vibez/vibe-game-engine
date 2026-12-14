//! REQ-EDITOR-112: the search of the Hierarchy.

use egui_kittest::kittest::{NodeT, Queryable};
use tempfile::TempDir;

use super::{click, shell, Shell};

/// Types `text` into the search field.
fn search(harness: &mut Shell, text: &str) {
    harness.get_by_label("Search entities").click();
    harness.run();
    harness.get_by_label("Search entities").type_text(text);
    harness.run();
}

fn shown(harness: &Shell, names: &[&str]) -> Vec<bool> {
    let shown = |name: &&str| harness.query_by_label(name).is_some();
    names.iter().map(shown).collect()
}

const ALL: [&str; 4] = ["Cube", "Wheel", "Sphere", "Light"];

#[test]
fn req_editor_112_the_search_keeps_the_matches_and_their_ancestors() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    search(&mut harness, "WHE");
    assert_eq!(shown(&harness, &ALL), [true, true, false, false]);
}

#[test]
fn req_editor_112_a_collapsed_entity_does_not_hide_a_match() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Collapse Cube");

    search(&mut harness, "wheel");
    assert_eq!(shown(&harness, &ALL), [true, true, false, false]);
}

#[test]
fn req_editor_112_escape_and_the_clear_button_clear_the_search() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    search(&mut harness, "sph");
    assert_eq!(shown(&harness, &ALL), [false, false, true, false]);
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(shown(&harness, &ALL), [true; 4]);

    search(&mut harness, "sph");
    click(&mut harness, "Clear the search");
    assert_eq!(shown(&harness, &ALL), [true; 4]);
}

#[test]
fn req_editor_112_no_match_says_so_and_offers_to_clear() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    search(&mut harness, "zebra");
    assert_eq!(shown(&harness, &ALL), [false; 4]);
    harness.get_by_label("Nothing matches \u{201c}zebra\u{201d}");
    let link = harness.get_by(|node| {
        node.role() == egui::accesskit::Role::Link
            && node.label().as_deref() == Some("Clear the search")
    });
    link.click();
    harness.run();
    assert_eq!(shown(&harness, &ALL), [true; 4]);
}

#[test]
fn req_editor_112_ctrl_f_goes_to_the_search() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Light");

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    harness.run();

    let field = harness.get_by_label("Search entities");
    assert!(field.accesskit_node().is_focused());
}
