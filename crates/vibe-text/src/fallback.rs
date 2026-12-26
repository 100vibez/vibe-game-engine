//! The order in which fonts replace each other, the same on every machine.

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use cosmic_text::Fallback;
use unicode_script::Script;

use crate::BUILTIN_FAMILY;

/// After the family that a text asks for, the built-in font, then every other font in the
/// order in which the fonts were added. The lists of the shaping library depend on the
/// operating system, which would make the same text look different on other machines.
///
/// The library walks the families of this list in their order, and takes of each the faces
/// in the weight of the text. Without the list it takes the faces in the order of the places
/// that they have in its database, which is not the order of adding after a file with several
/// faces, and a face with "Emoji" in its name before all others. That is still the order of
/// the faces of other weights, which it tries when no face of the list has the character.
pub(crate) struct EngineFallback {
    families: Vec<&'static str>,
}

impl EngineFallback {
    /// `added` are the families of the fonts that were added, in the order of adding.
    pub(crate) fn new(added: &[&'static str]) -> Self {
        let mut families = vec![BUILTIN_FAMILY];
        let others = added.iter().filter(|family| **family != BUILTIN_FAMILY);
        families.extend(others);
        Self { families }
    }
}

impl Fallback for EngineFallback {
    fn common_fallback(&self) -> &[&'static str] {
        &self.families
    }

    fn forbidden_fallback(&self) -> &[&'static str] {
        &[]
    }

    fn script_fallback(&self, _script: Script, _locale: &str) -> &[&'static str] {
        &[]
    }
}

/// A family name that lives as long as the program, which is what the shaping library takes
/// in its list of replacements. Each name is kept once, so what is kept grows with the
/// number of different families that a program adds, not with the number of times.
pub(crate) fn kept(family: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(name) = names.get(family) {
        return name;
    }
    let name: &'static str = Box::leak(family.to_string().into_boxed_str());
    names.insert(name);
    name
}
