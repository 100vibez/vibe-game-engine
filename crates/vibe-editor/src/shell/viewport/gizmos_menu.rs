//! The Gizmos menu of the viewport's controls: which groups of markers are shown, and the size
//! of their icons, kept in the preferences (REQ-EDITOR-158).

use egui::{Popup, RichText, Ui};

use crate::preferences::{IconSize, MarkerGroup};
use crate::session::EditorSession;
use crate::shell::hierarchy::Kind;
use crate::shell::icons;
use crate::shell::theme::tokens::{TEXT_PRIMARY, TEXT_SECONDARY};
use crate::shell::theme::{self, icon_font, SMALL_SIZE};

use super::widgets::{icon_menu_button, Named};

/// The width of the menu.
const MENU_WIDTH: f32 = 200.0;
/// The size of the icon of a group in the menu.
const GROUP_ICON_SIZE: f32 = 16.0;

/// The button of the Gizmos menu, and its menu.
pub(super) fn button(ui: &mut Ui, session: &mut EditorSession) {
    let named = Named {
        name: "Gizmos",
        tooltip: "Gizmos: the markers of lights, cameras and what else draws nothing",
    };
    let none = session.preferences.markers.shows_none();
    let colour = if none { TEXT_SECONDARY } else { TEXT_PRIMARY };
    let response = icon_menu_button(ui, (icons::MARKERS, colour), named);
    Popup::menu(&response)
        .width(MENU_WIDTH)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| contents(ui, session));
}

/// The groups of markers, each with a check box and the icon of its kind, and the sizes of
/// the icons. Also the part of the View menu that holds them when the pane is narrow. A choice
/// is saved with the preferences at once.
pub(super) fn contents(ui: &mut Ui, session: &mut EditorSession) {
    let before = session.preferences.markers.clone();
    choices(ui, session);
    if session.preferences.markers != before {
        if let Err(error) = session.save_preferences() {
            log::warn!("The choice of markers is not saved: {error}");
        }
    }
}

fn choices(ui: &mut Ui, session: &mut EditorSession) {
    heading(ui, "Markers");
    let markers = &mut session.preferences.markers;
    for group in MarkerGroup::ALL {
        let mut shown = markers.shows(group);
        if group_row(ui, group, &mut shown) {
            markers.set_shown(group, shown);
        }
    }
    ui.separator();
    heading(ui, "Icon size");
    ui.horizontal(|ui| {
        for size in IconSize::ALL {
            if ui
                .selectable_label(markers.size == size, size.name())
                .clicked()
            {
                markers.size = size;
            }
        }
    });
}

/// A small heading of a part of the menu.
fn heading(ui: &mut Ui, text: &str) {
    let text = RichText::new(text).size(SMALL_SIZE).color(TEXT_SECONDARY);
    ui.add(egui::Label::new(text).selectable(false));
}

/// The row of a group: its check box, the icon of its kind in the kind's colour, and its
/// name, which turns the box over too. Returns whether it was turned over.
fn group_row(ui: &mut Ui, group: MarkerGroup, shown: &mut bool) -> bool {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let boxed = theme::check_box(ui, shown, group.name(), false).clicked();
        let kind = kind_of(group);
        let icon = RichText::new(kind.icon().to_string())
            .font(icon_font(GROUP_ICON_SIZE, false))
            .color(kind.colour());
        ui.add(egui::Label::new(icon).selectable(false));
        let name = egui::Label::new(group.name())
            .selectable(false)
            .sense(egui::Sense::click());
        let named = ui.add(name).clicked();
        if named {
            *shown = !*shown;
        }
        boxed || named
    })
    .inner
}

/// The kind whose icon and colour stand for a group in the menu.
fn kind_of(group: MarkerGroup) -> Kind {
    match group {
        MarkerGroup::Lights => Kind::Lamp,
        MarkerGroup::Cameras => Kind::Camera,
        MarkerGroup::Audio => Kind::Sound,
        MarkerGroup::Triggers => Kind::Trigger,
        MarkerGroup::Probes => Kind::Probe,
        MarkerGroup::Other => Kind::Empty,
    }
}
