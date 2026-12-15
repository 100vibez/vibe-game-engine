//! The theme of the editor (`docs/editor/design.md`, "Design language"; ADR-0037): the tokens
//! of its colours and sizes, its type and its icon fonts, and egui's style made from them.
//!
//! [`install_theme`] gives a context the theme, so that every widget the panes draw takes it:
//! buttons, fields, check boxes, drop-downs, menus, scroll bars, separators, the selection and
//! the focus ring. A pane that paints by itself names a token of [`tokens`], never a colour.
//!
//! The drop-down, the check box and the buttons of dialogs are the theme's own widgets
//! ([`drop_down`], [`check_box`], [`button`]): every pane uses them, never egui's combo box
//! or check box (ADR-0080). Every text field takes the theme's style of text fields, and
//! [`TextField`] cuts a text too long for its field with an ellipsis (ADR-0109).

mod button;
mod check_box;
mod contrast;
mod drop_down;
mod fonts;
mod scroll_fade;
mod style;
mod text_field;
mod text_style;
pub mod tokens;

pub use button::{
    button, button_row, dialog_frame, dialog_title, field_button, primary_pressed_fill, ButtonKind,
    DIALOG_BUTTON_HEIGHT, DIALOG_WIDTH,
};
use check_box::paint_tick;
pub use check_box::{check_box, check_box_text};
pub use contrast::contrast_ratio;
pub use drop_down::{choose, drop_down, drop_down_item, drop_down_with_room};
pub use fonts::{icons, icons_fill, medium, semibold};
pub use scroll_fade::{fades, paint_scroll_fades, FADE_HEIGHT};
pub use style::{section, BODY_SIZE, HEADING_SIZE, MONO_SIZE, SMALL_SIZE};
pub use text_field::{middle_ellipsis, Cut, TextField};

/// Gives `ctx` the editor's fonts and style.
///
/// egui's bundled fonts stay as a fallback of the families of text, for the characters that
/// the editor's fonts do not have. The fonts are in use from the next frame on.
pub fn install_theme(ctx: &egui::Context) {
    ctx.set_fonts(fonts::definitions());
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, style::apply);
    text_style::install(ctx);
}

/// The font of an icon of `size` points, regular or filled.
#[must_use]
pub fn icon_font(size: f32, filled: bool) -> egui::FontId {
    let family = if filled { icons_fill() } else { icons() };
    egui::FontId::new(size, family)
}
