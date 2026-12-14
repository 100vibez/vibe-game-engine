//! The fonts of the editor (issue #65, ADR-0037): Inter in three weights for the interface,
//! JetBrains Mono NL for the console, numbers and code, and the Phosphor icons in two weights.
//!
//! egui chooses no weight by itself, so each weight is a font family of its own. The icons are
//! families of their own too, never a fallback of text: Inter maps code points of the Private
//! Use Area where the icon font puts its icons, and the icon font maps a to z.

use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily};

const INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/Inter-Medium.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");
const JETBRAINS_MONO_NL: &[u8] = vibe_text::BUILTIN_FONT;
const PHOSPHOR: &[u8] = include_bytes!("../../../assets/icons/Phosphor.ttf");
const PHOSPHOR_FILL: &[u8] = include_bytes!("../../../assets/icons/Phosphor-Fill.ttf");

/// The name of the family of Inter Medium.
const MEDIUM: &str = "medium";
/// The name of the family of Inter SemiBold.
const SEMIBOLD: &str = "semibold";
/// The name of the family of the regular icons.
const ICONS: &str = "icons";
/// The name of the family of the filled icons.
const ICONS_FILL: &str = "icons-fill";

/// Inter Medium, for emphasis inside text.
#[must_use]
pub fn medium() -> FontFamily {
    FontFamily::Name(MEDIUM.into())
}

/// Inter SemiBold, for headers of sections and titles.
#[must_use]
pub fn semibold() -> FontFamily {
    FontFamily::Name(SEMIBOLD.into())
}

/// The regular icons: the default weight of an icon.
#[must_use]
pub fn icons() -> FontFamily {
    FontFamily::Name(ICONS.into())
}

/// The filled icons, at the same code points as [`icons`]: a state that is on, and solid
/// shapes such as folders.
#[must_use]
pub fn icons_fill() -> FontFamily {
    FontFamily::Name(ICONS_FILL.into())
}

/// The fonts of the editor, by family. egui's bundled fonts stay as a fallback of the families
/// of text, for the characters that Inter and JetBrains Mono NL do not have.
pub(super) fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        ("Inter", INTER_REGULAR),
        ("Inter Medium", INTER_MEDIUM),
        ("Inter SemiBold", INTER_SEMIBOLD),
        ("JetBrains Mono NL", JETBRAINS_MONO_NL),
        ("Phosphor", PHOSPHOR),
        ("Phosphor Fill", PHOSPHOR_FILL),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }
    let text_fallback = first_of(&mut fonts, FontFamily::Proportional, "Inter");
    first_of(&mut fonts, FontFamily::Monospace, "JetBrains Mono NL");
    for (family, first) in [(MEDIUM, "Inter Medium"), (SEMIBOLD, "Inter SemiBold")] {
        let mut list = vec![first.to_owned()];
        list.extend(text_fallback.iter().skip(1).cloned());
        fonts.families.insert(FontFamily::Name(family.into()), list);
    }
    for (family, font) in [(ICONS, "Phosphor"), (ICONS_FILL, "Phosphor Fill")] {
        fonts
            .families
            .insert(FontFamily::Name(family.into()), vec![font.to_owned()]);
    }
    fonts
}

/// Puts `font` first in `family`, and gives the family's list of fonts.
fn first_of(fonts: &mut FontDefinitions, family: FontFamily, font: &str) -> Vec<String> {
    let list = fonts.families.entry(family).or_default();
    list.insert(0, font.to_owned());
    list.clone()
}
