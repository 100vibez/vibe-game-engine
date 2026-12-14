//! The tags of an entity in the header of the Inspector (REQ-EDITOR-077, REQ-EDITOR-125):
//! each a chip with a button that removes it, and a short field that adds one.

use egui::Sense;
use vibe_scene::EntityData;

use super::{Action, Fields, TextTarget};
use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The height of a chip.
const CHIP_HEIGHT: f32 = 20.0;
/// The size of the icon that removes a tag.
const REMOVE_SIZE: f32 = 11.0;
/// The width of the field of a new tag.
const NEW_TAG_WIDTH: f32 = 96.0;

/// Draws the tags of `entity` under its name, with the field of a new tag after them.
pub(super) fn show(fields: &mut Fields<'_>, ui: &mut egui::Ui, entity: &EntityData) {
    ui.horizontal_wrapped(|ui| {
        ui.add_space(tokens::SPACE_24 + tokens::SPACE_16 - tokens::SPACE_2);
        ui.spacing_mut().item_spacing = egui::vec2(tokens::SPACE_4, tokens::SPACE_4);
        for tag in &entity.tags {
            chip(fields, ui, entity, tag);
        }
        new_tag(fields, ui, entity);
    });
}

/// A tag, as a chip with a button that removes it.
fn chip(fields: &mut Fields<'_>, ui: &mut egui::Ui, entity: &EntityData, tag: &str) {
    let font = egui::FontId::proportional(theme::SMALL_SIZE);
    let galley = ui
        .painter()
        .layout_no_wrap(tag.to_owned(), font, tokens::TEXT_PRIMARY);
    let width = tokens::SPACE_8 + galley.size().x + tokens::SPACE_4 + CHIP_HEIGHT;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, CHIP_HEIGHT), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CHIP_HEIGHT / 2.0, tokens::BG_RAISED);
    let text_at = egui::pos2(
        rect.left() + tokens::SPACE_8,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(text_at, galley, tokens::TEXT_PRIMARY);
    let remove = egui::Rect::from_min_size(
        egui::pos2(rect.right() - CHIP_HEIGHT, rect.top()),
        egui::Vec2::splat(CHIP_HEIGHT),
    );
    let response = ui
        .interact(
            remove,
            ui.scope_id().with(("remove tag", tag)),
            Sense::click(),
        )
        .accessible_name(format!("Remove the tag {tag}"));
    let colour = if response.hovered() {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    ui.painter().text(
        remove.center(),
        egui::Align2::CENTER_CENTER,
        icons::CLOSE,
        theme::icon_font(REMOVE_SIZE, false),
        colour,
    );
    if response.clicked() {
        let action = Action::RemoveTag(entity.id, tag.to_owned());
        fields.actions.push(action);
    }
}

/// The field whose text becomes a new tag when it loses the focus, as by Enter.
fn new_tag(fields: &mut Fields<'_>, ui: &mut egui::Ui, entity: &EntityData) {
    let id = ui.make_persistent_id("new_tag");
    ui.scope(|ui| {
        ui.set_max_width(NEW_TAG_WIDTH);
        ui.spacing_mut().interact_size.y = CHIP_HEIGHT;
        fields
            .text_field_with(ui, id, "", TextTarget::NewTag(entity.id), Some("+ Add tag"))
            .accessible_name("New tag");
    });
}
