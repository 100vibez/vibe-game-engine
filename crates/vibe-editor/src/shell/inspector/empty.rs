//! What the Inspector shows without an entity: the empty state "Nothing selected" with its
//! hint (REQ-EDITOR-011), and an asset selected in the Assets pane.

use std::path::Path;

use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The radius of the circle behind the icon of an empty state.
const CIRCLE_RADIUS: f32 = 28.0;
/// The size of the icon of an empty state.
const EMPTY_ICON_SIZE: f32 = 28.0;
/// The widest that the hint of an empty state is written.
const HINT_WIDTH: f32 = 240.0;

/// The empty state: the icon of selection in a circle, "Nothing selected" and what to do.
pub(super) fn nothing_selected(ui: &mut egui::Ui) {
    let hint = "Select an entity in the Viewport or the Hierarchy to see and change its \
                components.";
    state(ui, icons::SELECT_HINT, "Nothing selected", hint);
}

/// An empty state (`docs/editor/design.md`, "Empty states"): `icon` in a circle, `title` and
/// `hint`, in the middle of the pane.
pub(super) fn state(ui: &mut egui::Ui, icon: char, title: &str, hint: &str) {
    let height = CIRCLE_RADIUS * 2.0 + 72.0;
    let top = (ui.available_height() - height) / 2.0;
    ui.vertical_centered(|ui| {
        ui.add_space(top.max(tokens::SPACE_24));
        let (rect, _) =
            ui.allocate_exact_size(egui::Vec2::splat(CIRCLE_RADIUS * 2.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), CIRCLE_RADIUS, tokens::BG_RAISED);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            theme::icon_font(EMPTY_ICON_SIZE, false),
            tokens::TEXT_SECONDARY,
        );
        ui.add_space(tokens::SPACE_12);
        ui.label(egui::RichText::new(title).heading());
        ui.add_space(tokens::SPACE_4);
        let width = (ui.available_width() - tokens::SPACE_24 * 2.0).clamp(80.0, HINT_WIDTH);
        ui.scope(|ui| {
            ui.set_max_width(width);
            let text = egui::RichText::new(hint).color(tokens::TEXT_SECONDARY);
            ui.add(egui::Label::new(text).wrap());
        });
    });
}

/// An asset selected in the Assets pane: its name and its path.
pub(super) fn asset(ui: &mut egui::Ui, path: &Path, details: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(
            tokens::PANE_MARGIN_X as i8,
            tokens::SPACE_8 as i8,
        ))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = tokens::SPACE_4;
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(icons::FILE)
                        .font(theme::icon_font(tokens::ICON_SIZE, false))
                        .color(tokens::TEXT_SECONDARY),
                );
                ui.label(egui::RichText::new(name).text_style(theme::section()));
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Path").color(tokens::TEXT_SECONDARY));
                ui.add(egui::Label::new(path.display().to_string()).wrap());
            });
            details(ui);
        });
}
