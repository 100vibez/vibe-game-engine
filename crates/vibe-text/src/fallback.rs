//! The order in which fonts replace each other, the same on every machine.

use cosmic_text::Fallback;
use unicode_script::Script;

use crate::BUILTIN_FAMILY;

/// After the family that a text asks for, the built-in font, then every other loaded font in
/// the order of loading. The lists of the shaping library depend on the operating system,
/// which would make the same text look different on other machines.
pub(crate) struct EngineFallback;

impl Fallback for EngineFallback {
    fn common_fallback(&self) -> &[&'static str] {
        &[BUILTIN_FAMILY]
    }

    fn forbidden_fallback(&self) -> &[&'static str] {
        &[]
    }

    fn script_fallback(&self, _script: Script, _locale: &str) -> &[&'static str] {
        &[]
    }
}
