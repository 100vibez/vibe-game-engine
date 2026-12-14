//! The fonts of the editor (issue #65): Inter for the interface, JetBrains Mono NL for the
//! console, numbers and code.

use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily};

const INTER: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const JETBRAINS_MONO_NL: &[u8] = vibe_text::BUILTIN_FONT;

/// Makes the editor's fonts the first choice of `ctx`.
///
/// egui's bundled fonts stay as a fallback for the characters these two do not have.
pub fn install_fonts(ctx: &egui::Context) {
    if std::env::var_os("MOCK_OLD").is_none() {
        super::theme::install(ctx);
        return;
    }
    let mut fonts = FontDefinitions::default();
    for (name, bytes, family) in [
        ("Inter", INTER, FontFamily::Proportional),
        (
            "JetBrains Mono NL",
            JETBRAINS_MONO_NL,
            FontFamily::Monospace,
        ),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, name.to_owned());
    }
    ctx.set_fonts(fonts);
}
