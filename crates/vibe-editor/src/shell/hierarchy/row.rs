//! A row of the tree (REQ-EDITOR-111): its background, caret, icon, name and the eye and
//! lock of the viewport, and what a click, a drag and a drop on it do.

use std::collections::HashSet;

use egui::{Rect, Response, Sense};
use uuid::Uuid;

use super::super::theme::tokens;
use super::drop::{self, DraggedEntities, Indicator, Zone};
use super::rows::{Flag, Row};
use super::{menu, paint, tree, Action, HierarchyState};

/// The rows of the pane and what the user does to them in a frame.
pub(super) struct Tree<'a> {
    pub rows: &'a [Row],
    pub selection: &'a [Uuid],
    /// Whether the pane has the focus, which the selection's colour shows.
    pub focused: bool,
    /// The search, in lower case.
    pub search: &'a str,
    pub can_paste: bool,
    /// The entities that the dragged rows cannot go under.
    pub blocked: &'a HashSet<Uuid>,
    pub state: &'a mut HierarchyState,
    pub actions: &'a mut Vec<Action>,
    /// What a drag over the rows shows, drawn over them at the end.
    pub drop: Option<Indicator>,
}

/// The places of the parts of a row.
pub(super) struct Layout {
    pub row: Rect,
    pub caret: Rect,
    pub icon: Rect,
    pub name: Rect,
    pub eye: Rect,
    pub lock: Rect,
}

impl Layout {
    fn of(row: Rect, depth: usize) -> Self {
        let square = egui::vec2(tokens::ICON_SIZE, row.height());
        let left = row.left() + tokens::PANE_MARGIN_X + depth as f32 * tokens::TREE_INDENT;
        let caret = Rect::from_min_size(egui::pos2(left, row.top()), square);
        let icon = caret.translate(egui::vec2(tokens::ICON_SIZE, 0.0));
        let toggle = egui::vec2(tokens::ICON_SIZE + tokens::SPACE_4, row.height());
        let lock_left = row.right() - tokens::PANE_MARGIN_X - toggle.x;
        let lock = Rect::from_min_size(egui::pos2(lock_left, row.top()), toggle);
        let eye = lock.translate(egui::vec2(-toggle.x, 0.0));
        let name_left = icon.right() + tokens::SPACE_6;
        let name_right = (eye.left() - tokens::SPACE_4).max(name_left);
        let name = Rect::from_x_y_ranges(name_left..=name_right, row.y_range());
        Self {
            row,
            caret,
            icon,
            name,
            eye,
            lock,
        }
    }
}

