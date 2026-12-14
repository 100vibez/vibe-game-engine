//! How a scene tab is drawn in each of its states (REQ-EDITOR-160, REQ-EDITOR-161), with the
//! tokens of the theme.

use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align2, Color32, CornerRadius, Galley, Painter, Rect, Response, RichText, Stroke, Ui};

use super::{close_rect, SceneTab, ICON_GAP, PADDING_LEFT};
use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The height of the line of the accent along the top of the active tab, in points.
const ACCENT_LINE: f32 = tokens::SPACE_2;
/// The radius of the dot of a scene with unsaved changes, in points.
const DOT_RADIUS: f32 = 3.5;
/// How much lighter than `bg.active` the close button is while it is pressed: it sits on a
/// tab of `bg.hover`, so hover is `bg.active` and pressed a step lighter.
const PRESSED_LIGHTEN: f32 = 0.3;

/// What the right end of a tab shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Marker {
    /// Nothing: an inactive tab with nothing to lose, not under the pointer.
    None,
    /// The dot of a scene that would lose changes if it were closed.
    Unsaved,
    /// The close button.
    Close,
}

/// The state of a tab and of its close button, as far as it shows.
pub(super) struct Look {
    active: bool,
    hovered: bool,
    pressed: bool,
    focused: bool,
    marker: Marker,
    close_hovered: bool,
    close_pressed: bool,
    close_focused: bool,
}

impl Look {
    /// The look of `tab`, whose body and close button answered `body` and `close`. A
    /// disabled tab shows no hover; egui fades all of it.
    pub(super) fn of(ui: &Ui, body: &Response, close: &Response, tab: &SceneTab) -> Self {
        let enabled = ui.is_enabled();
        let hovered = enabled && body.contains_pointer();
        let close_focused = close.has_focus();
        let marker = if hovered || close_focused {
            Marker::Close
        } else if tab.unsaved {
            Marker::Unsaved
        } else if tab.info.active {
            Marker::Close
        } else {
            Marker::None
        };
        Self {
            active: tab.info.active,
            hovered,
            pressed: enabled && body.is_pointer_button_down_on(),
            focused: body.has_focus(),
            marker,
            close_hovered: enabled && close.hovered(),
            close_pressed: enabled && close.is_pointer_button_down_on(),
            close_focused,
        }
    }

    /// The colour of the icon, the name and the dot.
    fn text_colour(&self) -> Color32 {
        if self.active || self.hovered {
            tokens::TEXT_PRIMARY
        } else {
            tokens::TEXT_SECONDARY
        }
    }
}

/// The corners of a tab: rounded at its top, square where it meets the strip.
fn top_corners() -> CornerRadius {
    CornerRadius {
        nw: tokens::RADIUS_MENU,
        ne: tokens::RADIUS_MENU,
        sw: 0,
        se: 0,
    }
}

/// `name` on one line, cut with an ellipsis at `width`, in the colour the painter gives it.
pub(super) fn name_galley(ui: &Ui, name: &str, width: f32) -> Arc<Galley> {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let mut job = LayoutJob::single_section(
        name.to_owned(),
        TextFormat::simple(font, Color32::PLACEHOLDER),
    );
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

/// Paints the tab in `rect` with its icon, `name` and the marker at its right end.
pub(super) fn tab(ui: &Ui, rect: Rect, look: &Look, name: Arc<Galley>) {
    let painter = ui.painter();
    background(painter, rect, look);
    let colour = look.text_colour();
    let icon_left = rect.left() + PADDING_LEFT;
    painter.text(
        egui::pos2(icon_left, rect.center().y),
        Align2::LEFT_CENTER,
        icons::SCENE,
        theme::icon_font(tokens::ICON_SIZE, false),
        colour,
    );
    let name_left = icon_left + tokens::ICON_SIZE + ICON_GAP;
    let top = rect.center().y - name.size().y / 2.0;
    painter.galley(egui::pos2(name_left, top), name, colour);
    marker(painter, close_rect(rect), look);
    if look.focused {
        let ring = Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT);
        painter.rect_stroke(rect, top_corners(), ring, egui::StrokeKind::Inside);
    }
}

/// The active tab is [`tokens::BG_PANEL`] under a line of [`tokens::ACCENT`] that follows its
/// rounded top. Another tab has no fill, [`tokens::BG_HOVER`] under the pointer and
/// [`tokens::BG_ACTIVE`] while pressed.
fn background(painter: &Painter, rect: Rect, look: &Look) {
    if look.active {
        // One outline cut in two, so that the line follows the rounded corners and the two
        // never overlap, which would show through while play mode fades the tabs.
        let line = rect.with_max_y(rect.top() + ACCENT_LINE);
        let body = rect.with_min_y(line.bottom());
        painter
            .with_clip_rect(line)
            .rect_filled(rect, top_corners(), tokens::ACCENT);
        painter
            .with_clip_rect(body)
            .rect_filled(rect, top_corners(), tokens::BG_PANEL);
        return;
    }
    let fill = if look.pressed {
        tokens::BG_ACTIVE
    } else if look.hovered {
        tokens::BG_HOVER
    } else {
        return;
    };
    painter.rect_filled(rect, top_corners(), fill);
}

/// The dot of unsaved changes, or the close button in its state, in the square `rect`.
fn marker(painter: &Painter, rect: Rect, look: &Look) {
    match look.marker {
        Marker::None => {}
        Marker::Unsaved => {
            painter.circle_filled(rect.center(), DOT_RADIUS, look.text_colour());
        }
        Marker::Close => close_button(painter, rect, look),
    }
}

fn close_button(painter: &Painter, rect: Rect, look: &Look) {
    let fill = if look.close_pressed {
        Some(tokens::BG_ACTIVE.lerp_to_gamma(tokens::TEXT_DISABLED, PRESSED_LIGHTEN))
    } else if look.close_hovered {
        Some(tokens::BG_ACTIVE)
    } else {
        None
    };
    if let Some(fill) = fill {
        painter.rect_filled(rect, tokens::RADIUS_FIELD, fill);
    }
    let colour = if fill.is_some() {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    let font = theme::icon_font(tokens::ICON_SIZE_SMALL, false);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icons::CLOSE,
        font,
        colour,
    );
    if look.close_focused {
        let ring = Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT);
        painter.rect_stroke(rect, tokens::RADIUS_FIELD, ring, egui::StrokeKind::Inside);
    }
}

/// The tooltip of a tab: its whole name, which the tab may cut, and its file, or that it has
/// none yet; and whether it has unsaved changes.
pub(super) fn tooltip(ui: &mut Ui, name: &str, path: Option<&str>, unsaved: bool) {
    ui.label(RichText::new(name).color(tokens::TEXT_PRIMARY));
    let file = match path {
        Some(path) => RichText::new(path).monospace(),
        None => RichText::new("Not saved to a file yet"),
    };
    ui.label(file.color(tokens::TEXT_SECONDARY));
    if unsaved {
        ui.label(RichText::new("Unsaved changes").color(tokens::TEXT_SECONDARY));
    }
}
