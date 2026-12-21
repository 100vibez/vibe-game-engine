//! The size of the tiles, the list, the breadcrumbs and the link of an empty search:
//! REQ-EDITOR-132 and REQ-EDITOR-134.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use tempfile::TempDir;

use super::{count, has_tile, is_shown_selected, shell, tile, toolbar_button, tree_row, Shell};

/// The height of a row of the list, of the tree and of a breadcrumb's line, in points.
const ROW_HEIGHT: f32 = 24.0;

/// The row of the list called `name`.
fn list_row<'a>(harness: &'a Shell, name: &'a str) -> egui_kittest::Node<'a> {
    harness
        .query_all_by_label(name)
        .find(|node| (node.rect().height() - ROW_HEIGHT).abs() < 0.5)
        .unwrap_or_else(|| panic!("a row called {name}"))
}

fn button<'a>(harness: &'a Shell, name: &'a str) -> egui_kittest::Node<'a> {
    harness
        .query_all_by_label(name)
        .find(|node| node.accesskit_node().role() == Role::Button)
        .unwrap_or_else(|| panic!("a button called {name}"))
}

fn set_size(harness: &mut Shell, size: f64) {
    harness.get_by_role(Role::Slider).set_value_accesskit(size);
    harness.run();
}

#[test]
fn req_editor_132_the_list_shows_a_row_per_file_that_selects() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    assert!(is_shown_selected(&button(&harness, "Grid")));

    button(&harness, "List").click();
    harness.run();

    assert!(is_shown_selected(&button(&harness, "List")));
    assert!(!has_tile(&harness, "notes.txt"));
    list_row(&harness, "notes.txt").click();
    harness.run();
    let session = &harness.state().session;
    assert_eq!(session.selected_asset_path, Some(content.join("notes.txt")));
    assert!(is_shown_selected(&list_row(&harness, "notes.txt")));

    button(&harness, "Grid").click();
    harness.run();
    tile(&harness, "notes.txt");
}

#[test]
fn req_editor_132_the_smallest_sizes_show_the_list() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);
    let small = tile(&harness, "notes.txt").rect().width();

    set_size(&mut harness, 140.0);
    assert!(tile(&harness, "notes.txt").rect().width() > small + 40.0);

    set_size(&mut harness, 56.0);
    assert!(!has_tile(&harness, "notes.txt"));
    list_row(&harness, "notes.txt");
    assert!(is_shown_selected(&button(&harness, "List")));

    // The grid, chosen again, has the smallest size of the grid.
    button(&harness, "Grid").click();
    harness.run();
    let width = tile(&harness, "notes.txt").rect().width();
    assert!(width < small, "{width} is the smallest tile");
}

#[test]
fn req_editor_134_a_breadcrumb_shows_its_folder() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);
    harness.get_by_label("Expand Textures").click();
    harness.run();
    tree_row(&harness, "Walls").click();
    harness.run();
    harness.get_by_label("Content / Textures / Walls");
    harness.get_by_label("1 item");

    let crumb = harness
        .query_all_by_label("Textures")
        .find(|node| node.accesskit_node().role() == Role::Link)
        .expect("the crumb of Textures");
    crumb.click();
    harness.run();

    harness.get_by_label("Content / Textures");
    harness.get_by_label("2 items");
    tile(&harness, "brick.png");
}

#[test]
fn req_editor_134_the_link_of_an_empty_search_clears_it() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    harness.get_by_role(Role::TextInput).type_text("zzz");
    harness.run();
    harness.get_by_label("Try other words, or another kind.");

    harness.get_by_label("Clear the search").click();
    harness.run();

    tile(&harness, "notes.txt");
    assert_eq!(count(&harness, "Content / Search results"), 0);
}

#[test]
fn req_editor_134_the_crumb_of_the_content_folder_ends_a_search() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    harness.get_by_role(Role::TextInput).type_text("brick");
    harness.run();
    harness.get_by_label("Content / Search results");

    let crumb = harness
        .query_all_by_label("Content")
        .find(|node| node.accesskit_node().role() == Role::Link)
        .expect("the crumb of Content");
    crumb.click();
    harness.run();

    tile(&harness, "notes.txt");
    assert!(!has_tile(&harness, "brick.png"));
}

