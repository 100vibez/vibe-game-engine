//! The Hierarchy pane: the entities of the active scene as a tree.
//!
//! Rows select, rename, move under another parent by dragging, and open a context menu.

use std::collections::HashSet;

use uuid::Uuid;
use vibe_scene::SceneDocument;

use crate::session::{EditorSession, NewEntity};

use super::actions::copy_entities;

/// Indentation of one tree level, in points.
const INDENT: f32 = 16.0;
/// What the Hierarchy pane remembers between frames.
#[derive(Default)]
pub(super) struct HierarchyState {
    /// PROTOTYPE: the search text.
    search: String,
    /// Entities whose children are hidden.
    collapsed: HashSet<Uuid>,
    /// The row the next Shift + click extends the selection from.
    anchor: Option<Uuid>,
    /// The entity being renamed, if any.
    rename: Option<Rename>,
}

struct Rename {
    id: Uuid,
    text: String,
    /// The text field takes the keyboard focus on its first frame.
    focus_requested: bool,
}

/// The entities carried by a drag that started on a row.
struct DraggedEntities(Vec<Uuid>);

/// One visible row of the tree.
struct Row {
    id: Uuid,
    name: String,
    depth: usize,
    has_children: bool,
    glyph: char,
    colour: egui::Color32,
    enabled: bool,
}

/// PROTOTYPE (#661): the icon of an entity from what it has.
fn kind_of(entity: &vibe_scene::EntityData) -> (char, egui::Color32) {
    use super::theme::{self, ic};
    let has = |name: &str| entity.components.contains_key(name);
    if has("Camera") {
        (ic::CAMERA, theme::hex_pub(0xB48CF0))
    } else if has("DirectionalLight") || has("PointLight") || has("SpotLight") {
        (ic::DIRECTIONAL_LIGHT, theme::WARN)
    } else if has("Skybox") {
        (ic::SKY, theme::hex_pub(0x6CC4E8))
    } else if has("Player") || has("CharacterController") {
        (ic::CHARACTER, theme::OK)
    } else if has("Door") || has("LevelExit") {
        (ic::DOOR, theme::hex_pub(0x7FB0FF))
    } else if has("Mesh") {
        (ic::MESH, theme::hex_pub(0x7FB0FF))
    } else if has("Collider") {
        (ic::COLLIDER, theme::TEXT_2)
    } else {
        (ic::APP, theme::TEXT_3)
    }
}

/// What the user did to the tree this frame. Applied after the rows are drawn.
enum Action {
    Select(Vec<Uuid>),
    Toggle(Uuid),
    StartRename(Uuid),
    CommitRename,
    CancelRename,
    Reparent(Vec<Uuid>, Option<Uuid>),
    Create(NewEntity),
    Duplicate,
    Copy,
    Paste,
    Delete,
}

/// Draws the Hierarchy pane.
pub(super) fn show(ui: &mut egui::Ui, session: &mut EditorSession, state: &mut HierarchyState) {
    let Some(document) = session.active_document() else {
        ui.centered_and_justified(|ui| ui.weak("No scene is open"));
        return;
    };
    let rows = visible_rows(document, &state.collapsed);
    let selection: Vec<Uuid> = session.selection().to_vec();
    let can_paste = !session.clipboard().is_empty();
    let mut actions = Vec::new();

    header(ui, state);
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut tree = Tree {
                rows: &rows,
                selection: &selection,
                can_paste,
                state,
                actions: &mut actions,
            };
            for row in &rows {
                tree.row(ui, row);
            }
            tree.empty_area(ui);
        });

    for action in actions {
        apply(action, session, state, ui.ctx());
    }
}

/// The rows of the tree in display order, skipping the children of collapsed entities.
/// PROTOTYPE (#661): the search field and the button that creates an entity.
fn header(ui: &mut egui::Ui, state: &mut HierarchyState) {
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 8,
            right: 8,
            top: 6,
            bottom: 6,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let width = ui.available_width() - 32.0;
                super::proto::search_field(ui, &mut state.search, "Search entities", width);
                super::proto::icon_button(ui, super::theme::ic::ADD, false, "Create an entity");
            });
        });
}

fn visible_rows(document: &SceneDocument, collapsed: &HashSet<Uuid>) -> Vec<Row> {
    fn visit(
        document: &SceneDocument,
        collapsed: &HashSet<Uuid>,
        id: Uuid,
        depth: usize,
        rows: &mut Vec<Row>,
    ) {
        let Some(entity) = document.get_entity(id) else {
            return;
        };
        let children: Vec<Uuid> = document.children_of(id).map(|child| child.id).collect();
        let (glyph, colour) = kind_of(entity);
        rows.push(Row {
            id,
            name: entity.name.clone(),
            depth,
            has_children: !children.is_empty(),
            glyph,
            colour,
            enabled: entity.enabled,
        });
        if !collapsed.contains(&id) {
            for child in children {
                visit(document, collapsed, child, depth + 1, rows);
            }
        }
    }

    let mut rows = Vec::new();
    for root in document.root_entities() {
        visit(document, collapsed, root.id, 0, &mut rows);
    }
    rows
}

