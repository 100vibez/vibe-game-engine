//! A row of the property grid (REQ-EDITOR-121): the name of the property in a column of the
//! same width in every section, and its field in the rest of the row.
//!
//! The name is written as words. A dot at its left marks a value changed from the default
//! of the type, and the menu of the name puts it back (REQ-EDITOR-122). The edge of the
//! column is dragged to make it wider for the whole pane. A search of the pane shows only
//! the rows whose name has the text searched (REQ-EDITOR-123).

use egui::{Align, Layout, Sense};

use super::Fields;
use crate::shell::theme::{self, tokens};

/// The narrowest that the column of names is, in points.
const MIN_LABEL_WIDTH: f32 = 72.0;
/// The widest that the column of names is until the user drags its edge.
const MAX_LABEL_WIDTH: f32 = 160.0;
/// The room that the column of names leaves for the fields at least.
const MIN_FIELD_WIDTH: f32 = 90.0;
/// The share of a row that the column of names takes, until the user drags its edge.
const LABEL_SHARE: f32 = 0.4;
/// The room at the left of a name for the mark of a changed value.
pub(super) const MARK_ROOM: f32 = 10.0;
/// The radius of the mark of a changed value.
const MARK_RADIUS: f32 = 2.5;
/// The width of the edge of the column that can be dragged.
const EDGE_WIDTH: f32 = 6.0;

/// What the user did with the name of a row.
pub(super) struct Row {
    /// The name, which a number field also takes a drag from.
    pub(super) label: egui::Response,
    /// Whether the user chose Reset to Default in its menu.
    pub(super) reset: bool,
}

impl Fields<'_> {
    /// Whether the search of the pane shows a row named `label` (REQ-EDITOR-123): every
    /// row of a section whose title it finds, and else the rows whose name it finds.
    pub(super) fn shows(&self, label: &str) -> bool {
        self.whole_section || matches(&self.state.search, label)
    }

    /// Starts a section titled `title` with rows named `labels`. Returns whether the search
    /// shows it: its title or one of its rows has the text searched.
    pub(super) fn begin_section(&mut self, title: &str, labels: &[&str]) -> bool {
        self.whole_section = matches(&self.state.search, title);
        self.whole_section || labels.iter().any(|label| self.shows(label))
    }

    /// A row named `label`, whose field `add` draws in the rest of the row. `changed` marks
    /// a value changed from the default. Returns what `add` returns and what was done with
    /// the name, or `None` when the search hides the row.
    pub(super) fn row<R>(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        changed: bool,
        add: impl FnOnce(&mut Self, &mut egui::Ui) -> R,
    ) -> Option<(R, Row)> {
        if !self.shows(label) {
            return None;
        }
        let row = ui.horizontal(|ui| {
            ui.set_min_height(tokens::ROW_HEIGHT);
            ui.spacing_mut().item_spacing.x = 0.0;
            let width = self.label_width(ui);
            let indent = self.indent as f32 * tokens::TREE_INDENT;
            let label = name(ui, label, (width, indent), changed);
            self.column_edge(ui, width);
            let inner = field_area(ui, |ui| add(self, ui));
            (inner, label)
        });
        let (inner, label) = row.inner;
        let reset = reset_menu(&label, changed);
        Some((inner, Row { label, reset }))
    }

    /// The width of the column of names in a row of `ui`: until the user drags its edge,
    /// [`LABEL_SHARE`] of the row, from [`MIN_LABEL_WIDTH`] to [`MAX_LABEL_WIDTH`]; then what
    /// the user set, but never so wide that the fields have no room.
    fn label_width(&self, ui: &egui::Ui) -> f32 {
        let row = ui.available_width();
        let width = match self.state.label_width {
            None => (row * LABEL_SHARE).clamp(MIN_LABEL_WIDTH, MAX_LABEL_WIDTH),
            Some(width) => width.min(row - MIN_FIELD_WIDTH - EDGE_WIDTH),
        };
        width.max(MIN_LABEL_WIDTH)
    }

    /// The edge between the names and the fields, which the user drags to make the column of
    /// names wider or narrower in every section.
    fn column_edge(&mut self, ui: &mut egui::Ui, width: f32) {
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(EDGE_WIDTH, tokens::ROW_HEIGHT), Sense::drag());
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
            let x = rect.center().x;
            let line = egui::Stroke::new(1.0, tokens::LINE_STRONG);
            ui.painter().vline(x, rect.y_range(), line);
        }
        if response.dragged() {
            let from = self.state.label_width.unwrap_or(width);
            let width = from + response.drag_delta().x;
            self.state.label_width = Some(width.max(MIN_LABEL_WIDTH));
        }
    }
}

