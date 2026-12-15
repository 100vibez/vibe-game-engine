//! The top bar of the editor (REQ-EDITOR-100, `docs/editor/design.md`, "Top bar and play
//! controls"): the editor's mark and the menus at the left, the play controls in the middle
//! of the window, and the open project, Build and Settings at the right.

mod play;
mod right;

use egui::{pos2, vec2, Align, Align2, Layout, Rect, Ui, UiBuilder};

use super::icons;
use super::theme::{self, tokens};
use super::EditorShell;

use right::RightClick;

/// The space kept free on each side of the play controls, in points.
const GROUP_MARGIN: f32 = tokens::SPACE_16;

/// The size of the editor's mark, in points.
const MARK_SIZE: f32 = tokens::ICON_SIZE_PLAY;

/// The frame of the top bar: [`tokens::BG_BASE`], with the inner margin of a pane at the left
/// and the right.
#[must_use]
pub(super) fn frame() -> egui::Frame {
    egui::Frame::new()
        .fill(tokens::BG_BASE)
        .inner_margin(egui::Margin::symmetric(tokens::SPACE_8 as i8, 0))
}

impl EditorShell {
    /// Draws the top bar into `ui`, whose rectangle is the whole bar, and does what was
    /// clicked in it.
    pub(super) fn top_bar(&mut self, ui: &mut Ui) {
        let bar = ui.max_rect();
        let group_left = bar.center().x - play::GROUP_WIDTH / 2.0;
        let right = Rect::from_min_max(
            pos2(group_left + play::GROUP_WIDTH + GROUP_MARGIN, bar.top()),
            bar.max,
        );
        let right_layout = Layout::right_to_left(Align::Center);
        let clicked = ui
            .scope_builder(
                UiBuilder::new().max_rect(right).layout(right_layout),
                |ui| self.right_side(ui),
            )
            .inner;
        let left = Rect::from_min_max(bar.min, pos2(group_left - GROUP_MARGIN, bar.bottom()));
        let left_layout = Layout::left_to_right(Align::Center);
        ui.scope_builder(UiBuilder::new().max_rect(left).layout(left_layout), |ui| {
            // The row of the menus starts as high as its buttons, so that they are centred.
            ui.spacing_mut().interact_size.y = tokens::ROW_HEIGHT;
            mark(ui);
            self.menu_bar(ui);
        });
        let action = play::show(ui, bar, group_left, &self.session);
        if let Some(action) = action {
            // Which input played or stopped the game, for the log.
            log::info!("{action:?}: its button in the top bar was clicked");
            self.perform(ui.ctx(), action);
        }
        match clicked {
            Some(RightClick::Build) => self.perform(ui.ctx(), super::actions::Action::Build),
            Some(RightClick::ShowProgress) => self.notifications.request_task_list(),
            None => {}
        }
    }
}

/// The editor's mark, in the accent, before the menus.
fn mark(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(MARK_SIZE, MARK_SIZE), egui::Sense::hover());
    let font = theme::icon_font(MARK_SIZE, true);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icons::VIEWPORT,
        font,
        tokens::ACCENT,
    );
    ui.add_space(tokens::SPACE_4);
}

/// The style of the menus of the bar: buttons of a row's height without a frame, which take
/// the colour of hover under the pointer and of a pressed button while their menu is open.
pub(super) fn menu_bar_style(style: &mut egui::Style) {
    egui::containers::menu::menu_style(style);
    style.spacing.button_padding = vec2(tokens::SPACE_8, tokens::SPACE_4);
    style.spacing.interact_size.y = tokens::ROW_HEIGHT;
    style.spacing.item_spacing.x = 0.0;
    style.visuals.widgets.open.weak_bg_fill = tokens::BG_ACTIVE;
}