struct Tree<'a> {
    rows: &'a [Row],
    selection: &'a [Uuid],
    can_paste: bool,
    state: &'a mut HierarchyState,
    actions: &'a mut Vec<Action>,
}

impl Tree<'_> {
    fn row(&mut self, ui: &mut egui::Ui, row: &Row) {
        use super::theme::{self, ic};
        let selected = self.selection.contains(&row.id);
        let width = ui.available_width();
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, theme::ROW), egui::Sense::click_and_drag());
        let index = self.rows.iter().position(|r| r.id == row.id).unwrap_or(0);
        let painter = ui.painter();
        if selected {
            painter.rect_filled(rect, 0.0, theme::SELECTION);
            painter.rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())),
                0.0,
                theme::ACCENT,
            );
        } else if response.hovered() {
            painter.rect_filled(rect, 0.0, theme::BG_HOVER);
        } else if index % 2 == 1 {
            painter.rect_filled(rect, 0.0, egui::Color32::from_white_alpha(4));
        }
        let mid = rect.center().y;
        let x = rect.left() + 8.0 + INDENT * row.depth as f32;
        let glyph = |x: f32, s: String, size: f32, colour: egui::Color32| {
            painter.text(
                egui::pos2(x, mid),
                egui::Align2::LEFT_CENTER,
                s,
                egui::FontId::new(size, theme::icons()),
                colour,
            )
        };
        let text = |x: f32, s: String, size: f32, colour: egui::Color32| {
            painter.text(
                egui::pos2(x, mid),
                egui::Align2::LEFT_CENTER,
                s,
                egui::FontId::proportional(size),
                colour,
            )
        };
        if row.has_children {
            let caret = if self.state.collapsed.contains(&row.id) {
                ic::EXPAND
            } else {
                ic::COLLAPSE
            };
            glyph(x, caret.to_string(), 11.0, theme::TEXT_2);
        }
        let dim = if row.enabled { 1.0 } else { 0.45 };
        glyph(
            x + 16.0,
            row.glyph.to_string(),
            15.0,
            row.colour.gamma_multiply(dim),
        );
        let name_colour = if row.enabled {
            theme::TEXT
        } else {
            theme::TEXT_3
        };
        text(x + 38.0, row.name.clone(), 12.5, name_colour);
        let hidden = !row.enabled;
        if response.hovered() || selected || hidden {
            let eye = if hidden { ic::HIDDEN } else { ic::VISIBLE };
            glyph(rect.right() - 44.0, eye.to_string(), 14.0, theme::TEXT_2);
            glyph(
                rect.right() - 22.0,
                ic::UNLOCKED.to_string(),
                14.0,
                theme::TEXT_3,
            );
        }
        if response.double_clicked() {
            self.actions.push(Action::StartRename(row.id));
        } else if response.clicked() {
            if row.has_children
                && response
                    .interact_pointer_pos()
                    .is_some_and(|p| p.x < x + 14.0)
            {
                if !self.state.collapsed.remove(&row.id) {
                    self.state.collapsed.insert(row.id);
                }
            } else {
                self.click(ui, row.id);
            }
        }
        if self.state.rename.as_ref().is_some_and(|r| r.id == row.id) {
            let field = egui::Rect::from_min_max(
                egui::pos2(x + 34.0, rect.top() + 1.0),
                egui::pos2(rect.right() - 8.0, rect.bottom() - 1.0),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
                self.rename_field(ui)
            });
        }
        response.context_menu(|ui| self.context_menu(ui, Some(row.id)));
    }

    /// A click selects the row; with Ctrl (Cmd on macOS) it adds or removes it; with Shift it
    /// selects the rows from the last clicked one to this one.
    fn click(&mut self, ui: &egui::Ui, id: Uuid) {
        let modifiers = ui.input(|input| input.modifiers);
        if modifiers.shift {
            self.actions.push(Action::Select(self.range_to(id)));
            return;
        }
        self.state.anchor = Some(id);
        if modifiers.command {
            self.actions.push(Action::Toggle(id));
        } else {
            self.actions.push(Action::Select(vec![id]));
        }
    }

    /// The visible rows between the anchor and `id`, both included.
    fn range_to(&self, id: Uuid) -> Vec<Uuid> {
        let index_of = |wanted: Uuid| self.rows.iter().position(|row| row.id == wanted);
        let Some(end) = index_of(id) else {
            return vec![id];
        };
        let start = self.state.anchor.and_then(index_of).unwrap_or(end);
        let (first, last) = (start.min(end), start.max(end));
        self.rows[first..=last].iter().map(|row| row.id).collect()
    }

    fn rename_field(&mut self, ui: &mut egui::Ui) {
        let Some(rename) = self.state.rename.as_mut() else {
            return;
        };
        let response = ui.add(
            egui::TextEdit::singleline(&mut rename.text)
                .desired_width(f32::INFINITY)
                .hint_text("Entity name"),
        );
        // A name of its own: the Inspector has a text field for the name too.
        let response = response.accessible_name("Entity name");
        if !rename.focus_requested {
            rename.focus_requested = true;
            response.request_focus();
        }
        if response.lost_focus() {
            let cancelled = ui.input(|input| input.key_pressed(egui::Key::Escape));
            self.actions.push(if cancelled {
                Action::CancelRename
            } else {
                Action::CommitRename
            });
        }
    }

    /// The space under the rows: a click clears the selection, a drop makes the dragged
    /// entities roots, and a right click opens the menu for no entity.
    fn empty_area(&mut self, ui: &mut egui::Ui) {
        let size = ui.available_size().max(egui::vec2(0.0, INDENT));
        let (_, response) = ui.allocate_exact_size(size, egui::Sense::click());
        if response.clicked() {
            self.actions.push(Action::Select(Vec::new()));
        }
        if let Some(dragged) = response.dnd_release_payload::<DraggedEntities>() {
            self.actions.push(Action::Reparent(dragged.0.clone(), None));
        }
        response.context_menu(|ui| self.context_menu(ui, None));
    }

    /// The context menu of a row (`entity` is set) or of the empty area.
    fn context_menu(&mut self, ui: &mut egui::Ui, entity: Option<Uuid>) {
        ui.menu_button("Create", |ui| {
            // Every item is drawn: `filter` runs for all of them before the last is taken.
            let clicked = |kind: &NewEntity| ui.button(kind.label()).clicked();
            let chosen = NewEntity::ALL.into_iter().filter(clicked).last();
            self.actions.extend(chosen.map(Action::Create));
        });
        if let Some(id) = entity {
            ui.separator();
            if ui.button("Rename").clicked() {
                self.actions.push(Action::StartRename(id));
            }
            if ui.button("Duplicate").clicked() {
                self.actions.push(Action::Duplicate);
            }
            if ui.button("Copy").clicked() {
                self.actions.push(Action::Copy);
            }
        }
        let paste = egui::Button::new("Paste");
        if ui.add_enabled(self.can_paste, paste).clicked() {
            self.actions.push(Action::Paste);
        }
        if entity.is_some() {
            ui.separator();
            if ui.button("Delete").clicked() {
                self.actions.push(Action::Delete);
            }
        }
    }
}