/// The rest of a row, where the field of a property is drawn: it takes the width that is
/// left, and a field that is wider is cut there and does not widen the pane.
fn field_area<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let rect = egui::Rect::from_min_size(
        ui.cursor().min,
        egui::vec2(ui.available_width(), tokens::ROW_HEIGHT),
    );
    let builder = egui::UiBuilder::new()
        .max_rect(rect)
        .layout(Layout::left_to_right(Align::Center));
    let mut child = ui.new_child(builder);
    child.set_clip_rect(child.clip_rect().intersect(rect.with_max_y(f32::INFINITY)));
    child.spacing_mut().item_spacing.x = tokens::SPACE_4;
    let inner = add(&mut child);
    let height = child.min_rect().height().max(tokens::ROW_HEIGHT);
    ui.allocate_exact_size(egui::vec2(rect.width(), height), Sense::hover());
    inner
}

/// Whether a row named `label` is shown by the search `search`: every word searched is in
/// the name, in any case.
pub(super) fn matches(search: &str, label: &str) -> bool {
    let label = label.to_lowercase();
    search
        .split_whitespace()
        .all(|word| label.contains(&word.to_lowercase()))
}

/// The name of a property in `width` points, in [`tokens::TEXT_SECONDARY`], cut short with an
/// ellipsis when it does not fit, whole in its tooltip, indented by `indent` points inside
/// a value with fields. A changed value has a dot at its left.
fn name(
    ui: &mut egui::Ui,
    label: &str,
    (width, indent): (f32, f32),
    changed: bool,
) -> egui::Response {
    let size = egui::vec2(width, tokens::ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let text_rect = rect.with_min_x(rect.left() + MARK_ROOM + indent);
    let mut job = egui::text::LayoutJob::simple_singleline(
        label.to_owned(),
        egui::FontId::proportional(theme::BODY_SIZE),
        tokens::TEXT_SECONDARY,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(text_rect.width() - tokens::SPACE_4);
    let galley = ui.painter().layout_job(job);
    let cut = galley.elided;
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter().galley(
        egui::pos2(text_rect.left(), top),
        galley,
        tokens::TEXT_SECONDARY,
    );
    if changed {
        let centre = egui::pos2(rect.left() + MARK_ROOM / 2.0, rect.center().y);
        ui.painter()
            .circle_filled(centre, MARK_RADIUS, tokens::ACCENT);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
    if cut {
        return response.on_hover_text(label);
    }
    response
}

/// The menu of the name of a property: Reset to Default, when the value is changed.
fn reset_menu(label: &egui::Response, changed: bool) -> bool {
    let mut reset = false;
    label.context_menu(|ui| {
        let item = egui::Button::new("Reset to Default");
        if ui.add_enabled(changed, item).clicked() {
            reset = true;
            ui.close();
        }
    });
    reset
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn req_editor_123_every_word_searched_is_in_the_name() {
        assert!(matches("", "Emissive Intensity"));
        assert!(matches("emis", "Emissive Intensity"));
        assert!(matches("INT emi", "Emissive Intensity"));
        assert!(!matches("rough", "Emissive Intensity"));
    }
}
