//! The names of components and of their fields as the Inspector writes them: words, not the
//! identifiers of the code (REQ-EDITOR-120).
//!
//! `emissive_intensity` is shown as "Emissive Intensity", `DirectionalLight` as "Directional
//! Light". A short word that is an abbreviation is written in capitals: `ao_strength` is
//! "AO Strength", `ev100` is "EV100".

/// The words that are abbreviations, written in capitals.
const ABBREVIATIONS: [&str; 8] = ["ao", "ev100", "fov", "hdr", "id", "rgb", "ui", "uv"];

/// Choices whose words alone would not say what they are, or would be long: the kinds of a
/// rigid body, the shapes of a collider made from a model or from points, the falloff
/// of fog, what a scene takes from its project, and a tone curve whose name is not words.
const CHOICES: [(&str, &str); 11] = [
    ("AsProject", "As the project"),
    ("AgX", "AgX"),
    ("NewEachFrame", "New each frame"),
    ("KinematicPositionBased", "Kinematic (position)"),
    ("KinematicVelocityBased", "Kinematic (velocity)"),
    ("ModelTriMesh", "Model (triangles)"),
    ("ModelConvexHull", "Model (convex hull)"),
    ("TriMesh", "Triangles"),
    ("TriMeshAsGiven", "Triangles (as given)"),
    ("ConvexHull", "Convex hull"),
    ("ExponentialSquared", "Exponential²"),
];

/// A choice of a list as the Inspector shows it (REQ-EDITOR-213): in words, or as
/// [`CHOICES`] names it.
#[must_use]
pub(super) fn choice_words(choice: &str) -> String {
    CHOICES
        .iter()
        .find(|(name, _)| *name == choice)
        .map_or_else(|| words(choice), |(_, shown)| (*shown).to_owned())
}

/// The words of an identifier in snake case or in Pascal case, each with a capital.
#[must_use]
pub(super) fn words(identifier: &str) -> String {
    // The components of the physics in 2D: `RigidBody2d` is "Rigid Body 2D" (ADR-0112).
    let stem = identifier.strip_suffix("2d");
    if let Some(stem) = stem.filter(|stem| stem.ends_with(|c: char| c.is_ascii_alphabetic())) {
        return format!("{} 2D", words(stem));
    }
    let mut out = String::with_capacity(identifier.len() + 4);
    for word in split(identifier) {
        if !out.is_empty() {
            out.push(' ');
        }
        push_word(&mut out, &word);
    }
    if out.is_empty() {
        return identifier.to_owned();
    }
    out
}

/// The words of `identifier`: split at `_`, `-` and spaces, and where a capital starts a word
/// in Pascal case. A run of capitals is one word: `UIText` is "UI" and "Text".
fn split(identifier: &str) -> Vec<String> {
    let chars: Vec<char> = identifier.chars().collect();
    let mut words = Vec::new();
    let mut word = String::new();
    for (index, &c) in chars.iter().enumerate() {
        if matches!(c, '_' | '-' | ' ') {
            words.extend(take(&mut word));
            continue;
        }
        if index > 0 && starts_word(&chars, index) {
            words.extend(take(&mut word));
        }
        word.push(c);
    }
    words.extend(take(&mut word));
    words
}

/// Whether the capital at `index` starts a new word: after a small letter, or as the last
/// capital of a run that a small letter follows.
fn starts_word(chars: &[char], index: usize) -> bool {
    let c = chars[index];
    if !c.is_uppercase() {
        return false;
    }
    let before = chars[index - 1];
    let after = chars.get(index + 1).copied();
    before.is_lowercase()
        || before.is_ascii_digit()
        || (before.is_uppercase() && after.is_some_and(char::is_lowercase))
}

fn take(word: &mut String) -> Option<String> {
    (!word.is_empty()).then(|| std::mem::take(word))
}

/// Appends `word` with a capital, or all in capitals when it is an abbreviation.
fn push_word(out: &mut String, word: &str) {
    if ABBREVIATIONS.contains(&word.to_lowercase().as_str()) {
        out.push_str(&word.to_uppercase());
        return;
    }
    let mut chars = word.chars();
    if let Some(first) = chars.next() {
        out.extend(first.to_uppercase());
        out.push_str(chars.as_str());
    }
}

#[cfg(test)]
mod tests {
    use super::{choice_words, words};

    #[test]
    fn req_editor_213_choices_are_words() {
        assert_eq!(
            choice_words("KinematicPositionBased"),
            "Kinematic (position)"
        );
        assert_eq!(
            choice_words("KinematicVelocityBased"),
            "Kinematic (velocity)"
        );
        assert_eq!(choice_words("ModelTriMesh"), "Model (triangles)");
        assert_eq!(choice_words("ModelConvexHull"), "Model (convex hull)");
        assert_eq!(choice_words("Dynamic"), "Dynamic");
        assert_eq!(choice_words("TopLeft"), "Top Left");
        assert_eq!(choice_words("point"), "Point");
        // REQ-RND-119, criterion 5: the names of the tone curves.
        assert_eq!(choice_words("AgX"), "AgX");
        assert_eq!(choice_words("ACES"), "ACES");
        assert_eq!(choice_words("AsProject"), "As the project");
    }

    #[test]
    fn req_editor_120_snake_case_becomes_words() {
        assert_eq!(words("emissive_intensity"), "Emissive Intensity");
        assert_eq!(words("base_color_texture"), "Base Color Texture");
        assert_eq!(words("max"), "Max");
        assert_eq!(words("half_extents"), "Half Extents");
    }

    #[test]
    fn req_phys_007_a_component_of_2d_ends_in_2d() {
        assert_eq!(words("Collider2d"), "Collider 2D");
        assert_eq!(words("RigidBody2d"), "Rigid Body 2D");
        assert_eq!(words("CollisionGroups2d"), "Collision Groups 2D");
        assert_eq!(words("2d"), "2d");
    }

    #[test]
    fn req_editor_120_pascal_case_becomes_words() {
        assert_eq!(words("DirectionalLight"), "Directional Light");
        assert_eq!(words("RigidBody"), "Rigid Body");
        assert_eq!(words("TextOnScreen"), "Text On Screen");
        assert_eq!(words("UIText"), "UI Text");
        assert_eq!(words("Health"), "Health");
    }

    #[test]
    fn req_editor_120_abbreviations_are_capitals() {
        assert_eq!(words("ao_strength"), "AO Strength");
        assert_eq!(words("ev100"), "EV100");
        assert_eq!(words("fov"), "FOV");
        assert_eq!(words("shadow_distance"), "Shadow Distance");
    }

    #[test]
    fn req_editor_120_odd_names_are_kept_readable() {
        assert_eq!(words(""), "");
        assert_eq!(words("_"), "_");
        assert_eq!(words("a__b"), "A B");
        assert_eq!(words("x2"), "X2");
    }
}
