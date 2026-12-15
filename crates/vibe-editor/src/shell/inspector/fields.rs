//! The fields of the selected entities, and the changes made in them this frame: the number
//! and text fields that every section uses.

use std::ops::RangeInclusive;

use uuid::Uuid;

use super::several::{Mixed, View};
use super::{add, components, header, transform};
use super::{Action, InspectorState, NumberChange, TextBuffer, TextTarget};
use crate::session::EditorSession;
use crate::shell::theme::tokens;

/// What a field shows for a value in which the selected entities differ.
pub(super) const MIXED: &str = "—";
/// The narrowest that a number field is drawn, in points.
const MIN_NUMBER_WIDTH: f32 = 16.0;

/// The fields of the selected entities, and the changes made in them this frame.
pub(super) struct Fields<'a> {
    pub(super) state: &'a mut InspectorState,
    pub(super) actions: &'a mut Vec<Action>,
    /// What the fields read besides the entities: the component types, the other entities
    /// of the scene and the assets of the project. Changes go through `actions`.
    pub(super) session: &'a EditorSession,
    /// The entities that a change goes to: the one shown, or each of several.
    pub(super) targets: Vec<Uuid>,
    /// Where the selected entities differ.
    pub(super) mixed: &'a Mixed,
    /// Whether the search shows every row of the section being drawn: it finds its title.
    pub(super) whole_section: bool,
    /// How deep the rows being drawn are inside a value with fields of its own.
    pub(super) indent: usize,
}

/// How a number field takes its value.
#[derive(Clone)]
pub(super) struct NumberSpec {
    /// How much the value changes per point of drag.
    pub(super) speed: f64,
    /// The values that can be set. A value outside that the scene already has stays until
    /// the user changes it.
    pub(super) range: RangeInclusive<f64>,
    /// Whether the selected entities differ in the value: the field shows [`MIXED`].
    pub(super) mixed: bool,
    /// The width of the field, or the rest of the row.
    pub(super) width: Option<f32>,
    /// Whether the field is joined at its left to a mark, such as the letter of an axis:
    /// its left corners are square.
    pub(super) joined: bool,
    /// The decimals that the field shows, the same for every number of its row
    /// (REQ-EDITOR-216); or egui's choice, for a whole number.
    pub(super) decimals: Option<usize>,
}

impl NumberSpec {
    /// A field that drags by `speed` per point, for any value.
    pub(super) fn new(speed: f64) -> Self {
        Self {
            speed,
            range: f64::NEG_INFINITY..=f64::INFINITY,
            mixed: false,
            width: None,
            joined: false,
            decimals: None,
        }
    }

    pub(super) fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.range = range;
        self
    }

    pub(super) fn mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
    }

    pub(super) fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub(super) fn joined(mut self) -> Self {
        self.joined = true;
        self
    }

    /// Shows the decimals that the numbers of a row of `values` need: see
    /// [`row_decimals`].
    pub(super) fn decimals_for(mut self, values: &[f64]) -> Self {
        self.decimals = Some(row_decimals(values));
        self
    }
}

/// The fewest decimals that a real number is shown with.
const FEWEST_DECIMALS: usize = 1;
/// The most decimals that a number is shown with; the field has the whole value.
const MOST_DECIMALS: usize = 3;

/// The decimals of a row of numbers: as many as the number that needs the most, from 1 to
/// 3 (REQ-EDITOR-216). They follow the values, never the width of the fields.
pub(super) fn row_decimals(values: &[f64]) -> usize {
    // The scales of 0, 1 and 2 decimals; a value that none of them holds takes the most.
    const SCALES: [f64; MOST_DECIMALS] = [1.0, 10.0, 100.0];
    let needed = |value: f64| {
        let tolerance = value.abs().max(1.0) * 1e-6;
        SCALES
            .iter()
            .position(|scale| ((value * scale).round() / scale - value).abs() <= tolerance)
            .unwrap_or(MOST_DECIMALS)
    };
    let most = values.iter().map(|value| needed(*value)).max();
    most.unwrap_or(FEWEST_DECIMALS)
        .clamp(FEWEST_DECIMALS, MOST_DECIMALS)
}

