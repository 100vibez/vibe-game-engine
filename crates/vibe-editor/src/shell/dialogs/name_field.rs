//! What the dialogs that ask for the name of a file or of a folder have in common: the field,
//! the reason why the name cannot be, and the two buttons.

use egui::RichText;

use crate::shell::theme::{self, tokens, ButtonKind};

const CANCEL: &str = "Cancel";

/// What the person chose.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Chosen {
    /// To take the name.
    Take,
    Cancel,
}

/// A name that is typed.
pub(super) struct NameField {
    pub(super) text: String,
    had_focus: bool,
}

impl NameField {
    pub(super) fn new(text: String) -> Self {
        Self {
            text,
            had_focus: false,
        }
    }

    /// Draws the field with `ending` after it. The text is selected at first, so that typing
    /// replaces it. `label` is the name of the field for a screen reader.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, label: &str, ending: &str) -> egui::Response {
        let id = ui.scope_id().with("name_field");
        let response = ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                show_ending(ui, ending);
                theme::TextField::new(&mut self.text).id(id).show(ui)
            })
            .inner
        });
        let response = response.inner.accessible_name(label);
        if !std::mem::replace(&mut self.had_focus, true) {
            response.request_focus();
            select_all(ui, id, self.text.chars().count());
        }
        response
    }

    /// Draws the reason why the name cannot be, and the buttons: `verb`, which cannot be used
    /// then, and Cancel. `response` is that of the field, in which Enter takes the name too.
    pub(super) fn choose(
        &self,
        ui: &mut egui::Ui,
        response: &egui::Response,
        problem: Option<&str>,
        verb: &str,
    ) -> Option<Chosen> {
        // Its line is there without a problem too, so that the buttons stay where they are.
        ui.colored_label(tokens::STATE_ERROR, problem.unwrap_or(" "));
        let kind = if problem.is_some() || self.text.is_empty() {
            ButtonKind::PrimaryOff
        } else {
            ButtonKind::Primary
        };
        let right = [(verb, kind), (CANCEL, ButtonKind::Secondary)];
        let clicked = theme::button_row(ui, &[], &right);
        if clicked == Some(CANCEL) {
            return Some(Chosen::Cancel);
        }
        let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if entered {
            // The dialog can stay, with the reason.
            response.request_focus();
        }
        let is_asked = clicked.is_some() || entered;
        (is_asked && !self.text.is_empty()).then_some(Chosen::Take)
    }
}

/// Draws what stands after the field. Nothing takes no room, so that the field has all of it.
fn show_ending(ui: &mut egui::Ui, ending: &str) {
    if !ending.is_empty() {
        let ending = RichText::new(ending).color(tokens::TEXT_SECONDARY);
        ui.add(egui::Label::new(ending).selectable(false));
    }
}

/// Selects the whole name.
fn select_all(ui: &egui::Ui, id: egui::Id, length: usize) {
    use egui::text::{CCursor, CCursorRange};
    let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    let all = CCursorRange::two(CCursor::new(0), CCursor::new(length));
    state.cursor.set_char_range(Some(all));
    state.store(ui.ctx(), id);
}
