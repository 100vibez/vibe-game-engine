//! PROTOTYPE (issue #661): the top bar with the play controls, the status bar and a toast.

use egui::{Align, Color32, FontId, Layout, Sense, Stroke, Ui, UiBuilder};

use super::theme::{self, ic};
use super::EditorShell;
use crate::session::EditorSession;

impl EditorShell {
    pub(super) fn top_bar(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        ui.horizontal(|ui| {
            ui.set_min_height(28.0);
            ui.label(theme::icon_fill(ic::APP, 18.0, theme::ACCENT));
            ui.add_space(2.0);
            self.menu_bar(ui);
        });
        let centre = egui::Rect::from_center_size(full.center(), egui::vec2(150.0, 28.0));
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(centre)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| play_controls(ui, &mut self.session),
        );
        let right = egui::Rect::from_min_max(egui::pos2(centre.right(), full.top()), full.max);
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(right)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                super::proto::icon_button(ui, ic::SETTINGS, false, "Settings");
                let build = egui::Button::new(theme::icon_text(
                    ic::BUILD,
                    "Build",
                    12.5,
                    theme::TEXT_2,
                    theme::TEXT,
                ))
                .fill(theme::BG_RAISED)
                .min_size(egui::vec2(0.0, 26.0));
                ui.add(build).on_hover_text("Build the game (Ctrl+B)");
                ui.add_space(8.0);
                if let Some(project) = &self.session.project {
                    ui.label(
                        egui::RichText::new(project.name())
                            .color(theme::TEXT_2)
                            .size(12.0),
                    );
                    ui.label(theme::icon(ic::PROJECT, 14.0, theme::TEXT_3));
                }
            },
        );
    }
}

fn play_controls(ui: &mut Ui, session: &mut EditorSession) {
    let state = session.play_state();
    let playing = !state.is_editing() || session.game_running();
    super::proto::segmented(ui, |ui| {
        let play = play_button(ui, ic::PLAY, playing, theme::OK, "Play (F5)");
        if play.clicked() && !playing {
            session.play();
        }
        play_button(ui, ic::PAUSE, state.is_paused(), theme::TEXT, "Pause (F6)");
        play_button(ui, ic::STEP, false, theme::TEXT, "Step one frame (F7)");
        let stop = play_button(ui, ic::STOP, false, theme::TEXT, "Stop (Shift+F5)");
        if stop.clicked() && playing {
            session.stop();
        }
    });
}

fn play_button(ui: &mut Ui, glyph: char, on: bool, colour: Color32, tip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(30.0, 24.0), Sense::click());
    let fill = if on {
        theme::PLAY
    } else if response.hovered() {
        theme::BG_HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 4, fill);
    let colour = if on { theme::BG_BASE } else { colour };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        glyph.to_string(),
        FontId::new(15.0, theme::icons_fill()),
        colour,
    );
    response.on_hover_text(tip)
}

/// The status bar: the last message on the left; work in progress, notifications and the
/// counts on the right.
pub(super) fn status_bar(ui: &mut Ui, session: &EditorSession) {
    ui.horizontal(|ui| {
        ui.set_min_height(20.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(theme::icon(ic::SUCCESS, 13.0, theme::OK));
        ui.label(egui::RichText::new("Ready").size(11.5).color(theme::TEXT_2));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.label(theme::icon(ic::NOTIFICATIONS, 13.0, theme::TEXT_2))
                .on_hover_text("Notifications");
            let camera = session.camera.position();
            let small = |t: String| egui::RichText::new(t).size(11.5).color(theme::TEXT_2);
            ui.label(small(format!(
                "{:.1}, {:.1}, {:.1}",
                camera.x, camera.y, camera.z
            )));
            ui.label(theme::icon(ic::CAMERA, 12.0, theme::TEXT_3));
            let entities = session.active_document().map_or(0, |d| d.entities.len());
            let selected = session.selection().len();
            ui.label(small(format!("{selected} of {entities} selected")));
            if std::env::var_os("MOCK_PROGRESS").is_some() {
                progress(ui);
            }
        });
    });
}

/// A task in progress: its stage, a bar, the time and a cancel button (mock values).
fn progress(ui: &mut Ui) {
    ui.label(theme::icon(ic::CLOSE, 12.0, theme::TEXT_2))
        .on_hover_text("Cancel");
    ui.label(egui::RichText::new("0:41").size(11.5).color(theme::TEXT_2));
    let (rect, _) = ui.allocate_exact_size(egui::vec2(140.0, 4.0), Sense::hover());
    ui.painter().rect_filled(rect, 2, theme::BG_HOVER);
    let mut done = rect;
    done.set_width(rect.width() * 0.47);
    ui.painter().rect_filled(done, 2, theme::ACCENT);
    ui.label(
        egui::RichText::new("Compiling the game  112 / 240")
            .size(11.5)
            .color(theme::TEXT),
    );
    ui.label(theme::icon(ic::BUSY, 13.0, theme::ACCENT));
}

/// A notification in the lower right corner (mock).
pub(super) fn toast(ctx: &egui::Context) {
    if std::env::var_os("MOCK_TOAST").is_none() {
        return;
    }
    egui::Area::new(egui::Id::new("toast"))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -40.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(theme::BG_RAISED)
                .stroke(Stroke::new(1.0, theme::LINE_STRONG))
                .corner_radius(8)
                .shadow(ui.visuals().popup_shadow)
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(300.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::icon_fill(ic::SUCCESS, 18.0, theme::OK));
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(
                                egui::RichText::new("The game was built")
                                    .font(FontId::new(12.5, theme::semibold())),
                            );
                            ui.label(
                                egui::RichText::new("Build/Demo · 1 min 12 s · Show in folder")
                                    .size(11.5)
                                    .color(theme::TEXT_2),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                            ui.label(theme::icon(ic::CLOSE, 12.0, theme::TEXT_3));
                        });
                    });
                });
        });
}
