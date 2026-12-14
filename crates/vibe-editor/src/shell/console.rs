//! The Console pane: the editor's messages, with level filters, a search field and Clear.
//!
//! What is kept and what is shown is decided by [`ConsoleLog`]; this file only draws it.

use crate::session::{Notice, NoticeLevel};

use super::console_log::{console_line, ConsoleLog, CONSOLE_LEVELS};

/// Width of the search field, in points.
const SEARCH_WIDTH: f32 = 160.0;

/// The lines above a revealed line that stay in view.
const REVEAL_CONTEXT: usize = 3;

/// Draws the Console pane.
pub(super) fn show(ui: &mut egui::Ui, log: &mut ConsoleLog) {
    toolbar(ui, log);
    ui.separator();
    let reveal = log.take_reveal();
    lines(ui, log, reveal.as_deref());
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

/// The shown entries, oldest first, following the newest while scrolled to the end, or
/// scrolled to the newest entry whose first line is `reveal`, which is then marked. An
/// entry of several lines, as a diagnostic of the compiler, takes as many rows.
fn lines(ui: &mut egui::Ui, log: &ConsoleLog, reveal: Option<&str>) {
    if log.is_empty() {
        ui.centered_and_justified(|ui| ui.weak("No messages"));
        return;
    }
    let visible = log.visible();
    if visible.is_empty() {
        ui.centered_and_justified(|ui| ui.weak("No message matches the filters"));
        return;
    }
    let row_height = ui.text_style_height(&egui::TextStyle::Monospace);
    let gap = ui.spacing().item_spacing.y;
    let tops = entry_tops(&visible, row_height, gap);
    let y = tops[visible.len()];
    let mut area = egui::ScrollArea::vertical().auto_shrink(false);
    let row = reveal.and_then(|first| visible.iter().rposition(|n| first_line(n) == first));
    match row {
        // A few rows of what came before stay in view above it.
        Some(row) => {
            let context = REVEAL_CONTEXT as f32 * (row_height + gap);
            area = area.vertical_scroll_offset((tops[row] - context).max(0.0));
        }
        None => area = area.stick_to_bottom(true),
    }
    let marked = log.marked();
    // Only the entries in view are laid out, so a full Console costs no more than a short one.
    let output = area.show_viewport(ui, |ui, view| {
        ui.set_height(y);
        let first = tops
            .partition_point(|top| *top <= view.min.y)
            .saturating_sub(1);
        let last = tops
            .partition_point(|top| *top < view.max.y)
            .min(visible.len());
        let origin = ui.max_rect().top();
        let rows = egui::Rect::from_x_y_ranges(
            ui.max_rect().x_range(),
            origin + tops[first]..=origin + tops[last],
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(rows), |ui| {
            for notice in &visible[first..last] {
                line(ui, notice, marked == Some(first_line(notice)));
            }
        });
        view.min.y
    });
    // Following the newest entry moves the view after the entries were laid out for the old
    // one: the next frame shows the new entry, without waiting for input.
    if (output.state.clamped_offset().y - output.inner).abs() > 0.5 {
        ui.ctx().request_repaint();
    }
}

/// Where each entry starts in the Console, and the end of the last, with rows of
/// `row_height` and `gap` between entries.
fn entry_tops(visible: &[&Notice], row_height: f32, gap: f32) -> Vec<f32> {
    let mut tops = Vec::with_capacity(visible.len() + 1);
    let mut y = 0.0;
    for notice in visible {
        tops.push(y);
        y += notice.message.lines().count().max(1) as f32 * row_height + gap;
    }
    tops.push(y);
    tops
}

/// The first line of the message of `notice`.
fn first_line(notice: &Notice) -> &str {
    notice.message.lines().next().unwrap_or_default()
}

/// One entry, coloured by its level: its first line, cut with an ellipsis when it is
/// longer than the pane and shown whole on hover; and the other lines of a diagnostic
/// under it, in the colour of text. A marked entry has a background over all its rows.
fn line(ui: &mut egui::Ui, notice: &Notice, marked: bool) {
    let background = ui.painter().add(egui::Shape::Noop);
    let colour = match notice.level {
        NoticeLevel::Info => ui.visuals().text_color(),
        NoticeLevel::Warn => ui.visuals().warn_fg_color,
        NoticeLevel::Error => ui.visuals().error_fg_color,
    };
    let text = console_line(notice);
    let rect = match text.split_once('\n') {
        None => {
            let text = egui::RichText::new(text).monospace().color(colour);
            ui.add(egui::Label::new(text).truncate()).rect
        }
        Some((header, rest)) => {
            let job = diagnostic_job(ui, header, rest, colour);
            ui.add(egui::Label::new(job).extend()).rect
        }
    };
    if marked {
        let fill = ui.visuals().error_fg_color.gamma_multiply(0.18);
        let rows = egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), rect.y_range());
        ui.painter()
            .set(background, egui::Shape::rect_filled(rows, 2.0, fill));
    }
}

/// The text of a diagnostic: the header in `colour`, the other lines in the colour of text,
/// moved in under the text of the header.
fn diagnostic_job(
    ui: &egui::Ui,
    header: &str,
    rest: &str,
    colour: egui::Color32,
) -> egui::text::LayoutJob {
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let plain = ui.visuals().text_color();
    let indent = " ".repeat(header.find("game: ").map_or(0, |at| at + "game: ".len()));
    let mut job = egui::text::LayoutJob::default();
    let format = |color| egui::TextFormat::simple(font.clone(), color);
    job.append(header, 0.0, format(colour));
    for line in rest.lines() {
        job.append(&format!("\n{indent}{line}"), 0.0, format(plain));
    }
    job
}

/// The name of the filter button of `level`.
fn filter_name(level: NoticeLevel) -> &'static str {
    match level {
        NoticeLevel::Info => "Info",
        NoticeLevel::Warn => "Warn",
        NoticeLevel::Error => "Error",
    }
}
