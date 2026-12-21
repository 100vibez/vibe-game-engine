//! Full folder names (REQ-EDITOR-294). Paint outside the tree clip without creating a
//! second focus target or intercepting clicks meant for the row.

use egui::{Id, Key, LayerId, Modifiers, Order, Rect, Response, Ui};

use crate::shell::theme::tokens;

#[derive(Clone, Copy)]
struct Row<'a> {
    id: Id,
    rect: Rect,
    name: &'a str,
    truncated: bool,
}

pub(super) struct Disclosure<'a> {
    id: Id,
    state: State,
    hover: Option<Row<'a>>,
    focus: Option<Row<'a>>,
}

#[derive(Clone, Copy, Default)]
struct State {
    hover: Option<Id>,
    focus: Option<Id>,
    keyboard: bool,
    dismissed: bool,
    offset: f32,
    showing: bool,
    previous_focus: Option<Id>,
}

impl<'a> Disclosure<'a> {
    pub(super) fn observe(&mut self, response: &Response, name: &'a str, truncated: bool) {
        let row = Row {
            id: response.id,
            rect: response.rect,
            name,
            truncated,
        };
        if response.container_contains_pointer() {
            self.hover = Some(row);
        }
        if response.has_focus() {
            self.focus = Some(row);
        }
    }

    // egui removes focus on Escape before rendering. Restore it before asking the
    // rows which one has focus, even if Escape followed Tab on consecutive frames.
    pub(super) fn begin(ui: &Ui) -> Self {
        let id = ui.make_persistent_id("folder_disclosure");
        let mut state = ui.data(|d| d.get_temp::<State>(id)).unwrap_or_default();
        if state.showing && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if let Some(focus) = state.previous_focus {
                ui.memory_mut(|m| m.request_focus(focus));
            }
            state.dismissed = true;
        }
        Self {
            id,
            state,
            hover: None,
            focus: None,
        }
    }

    pub(super) fn show(mut self, ui: &Ui) {
        let row = self
            .active()
            .filter(|r| r.truncated && !self.state.dismissed);
        self.state.showing = row.is_some();
        self.state.previous_focus = ui.memory(|m| m.focused());
        if let Some(row) = row {
            paint(ui, row, &mut self.state);
        }
        ui.data_mut(|d| d.insert_temp(self.id, self.state));
    }

    // A stationary pointer must not hide a newly focused name, and vice versa.
    fn active(&mut self) -> Option<Row<'a>> {
        let state = &mut self.state;
        let hover = self.hover.map(|r| r.id);
        let focus = self.focus.map(|r| r.id);
        let entered = hover.is_some() && state.hover != hover;
        let focused = focus.is_some() && state.focus != focus;
        if entered || focused {
            state.keyboard = focused;
            state.dismissed = false;
            state.offset = 0.0;
        }
        state.hover = hover;
        state.focus = focus;
        if state.keyboard {
            self.focus.or(self.hover)
        } else {
            self.hover.or(self.focus)
        }
    }
}

/// Prefer the side of the tree, then the space below or above the row. When no
/// side can hold the name, use the whole window and allow scrolling.
fn position(screen: Rect, row: Rect, size: egui::Vec2) -> egui::Pos2 {
    let right = row.right() + tokens::SPACE_8;
    let below = row.bottom() + tokens::SPACE_8;
    let above = row.top() - tokens::SPACE_8 - size.y;
    let y = if right + size.x <= screen.right() {
        row.center().y - size.y / 2.0
    } else if below + size.y <= screen.bottom() {
        below
    } else {
        above
    };
    egui::pos2(right, y).min(screen.max - size).max(screen.min)
}

fn paint(ui: &Ui, row: Row<'_>, state: &mut State) {
    let screen = ui.ctx().content_rect().shrink(tokens::SPACE_8);
    if !screen.is_positive() {
        return;
    }
    let painter = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, row.id));
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = screen.width().min(320.0);
    let galley = painter.layout(row.name.to_owned(), font, tokens::TEXT_PRIMARY, width);
    let size = galley.size().min(screen.size());
    let pos = position(screen, row.rect, size);
    let rect = Rect::from_min_size(pos, size);
    let border = egui::Stroke::new(1.0, tokens::LINE_STRONG);
    painter.rect(
        rect.expand(tokens::SPACE_6),
        tokens::RADIUS_MENU,
        tokens::BG_RAISED,
        border,
        egui::StrokeKind::Inside,
    );
    let max = galley.size().y - size.y;
    if max > 0.0 {
        scroll(ui, row.id, state, size.y, max);
        let thumb = size.y * size.y / galley.size().y;
        let top = pos.y + (size.y - thumb) * state.offset / max;
        painter.vline(
            rect.right() + 3.0,
            top..=top + thumb,
            (2.0, tokens::TEXT_SECONDARY),
        );
    } else {
        state.offset = 0.0;
    }
    let origin = pos - egui::vec2(0.0, state.offset);
    painter
        .with_clip_rect(rect)
        .galley(origin, galley, tokens::TEXT_PRIMARY);
}

fn scroll(ui: &Ui, id: Id, state: &mut State, height: f32, max: f32) {
    ui.input_mut(|input| {
        if state.hover == Some(id) {
            state.offset -= std::mem::take(&mut input.smooth_scroll_delta.y);
        }
        if state.focus == Some(id) {
            if input.consume_key(Modifiers::NONE, Key::PageDown) {
                state.offset += height * 0.8;
            }
            if input.consume_key(Modifiers::NONE, Key::PageUp) {
                state.offset -= height * 0.8;
            }
        }
        state.offset = state.offset.clamp(0.0, max);
    });
}
