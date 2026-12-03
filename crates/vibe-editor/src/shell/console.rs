//! The Console pane: the editor's messages, with level filters, a search field and Clear.
//!
//! What is kept and what is shown is decided by [`ConsoleLog`]; this file only draws it.

use crate::session::{Notice, NoticeLevel};

use super::console_log::{console_line, ConsoleLog, CONSOLE_LEVELS};

/// Width of the search field, in points.
const SEARCH_WIDTH: f32 = 160.0;

/// Draws the Console pane.
pub(super) fn show(ui: &mut egui::Ui, log: &mut ConsoleLog) {
    toolbar(ui, log);
    ui.separator();
    lines(ui, log);
}

/// Clear, a button per level with its count, and the search field.
fn toolbar(ui: &mut egui::Ui, log: &mut ConsoleLog) {
    ui.horizontal(|ui| {
        if ui
            .add_enabled(!log.is_empty(), egui::Button::new("Clear"))
            .clicked()
        {
            log.clear();
        }
        ui.separator();
        for level in CONSOLE_LEVELS {
            let shown = log.is_shown(level);
            let label = format!("{} ({})", filter_name(level), log.count(level));
            if ui.add(egui::Button::selectable(shown, label)).clicked() {
                log.set_shown(level, !shown);
            }
        }
        ui.separator();
        let search = egui::TextEdit::singleline(log.search_mut())
            .hint_text("Search")
            .desired_width(SEARCH_WIDTH);
        ui.add(search).accessible_name("Search console");
    });
}

/// The shown lines, oldest first, following the newest while scrolled to the end.
fn lines(ui: &mut egui::Ui, log: &ConsoleLog) {
    if log.is_empty() {
        ui.centered_and_justified(|ui| ui.weak("No messages"));
        return;
    }
    let visible = log.visible();
    if visible.is_empty() {
        ui.centered_and_justified(|ui| ui.weak("No message matches the filters"));
        return;
    }
    // Only the rows in view are laid out, so a full Console costs no more than a short one.
    let row_height = ui.text_style_height(&egui::TextStyle::Monospace);
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .stick_to_bottom(true)
        .show_rows(ui, row_height, visible.len(), |ui, rows| {
            for notice in &visible[rows] {
                line(ui, notice);
            }
        });
}

/// One message on one row, coloured by its level. A longer message is cut with an ellipsis
/// and shown whole on hover.
fn line(ui: &mut egui::Ui, notice: &Notice) {
    let mut text = egui::RichText::new(console_line(notice)).monospace();
    match notice.level {
        NoticeLevel::Info => {}
        NoticeLevel::Warn => text = text.color(ui.visuals().warn_fg_color),
        NoticeLevel::Error => text = text.color(ui.visuals().error_fg_color),
    }
    ui.add(egui::Label::new(text).truncate());
}

/// The name of the filter button of `level`.
fn filter_name(level: NoticeLevel) -> &'static str {
    match level {
        NoticeLevel::Info => "Info",
        NoticeLevel::Warn => "Warn",
        NoticeLevel::Error => "Error",
    }
}
