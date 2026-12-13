//! The tags of an entity in the Inspector (REQ-EDITOR-077): each with a button that removes
//! it, and a field that adds one.

use vibe_scene::EntityData;

use super::{Action, Fields, TextTarget};

/// Draws the section of the tags of `entity`.
pub(super) fn show(fields: &mut Fields<'_>, ui: &mut egui::Ui, entity: &EntityData) {
    egui::CollapsingHeader::new("Tags")
        .default_open(true)
        .show(ui, |ui| {
            if !entity.tags.is_empty() {
                ui.horizontal_wrapped(|ui| tag_buttons(fields, ui, entity));
            }
            new_tag(fields, ui, entity);
        });
}

/// Each tag, as a button that removes it.
fn tag_buttons(fields: &mut Fields<'_>, ui: &mut egui::Ui, entity: &EntityData) {
    for tag in &entity.tags {
        tag_button(fields, ui, entity, tag);
    }
}

/// A tag, as a button that removes it.
fn tag_button(fields: &mut Fields<'_>, ui: &mut egui::Ui, entity: &EntityData, tag: &str) {
    let button = ui
        .small_button(format!("{tag}  x"))
        .accessible_name(format!("Remove the tag {tag}"));
    if button.clicked() {
        let action = Action::RemoveTag(entity.id, tag.to_owned());
        fields.actions.push(action);
    }
}

/// The field whose text becomes a new tag when it loses the focus, as by Enter.
fn new_tag(fields: &mut Fields<'_>, ui: &mut egui::Ui, entity: &EntityData) {
    ui.horizontal(|ui| {
        let label = ui.label("New tag");
        let id = ui.make_persistent_id("new_tag");
        fields
            .text_field(ui, id, "", TextTarget::NewTag(entity.id))
            .labelled_by(label.id);
    });
}
