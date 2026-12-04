//! The Hierarchy pane: the entities of the active scene as a tree.
//!
//! Rows select, rename, move under another parent by dragging, and open a context menu.

use std::collections::HashSet;

use uuid::Uuid;
use vibe_scene::SceneDocument;

use crate::session::EditorSession;

/// Indentation of one tree level, in points.
const INDENT: f32 = 16.0;
/// The names offered by the Create menu, as in the old interface. They differ in name only.
pub(super) const CREATE_CHOICES: [(&str, &str); 4] = [
    ("Empty Entity", "New Entity"),
    ("Cube", "Cube"),
    ("Plane", "Plane"),
    ("Sphere", "Sphere"),
];

/// What the Hierarchy pane remembers between frames.
#[derive(Default)]
pub(super) struct HierarchyState {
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
}

/// What the user did to the tree this frame. Applied after the rows are drawn.
enum Action {
    Select(Vec<Uuid>),
    Toggle(Uuid),
    StartRename(Uuid),
    CommitRename,
    CancelRename,
    Reparent(Vec<Uuid>, Option<Uuid>),
    Create(&'static str),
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

    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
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
        apply(action, session, state);
    }
}

/// The rows of the tree in display order, skipping the children of collapsed entities.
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
        rows.push(Row {
            id,
            name: entity.name.clone(),
            depth,
            has_children: !children.is_empty(),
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
        ui.horizontal(|ui| {
            ui.add_space(INDENT * row.depth as f32);
            self.arrow(ui, row);
            if self.state.rename.as_ref().is_some_and(|r| r.id == row.id) {
                self.rename_field(ui);
            } else {
                self.label(ui, row);
            }
        });
    }

    /// The arrow that hides or shows the children. A row with no children gets its space.
    fn arrow(&mut self, ui: &mut egui::Ui, row: &Row) {
        let size = egui::Vec2::splat(ui.spacing().icon_width);
        if !row.has_children {
            ui.allocate_exact_size(size, egui::Sense::hover());
            return;
        }
        let collapsed = self.state.collapsed.contains(&row.id);
        let (_, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let verb = if collapsed { "Expand" } else { "Collapse" };
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{verb} {}", row.name))
        });
        let openness = if collapsed { 0.0 } else { 1.0 };
        egui::collapsing_header::paint_default_icon(ui, openness, &response);
        if response.clicked() {
            if collapsed {
                self.state.collapsed.remove(&row.id);
            } else {
                self.state.collapsed.insert(row.id);
            }
        }
    }

    fn label(&mut self, ui: &mut egui::Ui, row: &Row) {
        let selected = self.selection.contains(&row.id);
        let button = egui::Button::selectable(selected, row.name.as_str())
            .sense(egui::Sense::click_and_drag());
        let response = ui.add(button);

        if response.double_clicked() {
            self.actions.push(Action::StartRename(row.id));
        } else if response.clicked() {
            self.click(ui, row.id);
        }
        if response.secondary_clicked() && !selected {
            self.actions.push(Action::Select(vec![row.id]));
        }
        response.context_menu(|ui| self.context_menu(ui, Some(row.id)));

        if response.drag_started() {
            let dragged = if selected {
                self.selection.to_vec()
            } else {
                vec![row.id]
            };
            response.dnd_set_drag_payload(DraggedEntities(dragged));
        }
        if response.dnd_hover_payload::<DraggedEntities>().is_some() {
            let stroke = ui.visuals().selection.stroke;
            ui.painter()
                .rect_stroke(response.rect, 2.0, stroke, egui::StrokeKind::Inside);
        }
        if let Some(dragged) = response.dnd_release_payload::<DraggedEntities>() {
            self.actions
                .push(Action::Reparent(dragged.0.clone(), Some(row.id)));
        }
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
            for (label, name) in CREATE_CHOICES {
                if ui.button(label).clicked() {
                    self.actions.push(Action::Create(name));
                }
            }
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

fn apply(action: Action, session: &mut EditorSession, state: &mut HierarchyState) {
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
        Action::Create(name) => {
            session.create_entity(name);
        }
        Action::Duplicate => {
            session.duplicate_selected();
        }
        Action::Copy => {
            session.copy_selected();
        }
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