impl Tree<'_> {
    /// Draws the row at `index` in `rect` and takes what the user does to it.
    pub(super) fn row(&mut self, ui: &mut egui::Ui, index: usize, rect: Rect) {
        let row = &self.rows[index];
        let layout = Layout::of(rect, row.depth);
        let id = ui.scope_id().with(("hierarchy_row", row.id));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let selected = self.selection.contains(&row.id);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::TreeItem, true, selected, &row.name)
        });
        // The depth in the tree, for assistive technology: the row itself is full width.
        let depth = row.depth;
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_level(depth));
        let hovered = response.contains_pointer() && ui.ctx().dragged_id().is_none();
        let look = paint::Look {
            index,
            selected,
            hovered,
            focused: self.focused,
        };
        paint::background(ui.painter(), &layout, &look);
        paint::icon_and_name(ui.painter(), row, &layout, self.search);
        let renaming = self.state.rename.as_ref().is_some_and(|r| r.id == row.id);
        if renaming {
            self.rename_field(ui, layout.name);
        }
        self.caret(ui, row, &layout);
        self.toggles(ui, row, &layout, &look);
        self.clicks(ui, row, &response, selected);
        self.drag_and_drop(ui, index, &layout, &response, selected);
    }

    /// The caret that hides and shows the children. A row with no children has its place.
    fn caret(&mut self, ui: &mut egui::Ui, row: &Row, layout: &Layout) {
        // While searching every match is shown, so the caret would change nothing.
        if !row.has_children || !self.search.is_empty() {
            return;
        }
        let id = ui.scope_id().with(("hierarchy_caret", row.id));
        let response = ui.interact(layout.caret, id, Sense::click());
        let verb = if row.expanded { "Collapse" } else { "Expand" };
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{verb} {}", row.name))
        });
        paint::caret(ui.painter(), layout.caret, row.expanded, response.hovered());
        if response.clicked() {
            self.state.toggle_collapsed(row.id);
        }
    }

    /// The eye and the lock: shown under the pointer, on a selected row, and always when
    /// the entity or one of its ancestors is hidden or locked.
    fn toggles(&mut self, ui: &mut egui::Ui, row: &Row, layout: &Layout, look: &paint::Look) {
        let shown = look.hovered || look.selected;
        let targets = self.targets(row.id, look.selected);
        let eye = paint::Toggle::eye(row);
        if let Some(on) = self.toggle(ui, row, layout.eye, &eye, shown) {
            let set = targets.iter().map(|&id| Action::SetHidden(id, on));
            self.actions.extend(set);
        }
        let lock = paint::Toggle::lock(row);
        if let Some(on) = self.toggle(ui, row, layout.lock, &lock, shown) {
            let set = targets.iter().map(|&id| Action::SetLocked(id, on));
            self.actions.extend(set);
        }
    }

    /// One toggle. Returns the new value when it was clicked.
    fn toggle(
        &self,
        ui: &mut egui::Ui,
        row: &Row,
        rect: Rect,
        toggle: &paint::Toggle,
        shown: bool,
    ) -> Option<bool> {
        let id = ui.scope_id().with((toggle.name, row.id));
        let response = ui.interact(rect, id, Sense::click());
        let label = format!("{} {}", toggle.verb(), row.name);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        if shown || toggle.flag != Flag::Off || response.hovered() {
            paint::toggle(ui.painter(), rect, toggle, response.hovered(), shown);
        }
        let response = response.on_hover_text(toggle.tooltip());
        response.clicked().then_some(toggle.flag != Flag::On)
    }

    /// The entities a toggle of the row `id` changes: the selection when the row is part of
    /// it, else the row's entity only.
    fn targets(&self, id: Uuid, selected: bool) -> Vec<Uuid> {
        if selected {
            self.selection.to_vec()
        } else {
            vec![id]
        }
    }

    fn clicks(&mut self, ui: &egui::Ui, row: &Row, response: &Response, selected: bool) {
        if response.double_clicked() {
            self.actions.push(Action::StartRename(row.id));
        } else if response.clicked() {
            self.click(ui, row.id);
        }
        if response.secondary_clicked() && !selected {
            self.actions.push(Action::Select(vec![row.id]));
        }
        let can_paste = self.can_paste;
        menu::attach(response, Some(row.id), can_paste, self.actions);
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

    /// Dragging a row carries it, or the selection when the row is part of it; a drop on a
    /// row puts what is carried into it or next to it.
    fn drag_and_drop(
        &mut self,
        ui: &egui::Ui,
        index: usize,
        layout: &Layout,
        response: &Response,
        selected: bool,
    ) {
        let row = &self.rows[index];
        if response.drag_started() {
            let dragged = if selected {
                self.in_row_order(self.selection)
            } else {
                vec![row.id]
            };
            response.dnd_set_drag_payload(DraggedEntities(dragged));
        }
        tree::accept_models(response, self.actions);
        if response.dnd_hover_payload::<DraggedEntities>().is_none() {
            return;
        }
        // The dragged row says it holds the pointer wherever it is.
        let pointer = ui.ctx().pointer_interact_pos();
        let Some(pointer) = pointer.filter(|pointer| layout.row.contains(*pointer)) else {
            return;
        };
        let zone = Zone::at(layout.row, pointer.y);
        // Nothing goes under itself or under what is under it.
        let parent = drop::new_parent(row, zone);
        if parent.is_some_and(|parent| self.blocked.contains(&parent)) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::NoDrop);
            return;
        }
        self.drop = Some(drop::indicator(row, layout.row, zone));
        if let Some(dragged) = response.dnd_release_payload::<DraggedEntities>() {
            let action = drop::action(self.rows, index, zone, dragged.0.clone());
            self.actions.push(action);
        }
    }

    /// `ids` in the order of the rows; those not shown come after, in their order.
    fn in_row_order(&self, ids: &[Uuid]) -> Vec<Uuid> {
        let index = |id: &Uuid| self.rows.iter().position(|row| row.id == *id);
        let mut ordered = ids.to_vec();
        ordered.sort_by_key(|id| index(id).unwrap_or(usize::MAX));
        ordered
    }

    fn rename_field(&mut self, ui: &mut egui::Ui, name: Rect) {
        let Some(rename) = self.state.rename.as_mut() else {
            return;
        };
        let field = name
            .with_min_x(name.left() - tokens::SPACE_4)
            .shrink2(egui::vec2(0.0, 1.0));
        let edit = egui::TextEdit::singleline(&mut rename.text)
            .desired_width(field.width())
            .hint_text("Entity name");
        // A name of its own: the Inspector has a text field for the name too.
        let response = ui.put(field, edit).accessible_name("Entity name");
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
    /// entities the last roots, and a right click opens the menu for no entity.
    pub(super) fn empty_area(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let id = ui.scope_id().with("hierarchy_below_rows");
        let response = ui.interact(rect, id, Sense::click());
        if response.clicked() {
            self.actions.push(Action::Select(Vec::new()));
        }
        if response.dnd_hover_payload::<DraggedEntities>().is_some() {
            let right = rect.right() - tokens::PANE_MARGIN_X;
            let x = rect.left() + tokens::PANE_MARGIN_X + tokens::ICON_SIZE;
            let y = rect.top();
            self.drop = Some(Indicator::Line { x, y, right });
        }
        if let Some(dragged) = response.dnd_release_payload::<DraggedEntities>() {
            self.actions
                .push(Action::Move(dragged.0.clone(), None, None));
        }
        tree::accept_models(&response, self.actions);
        menu::attach(&response, None, self.can_paste, self.actions);
    }

    /// Draws what a drag over the rows would do, over the rows.
    pub(super) fn paint_drop(&self, ui: &egui::Ui) {
        if let Some(indicator) = &self.drop {
            indicator.paint(ui.painter());
        }
    }
}