impl<'a> Fields<'a> {
    pub(super) fn new(
        state: &'a mut InspectorState,
        actions: &'a mut Vec<Action>,
        session: &'a EditorSession,
        view: &'a View,
    ) -> Self {
        Self {
            state,
            actions,
            session,
            targets: view.ids(),
            mixed: &view.mixed,
            whole_section: true,
            indent: 0,
        }
    }

    /// The header of the selection, then its sections in a scroll area.
    pub(super) fn view(&mut self, ui: &mut egui::Ui, view: &View) {
        header::show(self, ui, view);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                // The fields have an id per entity: an unfinished edit never moves to
                // another.
                ui.push_id(view.shown.id, |ui| self.sections(ui, view));
            });
    }

    /// The sections of the selection, then Add Component for one entity.
    fn sections(&mut self, ui: &mut egui::Ui, view: &View) {
        transform::show(self, ui, view);
        components::show(self, ui, view);
        if !view.is_several() {
            add::show(self, ui, view.shown.id);
        }
        ui.add_space(tokens::SPACE_16);
    }

    /// The one entity shown, when one is selected.
    pub(super) fn one(&self) -> Option<Uuid> {
        match self.targets.as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    /// A number field as `spec` says, which is dragged or typed into, named `name` for
    /// assistive technology. Returns `None` when the value did not change.
    pub(super) fn number_with<N: egui::emath::Numeric>(
        &mut self,
        ui: &mut egui::Ui,
        value: &mut N,
        spec: &NumberSpec,
        name: &str,
    ) -> Option<NumberChange> {
        let mut field = egui::DragValue::new(value)
            .speed(spec.speed)
            .range(spec.range.clone())
            .clamp_existing_to_range(false)
            .update_while_editing(false);
        if spec.mixed {
            field = field.custom_formatter(|_, _| MIXED.to_owned());
        } else if let Some(decimals) = spec.decimals {
            field = field.custom_formatter(move |value, _| format!("{value:.decimals$}"));
        }
        let width = spec
            .width
            .unwrap_or_else(|| ui.available_width())
            .max(MIN_NUMBER_WIDTH);
        let response = ui
            .scope(|ui| {
                input_look(ui, spec.joined);
                ui.add_sized([width, tokens::FIELD_HEIGHT], field)
            })
            .inner
            .accessible_name(name);
        self.number_change(&response)
    }

    /// The change that a response of a number field made, with the drag it belongs to.
    pub(super) fn number_change(&mut self, response: &egui::Response) -> Option<NumberChange> {
        if response.drag_started() {
            self.state.drag = Some(Uuid::new_v4());
        }
        if !response.changed() {
            return None;
        }
        let drag = if response.dragged() {
            self.state.drag
        } else {
            None
        };
        Some(NumberChange { drag })
    }

    /// The change of `value` by a drag on `response`, a mark or a name beside a number
    /// field, as a drag on the field: `spec.speed` per point, a tenth of it with Shift.
    pub(super) fn drag_by(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        value: &mut f64,
        spec: &NumberSpec,
    ) -> Option<NumberChange> {
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let start_id = response.id.with("drag start");
        if response.drag_started() {
            self.state.drag = Some(Uuid::new_v4());
            let start = if value.is_finite() { *value } else { 0.0 };
            ui.data_mut(|data| data.insert_temp(start_id, (start, 0.0_f64)));
        }
        let delta = f64::from(response.drag_delta().x);
        if !response.dragged() || delta == 0.0 {
            return None;
        }
        let slow = ui.input(|input| input.modifiers.shift);
        let speed = if slow { spec.speed / 10.0 } else { spec.speed };
        // The value follows the whole drag from its start, so that small moves add up.
        let (start, moved) = ui
            .data(|data| data.get_temp(start_id))
            .unwrap_or((*value, 0.0));
        let moved = moved + delta * speed;
        ui.data_mut(|data| data.insert_temp(start_id, (start, moved)));
        let new = (start + moved).clamp(*spec.range.start(), *spec.range.end());
        // As on the field: no more decimals than the speed shows.
        #[allow(clippy::cast_possible_truncation)]
        let decimals = (-spec.speed.log10()).ceil().max(0.0) as i32;
        let step = 10f64.powi(decimals);
        *value = (new * step).round() / step;
        Some(NumberChange {
            drag: self.state.drag,
        })
    }

    /// A one-line text field whose text is applied to `target` when it loses the focus.
    pub(super) fn text_field(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        current: &str,
        target: TextTarget,
    ) -> egui::Response {
        self.text_field_with(ui, id, current, target, None)
    }

    /// A [`Self::text_field`] that shows `hint` while it is empty, as for a mixed text.
    pub(super) fn text_field_with(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        current: &str,
        target: TextTarget,
        hint: Option<&str>,
    ) -> egui::Response {
        let editing = self.state.text.as_ref().filter(|buffer| buffer.id == id);
        let mut text = editing.map_or_else(|| current.to_owned(), |buffer| buffer.text.clone());
        let mut field = egui::TextEdit::singleline(&mut text)
            .id(id)
            .desired_width(f32::INFINITY)
            .min_size(egui::vec2(0.0, tokens::FIELD_HEIGHT))
            .align(egui::Align2::LEFT_CENTER);
        if let Some(hint) = hint {
            field = field.hint_text(hint);
        }
        let response = ui.add(field);
        if response.lost_focus() {
            let buffer = self.state.text.take().filter(|buffer| buffer.id == id);
            let cancelled = ui.input(|input| input.key_pressed(egui::Key::Escape));
            if let (Some(buffer), false) = (buffer, cancelled) {
                self.actions.push(Action::CommitText(buffer.target, text));
            }
        } else if response.has_focus() {
            self.keep_text(id, text, target);
        }
        response
    }

    /// Keeps the text being typed into the field `id`, for `target`.
    fn keep_text(&mut self, id: egui::Id, text: String, target: TextTarget) {
        let target = match self.state.text.take() {
            // Keep the entity the text was first typed for.
            Some(buffer) if buffer.id == id => buffer.target,
            // The focus came here from a field drawn below this one, which loses it later in
            // this frame and would find no text: apply its text now.
            Some(buffer) => {
                self.actions
                    .push(Action::CommitText(buffer.target, buffer.text));
                target
            }
            None => target,
        };
        self.state.text = Some(TextBuffer { id, text, target });
        self.state.text_drawn = true;
    }
}

