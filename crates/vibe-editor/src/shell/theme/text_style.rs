//! egui's style of text fields, from the tokens (ADR-0109; REQ-EDITOR-254): the text is
//! centred in the height of the field, and the field with the keyboard's focus has the ring
//! of the accent. Every text field of egui takes it, also a number field while it is typed
//! into.

use egui::class::HasClasses as _;
use egui::theme::{DefaultStyle, StyleProvider};
use egui::widget_style::{StyleArgs, TextEditStyle, WidgetState};
use egui::{Align2, Color32, Frame, Stroke, TextEdit};

use super::tokens::{ACCENT, FOCUS_RING_WIDTH};

/// The theme's style of text fields: egui's, with the text centred and the ring of the
/// accent around a focused field.
pub(super) struct TextFieldStyle;

impl StyleProvider<TextEditStyle> for TextFieldStyle {
    fn style(&mut self, args: &StyleArgs<'_>) -> TextEditStyle {
        let mut style: TextEditStyle = StyleProvider::style(&mut DefaultStyle, args);
        style.atom_layout.align2 = Some(Align2::LEFT_CENTER);
        let read_only = args.classes.has_class(&TextEdit::CLASS_READ_ONLY);
        let visuals = &args.style.visuals;
        let widget = visuals.widgets.state(args.state);
        let stroke = outline(args.state, read_only, widget.bg_stroke);
        let fill = if read_only {
            Color32::TRANSPARENT
        } else {
            visuals.text_edit_bg_color()
        };
        // Built again from the padding, so that the wider ring does not move the text.
        style.atom_layout.frame = Frame {
            fill,
            corner_radius: widget.corner_radius,
            inner_margin: args.style.spacing.button_padding.into(),
            ..Default::default()
        }
        .apply_stroke_and_expansion_without_layout_shift(stroke, widget.expansion);
        style
    }
}

/// The outline of a text field in `state`: the focus ring of the accent while it has the
/// focus (or is pressed), and else the outline of its state.
fn outline(state: WidgetState, read_only: bool, rest: Stroke) -> Stroke {
    if state == WidgetState::Active && !read_only {
        Stroke::new(FOCUS_RING_WIDTH, ACCENT)
    } else {
        rest
    }
}

/// Gives `ctx` the theme's style of text fields, in place of egui's.
pub(super) fn install(ctx: &egui::Context) {
    ctx.replace_widget_theme::<TextEditStyle>(TextFieldStyle);
}
