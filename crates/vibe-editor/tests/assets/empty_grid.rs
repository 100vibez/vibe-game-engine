//! What the grid of the Assets pane says when it has no tile to show: REQ-EDITOR-016,
//! criterion 4, and REQ-EDITOR-017, criterion 3.

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;

use super::{harness_for, session, shell, tile, tree_row};

#[test]
fn req_editor_016_an_empty_folder_says_so() {
    let dir = TempDir::new().expect("temp dir");
    let (session, content) = session(&dir);
    std::fs::create_dir(content.join("Empty")).expect("folder");
    let mut harness = harness_for(session, 0.25);
    assert!(harness.query_by_label("This folder is empty").is_none());

    tree_row(&harness, "Empty").click();
    harness.run();

    harness.get_by_label("Content / Empty");
    harness.get_by_label("This folder is empty");
}

#[test]
fn req_editor_017_a_search_that_finds_nothing_says_so() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);
    let nothing = "Nothing matches \u{201c}nothing is called this\u{201d}";
    assert!(harness.query_by_label(nothing).is_none());

    let search = egui::accesskit::Role::TextInput;
    harness.get_by_role(search).focus();
    harness.run();
    harness
        .get_by_role(search)
        .type_text("nothing is called this");
    harness.run();

    harness.get_by_label("0 found");
    harness.get_by_label(nothing);
    assert!(harness.query_by_label("This folder is empty").is_none());

    harness.get_by_label("Clear the search").click();
    harness.run();
    assert!(harness.query_by_label(nothing).is_none());
    tile(&harness, "notes.txt");
}
