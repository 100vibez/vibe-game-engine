//! The toolbar of the Assets pane: Import, the search field and the filter by kind at the
//! left; at the right the size of the tiles, grid or list, and Refresh.

use egui::Ui;

use super::kind::KindFilter;
use super::widgets::{
    icon_button, menu_item, pill, segmented, text_button, Segment, ICON_BUTTON_WIDTH,
};
use super::{search_field, Action, ViewMode, CARD_SIZES};
use crate::shell::icons;
use crate::shell::theme::tokens;

/// The width of the size slider, in points.
const SLIDER_WIDTH: f32 = 84.0;
/// The widest and narrowest the search field becomes, in points.
const SEARCH_WIDTH: std::ops::RangeInclusive<f32> = 120.0..=260.0;

/// What the toolbar changes.
pub(super) struct Choices<'a> {
    pub search: &'a mut String,
    pub filter: &'a mut KindFilter,
    pub view: &'a mut ViewMode,
    /// The size of a tile's card, in points.
    pub card: &'a mut f32,
}

/// Draws the toolbar over the width of `ui`.
pub(super) fn show(ui: &mut Ui, choices: &mut Choices<'_>, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.set_height(tokens::ROW_HEIGHT);
        ui.spacing_mut().item_spacing.x = tokens::SPACE_6;
        let tip = "Copy files into the folder shown";
        if text_button(ui, icons::IMPORT, "Import", tip).clicked() {
            actions.push(Action::RequestImport);
        }
        let right_width =
            SLIDER_WIDTH + 2.0 * ICON_BUTTON_WIDTH + ICON_BUTTON_WIDTH + 4.0 * tokens::SPACE_6;
        let pill_width = 130.0;
        let free = ui.available_width() - right_width - pill_width;
        let search = free.clamp(*SEARCH_WIDTH.start(), *SEARCH_WIDTH.end());
        search_field::show(ui, choices.search, search);
        filter(ui, choices.filter);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, icons::REFRESH, "Refresh").clicked() {
                actions.push(Action::Refresh);
            }
            view_toggle(ui, choices);
            size_slider(ui, choices.card);
        });
    });
}

/// The pill of the filter by kind, which opens the menu of kinds.
fn filter(ui: &mut Ui, filter: &mut KindFilter) {
    let active = *filter != KindFilter::All;
    let response = pill(ui, icons::FILTER, filter.label(), active);
    egui::Popup::menu(&response).show(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for choice in KindFilter::ALL {
            let (glyph, colour) = match choice {
                KindFilter::All => (icons::FILTER, tokens::TEXT_SECONDARY),
                KindFilter::Only(kind) => (kind.icon(), kind.colour()),
            };
            if menu_item(ui, glyph, colour, choice.label(), *filter == choice).clicked() {
                *filter = choice;
                ui.close();
            }
        }
    });
}

/// Grid or list. Choosing the grid while the tiles are too small for one makes them the
/// smallest size of the grid.
fn view_toggle(ui: &mut Ui, choices: &mut Choices<'_>) {
    let segments = [
        Segment {
            glyph: icons::GRID_VIEW,
            name: "Grid",
        },
        Segment {
            glyph: icons::LIST_VIEW,
            name: "List",
        },
    ];
    let shown = ViewMode::shown(*choices.view, *choices.card);
    let chosen = usize::from(shown == ViewMode::List);
    match segmented(ui, &segments, chosen) {
        Some(0) => {
            *choices.view = ViewMode::Grid;
            *choices.card = choices.card.max(ViewMode::SMALLEST_GRID_CARD);
        }
        Some(_) => *choices.view = ViewMode::List,
        None => {}
    }
}

/// The slider of the size of the tiles. Under the smallest size of the grid it shows the list.
fn size_slider(ui: &mut Ui, card: &mut f32) {
    let slider = egui::Slider::new(card, CARD_SIZES).show_value(false);
    ui.add_sized([SLIDER_WIDTH, tokens::ROW_HEIGHT], slider)
        .on_hover_text("Size of the tiles; the smallest sizes show a list");
}
