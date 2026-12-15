//! The footer of a page of the browser: at the left what the keys do, why the last action
//! failed, or the project that opens; at the right Cancel and the page's primary button.

use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{pos2, vec2, Align2, FontId, Galley, Rect, Stroke, Ui, UiBuilder, Vec2};

use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The height of the footer, in points.
pub(super) const HEIGHT: f32 = 56.0;
/// The least size of a button of the footer, in points.
pub(super) const BUTTON_SIZE: Vec2 = vec2(88.0, 28.0);

/// What a footer shows.
#[derive(Default)]
pub(super) struct Footer<'a> {
    /// What the keys of the page do.
    pub hint: &'a str,
    /// Why the last action failed; shown in place of the hint.
    pub error: Option<&'a str>,
    /// What runs in the background; shown with a spinner in place of the hint.
    pub busy: Option<&'a str>,
    /// The name of the primary button, if the page has one.
    pub primary: Option<&'a str>,
    pub primary_enabled: bool,
    /// The tooltip of the primary button while it is disabled.
    pub primary_disabled_reason: &'a str,
    /// Whether Cancel is shown: not in the welcome window, which has nothing to go back to.
    pub cancel: bool,
}

/// What was clicked in the footer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FooterClick {
    Primary,
    Cancel,
}

/// Draws `footer` in `rect`, with a line along its top.
pub(super) fn show(ui: &mut Ui, rect: Rect, footer: &Footer<'_>) -> Option<FooterClick> {
    let says_something = footer.error.is_some() || footer.busy.is_some() || !footer.hint.is_empty();
    if footer.primary.is_none() && !footer.cancel && !says_something {
        return None;
    }
    ui.painter().hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(1.0, tokens::LINE_SUBTLE),
    );
    let inner = rect.shrink2(vec2(tokens::SPACE_24, 0.0));
    let builder = UiBuilder::new()
        .max_rect(inner)
        .layout(egui::Layout::right_to_left(egui::Align::Center));
    let mut clicked = None;
    let buttons_left = ui
        .scope_builder(builder, |ui| {
            ui.spacing_mut().item_spacing.x = tokens::SPACE_8;
            if let Some(name) = footer.primary {
                let button = egui::Button::new(name).min_size(BUTTON_SIZE);
                let response = ui
                    .add_enabled_ui(footer.primary_enabled, |ui| {
                        theme::primary_button(ui, button)
                    })
                    .inner
                    .on_disabled_hover_text(footer.primary_disabled_reason);
                if response.clicked() {
                    clicked = Some(FooterClick::Primary);
                }
            }
            if footer.cancel
                && ui
                    .add(egui::Button::new("Cancel").min_size(BUTTON_SIZE))
                    .clicked()
            {
                clicked = Some(FooterClick::Cancel);
            }
            ui.min_rect().left()
        })
        .inner;
    let left = Rect::from_min_max(
        inner.min,
        pos2(buttons_left - tokens::SPACE_16, inner.bottom()),
    );
    status(ui, left, footer);
    clicked
}

/// The left of the footer: the spinner and what runs, the error, or the hint.
fn status(ui: &mut Ui, rect: Rect, footer: &Footer<'_>) {
    let font = FontId::proportional(theme::SMALL_SIZE);
    if let Some(busy) = footer.busy {
        let spinner = Rect::from_center_size(
            pos2(rect.left() + 7.0, rect.center().y),
            Vec2::splat(tokens::ICON_SIZE_SMALL),
        );
        ui.put(
            spinner,
            egui::Spinner::new()
                .size(tokens::ICON_SIZE_SMALL)
                .color(tokens::ACCENT),
        );
        let at = pos2(spinner.right() + tokens::SPACE_8, rect.center().y);
        text(ui, at, rect.right(), busy, font, tokens::TEXT_PRIMARY);
    } else if let Some(error) = footer.error {
        let icon_centre = pos2(rect.left() + 7.0, rect.center().y);
        ui.painter().text(
            icon_centre,
            Align2::CENTER_CENTER,
            icons::ERROR,
            theme::icon_font(tokens::ICON_SIZE_SMALL, true),
            tokens::STATE_ERROR,
        );
        let at = pos2(icon_centre.x + 7.0 + tokens::SPACE_6, rect.center().y);
        text(ui, at, rect.right(), error, font, tokens::STATE_ERROR);
    } else if !footer.hint.is_empty() {
        let at = pos2(rect.left(), rect.center().y);
        text(
            ui,
            at,
            rect.right(),
            footer.hint,
            font,
            tokens::TEXT_SECONDARY,
        );
    }
}

/// `line` from `left_centre`, cut at its end before `right`; the whole line is its
/// accessible name, and its tooltip when it is cut.
fn text(
    ui: &mut Ui,
    left_centre: egui::Pos2,
    right: f32,
    line: &str,
    font: FontId,
    colour: egui::Color32,
) {
    let galley = one_line(ui, line, font, colour, (right - left_centre.x).max(0.0));
    let rect = Align2::LEFT_CENTER.anchor_size(left_centre, galley.size());
    let cut = galley.elided;
    ui.painter().galley(rect.min, galley, colour);
    let response = ui.interact(
        rect,
        ui.scope_id().with(("footer", line)),
        egui::Sense::hover(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, line));
    if cut {
        response.on_hover_text(line);
    }
}

fn one_line(ui: &Ui, line: &str, font: FontId, colour: egui::Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(line.to_owned(), font, colour);
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}
