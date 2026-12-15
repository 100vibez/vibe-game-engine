//! The primary button: the one action of a dialog that Enter takes, filled with
//! [`tokens::ACCENT_FILL`] (`docs/editor/design.md`, "One accent").
//!
//! Its fill keeps the contrast of its text in every state: hover draws an outline of the
//! accent instead of a lighter fill, which would take the text under 4.5:1, and pressing
//! darkens it towards [`tokens::SELECTION`].

use egui::{Response, Stroke, Ui};

use super::tokens::{ACCENT, ACCENT_FILL, FOCUS_RING_WIDTH, SELECTION, TEXT_PRIMARY};

/// How far a pressed primary button goes from [`ACCENT_FILL`] towards [`SELECTION`].
const PRESSED: f32 = 0.35;

/// Adds `button` as the primary button of the dialog in `ui`.
pub fn primary_button(ui: &mut Ui, button: egui::Button<'_>) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        let pressed = ACCENT_FILL.lerp_to_gamma(SELECTION, PRESSED);
        let states = [
            (&mut widgets.inactive, ACCENT_FILL, Stroke::NONE),
            (&mut widgets.hovered, ACCENT_FILL, Stroke::new(1.0, ACCENT)),
            (
                &mut widgets.active,
                pressed,
                Stroke::new(FOCUS_RING_WIDTH, ACCENT),
            ),
        ];
        for (state, fill, outline) in states {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = outline;
            state.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
        }
        ui.add(button)
    })
    .inner
}