fn apply(
    action: Action,
    session: &mut EditorSession,
    state: &mut HierarchyState,
    ctx: &egui::Context,
) {
    match action {
        Action::Select(ids) => session.set_selection(ids),
        Action::Toggle(id) => session.toggle_selection(id),
        Action::StartRename(id) => start_rename(id, session, state),
        Action::CommitRename => commit_rename(session, state),
        Action::CancelRename => state.rename = None,
        Action::Reparent(ids, parent) => {
            session.reparent(&ids, parent);
            // Show the entities where they went.
            if let Some(parent) = parent {
                state.collapsed.remove(&parent);
            }
        }
        Action::Create(kind) => {
            session.create(kind);
        }
        Action::Duplicate => {
            session.duplicate_selected();
        }
        Action::Copy => copy_entities(session, ctx),
        Action::Paste => {
            session.paste();
        }
        Action::Delete => {
            session.delete_selected();
        }
    }
}

fn start_rename(id: Uuid, session: &mut EditorSession, state: &mut HierarchyState) {
    let Some(entity) = session
        .active_document()
        .and_then(|document| document.get_entity(id))
    else {
        return;
    };
    state.rename = Some(Rename {
        id,
        text: entity.name.clone(),
        focus_requested: false,
    });
    session.set_selection(vec![id]);
}

fn commit_rename(session: &mut EditorSession, state: &mut HierarchyState) {
    let Some(rename) = state.rename.take() else {
        return;
    };
    let Some(old_name) = session
        .active_document()
        .and_then(|document| document.get_entity(rename.id))
        .map(|entity| entity.name.clone())
    else {
        return;
    };
    session.rename_entity(rename.id, old_name, rename.text);
}