#[test]
fn req_editor_134_the_tree_reveals_the_folder_shown() {
    let dir = TempDir::new().expect("temp dir");
    let (session, content) = super::session(&dir);
    // "Aisle" open in the tree pushes the row of "Bay" far down; both are tiles of the grid.
    for index in 0..40 {
        let folder = content.join(format!("Aisle/Shelf {index:02}"));
        std::fs::create_dir_all(folder).expect("folder");
    }
    std::fs::create_dir_all(content.join("Bay")).expect("folder");
    let mut harness = super::harness_for(session, 0.05);
    toolbar_button(&harness, "Refresh").click();
    harness.run();
    harness.get_by_label("Expand Aisle").click();
    harness.run();
    let bottom = super::SIZE.y;
    assert!(
        tree_row(&harness, "Bay").rect().bottom() > bottom,
        "the row starts out of view"
    );

    // Opened from the grid: the tree scrolls to its row.
    super::double_click(&mut harness, "Bay");
    harness.get_by_label("Content / Bay");
    let row = tree_row(&harness, "Bay").rect();
    assert!(
        row.bottom() < bottom - ROW_HEIGHT,
        "{row:?} in a window {bottom} high"
    );
}

/// Only the disclosure paints all glyphs of this wrapped name. The tree and the tile
/// can still carry the unabridged source text in an elided galley.
fn disclosed(harness: &Shell, name: &str) -> bool {
    harness.output().shapes.iter().any(|shape| {
        let egui::Shape::Text(text) = &shape.shape else {
            return false;
        };
        text.galley.text() == name && !text.galley.elided && text.galley.rows.len() > 1
    })
}

fn siblings(dir: &TempDir) -> (Shell, String, String) {
    let (session, root) = super::session(dir);
    let common = "Archives".repeat(12);
    let a = format!("{common}α");
    let b = format!("{common}β");
    for name in [&a, &b] {
        std::fs::create_dir(root.join(name)).expect("folder");
    }
    (super::harness_for(session, 0.25), a, b)
}

#[test]
fn req_editor_294_hover_changes_names_and_escape_waits_for_reentry() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, a, b) = siblings(&dir);
    tile(&harness, "notes.txt").click();
    harness.run();
    let selection = harness.state().session.selected_asset_path.clone();
    tree_row(&harness, &a).hover();
    harness.run();
    assert!(disclosed(&harness, &a));
    tree_row(&harness, &b).hover();
    harness.run();
    assert!(!disclosed(&harness, &a));
    assert!(disclosed(&harness, &b));
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.run_steps(2);
    assert!(!disclosed(&harness, &b));
    tree_row(&harness, &a).hover();
    harness.run();
    assert!(disclosed(&harness, &a));
    assert_eq!(harness.state().session.selected_asset_path, selection);
    assert!(is_shown_selected(&button(&harness, "Content")));
    harness.get_by_label("Expand Textures");
}

#[test]
fn req_editor_294_tab_and_escape_preserve_search_and_folder() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, a, b) = siblings(&dir);
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    harness.get_by_role(Role::TextInput).type_text("brick");
    harness.run();
    assert!(!disclosed(&harness, &a));
    for _ in 0..24 {
        harness.key_press(egui::Key::Tab);
        harness.run();
        if tree_row(&harness, &a).is_focused() {
            break;
        }
    }
    let row = tree_row(&harness, &a);
    assert!(row.is_focused());
    assert!(harness.output().shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::Shape::Rect(r) if r.rect == row.rect() && r.stroke.width == 2.0)
    }));
    assert!(disclosed(&harness, &a));
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(tree_row(&harness, &a).is_focused());
    assert!(!disclosed(&harness, &a));
    harness.key_press(egui::Key::Tab);
    harness.run();
    assert!(tree_row(&harness, &b).is_focused());
    assert!(disclosed(&harness, &b));
    harness.get_by_label("Content / Search results");
    tile(&harness, "brick.png");
    assert!(is_shown_selected(&button(&harness, "Content")));
    harness.get_by_label("Expand Textures");
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(is_shown_selected(&tree_row(&harness, &b)));
}

#[test]
fn req_editor_294_hover_keeps_caret_and_row_clicks_independent() {
    let dir = TempDir::new().expect("temp dir");
    let (session, root) = super::session(&dir);
    let name = "Branch".repeat(15);
    std::fs::create_dir_all(root.join(&name).join("Leaf")).expect("nested folder");
    let mut harness = super::harness_for(session, 0.05);
    let expand = format!("Expand {name}");
    harness.get_by_label(&expand).hover();
    harness.run();
    assert!(disclosed(&harness, &name));
    harness.get_by_label(&expand).click();
    harness.run();
    assert!(is_shown_selected(&button(&harness, "Content")));
    assert_eq!(count(&harness, "Leaf"), 1);
    harness.run_steps(15);
    tree_row(&harness, &name).click();
    harness.step();
    tree_row(&harness, &name).click();
    harness.run();
    assert!(is_shown_selected(&tree_row(&harness, &name)));
    harness.get_by_label(&expand);
    assert_eq!(count(&harness, "Leaf"), 1, "only the grid shows Leaf");
}
