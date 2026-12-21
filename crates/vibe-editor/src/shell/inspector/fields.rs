//! The fields of the selected entities, and the changes made in them this frame: the number
//! and text fields that every section uses.

use std::ops::RangeInclusive;

use uuid::Uuid;

use super::drag::{self, Rate};
use super::several::{Mixed, View};
use super::{add, components, header, numbers, transform};
use super::{Action, InspectorState, NumberChange, TextBuffer, TextTarget};
use crate::session::EditorSession;
use crate::shell::theme::{self, tokens};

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
    /// How much the value changes per point of drag (REQ-EDITOR-272).
    pub(super) rate: Rate,
    /// The size that the fields of a row drag by: the largest of its numbers, so that the
    /// fields of a vector drag alike. `None` for the value of the field.
    pub(super) size: Option<f64>,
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
    /// A vector with a suffix fills the space up to the unit column.
    pub(super) has_unit: bool,
    /// A transform component widened for editing still has single precision on disk.
    pub(super) single_precision: bool,
    /// The most decimals that the field shows: [`numbers::REAL_DECIMALS`] for a real number
    /// and none for a whole number unless set (REQ-EDITOR-216).
    pub(super) decimals: Option<usize>,
}

impl NumberSpec {
    /// A field that drags at `rate`, for any value.
    pub(super) fn new(rate: Rate) -> Self {
        Self {
            rate,
            size: None,
            range: f64::NEG_INFINITY..=f64::INFINITY,
            mixed: false,
            width: None,
            joined: false,
            has_unit: false,
            single_precision: false,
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
        let width = spec.width.unwrap_or_else(|| ui.available_width()).max(1.0);
        let size = egui::vec2(width, tokens::FIELD_HEIGHT);
        // The number at the left of its field, as the text of every field (REQ-EDITOR-216).
        let layout =
            egui::Layout::left_to_right(egui::Align::Center).with_main_align(egui::Align::Min);
        let response = ui
            .allocate_ui_with_layout(size, layout, |ui| {
                input_look(ui, spec);
                let field = numbers::drag_value(ui, value, spec, width).min_size(size);
                let response = ui.add(field);
                if response.clicked() && !spec.mixed {
                    numbers::select_all_decimals(ui, &response, value.to_f64());
                }
                response
            })
            .inner
            .accessible_name(name);
        if !spec.mixed {
            let stored = value.to_f64();
            let text = if spec.single_precision {
                #[allow(clippy::cast_possible_truncation)]
                let component = stored as f32;
                numbers::hover(component)
            } else {
                numbers::hover(stored)
            };
            response.clone().on_hover_text(text);
        }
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
    /// field, as a drag on the field (REQ-EDITOR-272).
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
        let precise_id = response.id.with("precise value");
        if response.drag_started() {
            self.state.drag = Some(Uuid::new_v4());
            let start = if value.is_finite() { *value } else { 0.0 };
            ui.data_mut(|data| data.insert_temp(precise_id, start));
        }
        // The value follows the whole drag, so that small moves add up.
        let precise = ui.data(|data| data.get_temp(precise_id)).unwrap_or(*value);
        let size = spec.size.unwrap_or(precise);
        let per_point = drag::per_point(ui, response.id, spec.rate, size, response.dragged());
        let delta = f64::from(response.drag_delta().x);
        if !response.dragged() || delta == 0.0 {
            return None;
        }
        let speed = per_point * ui.input(|input| drag::factor(input.modifiers));
        let precise = precise + delta * speed;
        ui.data_mut(|data| data.insert_temp(precise_id, precise));
        let new = precise.clamp(*spec.range.start(), *spec.range.end());
        // As on the field: no more decimals than the speed shows.
        #[allow(clippy::cast_possible_truncation)]
        let decimals = (-speed.log10()).ceil().max(0.0) as i32;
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
        let mut field = theme::TextField::new(&mut text).id(id);
        if let Some(hint) = hint {
            field = field.hint(hint);
        }
        let response = field.show(ui);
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

/// Number fields look like text fields: inset in [`tokens::BG_INPUT`], with their text at
/// the left, as far in as the text of a text field; a field that shares its row with others,
/// as of a vector, has less room at its ends. A field joined to a mark at its left has square
/// corners there.
pub(super) fn input_look(ui: &mut egui::Ui, spec: &NumberSpec) {
    let joined = spec.joined;
    if joined || spec.width.is_some() {
        ui.spacing_mut().button_padding.x = numbers::VECTOR_PADDING;
    }
    let width = spec.width.unwrap_or(MIN_NUMBER_WIDTH);
    ui.spacing_mut().interact_size.x = MIN_NUMBER_WIDTH.min(width);
    if width < MIN_NUMBER_WIDTH {
        ui.spacing_mut().button_padding.x = 0.;
        ui.style_mut().override_font_id =
            Some(egui::FontId::proportional(width.min(theme::SMALL_SIZE)));
    }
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