/// Number fields look like text fields: inset in [`tokens::BG_INPUT`]. A field joined to a
/// mark at its left has square corners there.
pub(super) fn input_look(ui: &mut egui::Ui, joined: bool) {
    // The number has the whole field: narrow fields of vectors still show it.
    ui.spacing_mut().button_padding.x = tokens::SPACE_2;
    ui.spacing_mut().interact_size.x = MIN_NUMBER_WIDTH;
    let widgets = &mut ui.visuals_mut().widgets;
    for visuals in [&mut widgets.inactive, &mut widgets.hovered] {
        visuals.weak_bg_fill = tokens::BG_INPUT;
        visuals.bg_fill = tokens::BG_INPUT;
    }
    if joined {
        for visuals in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            visuals.corner_radius.nw = 0;
            visuals.corner_radius.sw = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::row_decimals;

    #[test]
    fn req_editor_216_decimals_of_a_row() {
        assert_eq!(row_decimals(&[0.0, 1.5, -16.25]), 2);
        assert_eq!(row_decimals(&[1.0, 1.0, 1.0]), 1);
        assert_eq!(row_decimals(&[0.123_456]), 3);
        assert_eq!(row_decimals(&[100_000.0]), 1);
        assert_eq!(row_decimals(&[0.1 + 0.2]), 1);
        assert_eq!(row_decimals(&[]), 1);
    }
}
