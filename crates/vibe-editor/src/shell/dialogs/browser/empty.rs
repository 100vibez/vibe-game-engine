//! The page of the recent projects while there are none (REQ-EDITOR-201, criterion 8).

use egui::{pos2, vec2, Align2, Rect, Ui, UiBuilder};

use super::footer::{self, Footer, FooterClick};
use super::{BrowserAction, BrowserState, Page};
use crate::shell::icons;
use crate::shell::theme::{self, tokens, ButtonKind};

/// The radius of the circle behind the icon, in points.
const CIRCLE_RADIUS: f32 = 28.0;
/// About the width of Open Other... and of New Project..., to centre the two.
const BUTTON_WIDTH: f32 = 108.0;

/// An icon in a circle, what to do, and the two ways to a project.
pub(super) fn show(
    ui: &mut Ui,
    body: Rect,
    footer_rect: Rect,
    state: &mut BrowserState,
) -> Option<BrowserAction> {
    let centre = pos2(body.center().x, body.top() + body.height() * 0.32);
    let painter = ui.painter();
    painter.circle_filled(centre, CIRCLE_RADIUS, tokens::BG_RAISED);
    painter.text(
        centre,
        Align2::CENTER_CENTER,
        icons::PROJECT,
        theme::icon_font(28.0, false),
        tokens::TEXT_SECONDARY,
    );
    let below = Rect::from_center_size(
        pos2(centre.x, centre.y + CIRCLE_RADIUS + 70.0),
        vec2(body.width(), 120.0),
    );
    let builder = UiBuilder::new()
        .max_rect(below)
        .layout(egui::Layout::top_down(egui::Align::Center));
    let mut action = None;
    ui.scope_builder(builder, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_6;
        ui.label(egui::RichText::new("No recent projects").heading());
        let hint = "Create a project, or open one from its folder.";
        ui.label(egui::RichText::new(hint).color(tokens::TEXT_SECONDARY));
        ui.add_space(tokens::SPACE_12);
        action = buttons(ui, state);
    });
    let footer = Footer {
        cancel: !state.welcome,
        ..Footer::default()
    };
    if footer::show(ui, footer_rect, &footer) == Some(FooterClick::Cancel) {
        action = Some(BrowserAction::Close);
    }
    action
}

/// Open Other... and New Project..., centred.
fn buttons(ui: &mut Ui, state: &mut BrowserState) -> Option<BrowserAction> {
    let mut action = None;
    let width = 2.0 * BUTTON_WIDTH + tokens::SPACE_8;
    ui.allocate_ui(vec2(width, theme::DIALOG_BUTTON_HEIGHT), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::SPACE_8;
            if theme::button(ui, "Open Other...", ButtonKind::Secondary).clicked() {
                action = Some(BrowserAction::OpenOther);
            }
            if theme::button(ui, "New Project...", ButtonKind::Primary).clicked() {
                state.show_page(Page::Create);
            }
        });
    });
    action
}
