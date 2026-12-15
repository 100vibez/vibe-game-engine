//! What the markers of the viewport show: the groups of entities that have them and the size
//! of their icons, chosen in the Gizmos menu of the viewport (REQ-EDITOR-158).

use serde::{Deserialize, Serialize};

/// A group of the entities that get a marker in the viewport, which the Gizmos menu shows or
/// hides as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MarkerGroup {
    /// Lights and skies.
    Lights,
    /// Cameras.
    Cameras,
    /// Sources and listeners of sound.
    Audio,
    /// Colliders that are sensors: they report what enters them.
    Triggers,
    /// Reflection probes.
    Probes,
    /// Every other entity that draws nothing.
    Other,
}

impl MarkerGroup {
    /// Every group, in the order of the menu.
    pub const ALL: [Self; 6] = [
        Self::Lights,
        Self::Cameras,
        Self::Audio,
        Self::Triggers,
        Self::Probes,
        Self::Other,
    ];

    /// The name of the group in the menu.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Lights => "Lights",
            Self::Cameras => "Cameras",
            Self::Audio => "Audio",
            Self::Triggers => "Triggers",
            Self::Probes => "Probes",
            Self::Other => "Other",
        }
    }
}

/// How large the icons of the markers are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum IconSize {
    /// Three quarters of the medium size.
    Small,
    /// The size of the design: a disc of 11 points around an icon of 14 when near.
    #[default]
    Medium,
    /// A third larger than the medium size.
    Large,
}

impl IconSize {
    /// Every size, in the order of the menu.
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    /// The name of the size in the menu.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }

    /// How much larger than the medium size it is.
    #[must_use]
    pub fn factor(self) -> f32 {
        match self {
            Self::Small => 0.75,
            Self::Medium => 1.0,
            Self::Large => 4.0 / 3.0,
        }
    }
}

/// Which groups of markers the viewport shows, and the size of their icons. A value that is
/// missing from the file of the preferences takes its default: every group shown, medium.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MarkerPreferences {
    /// The groups that are hidden. Kept as a list of what is hidden so that a group that a
    /// later editor adds is shown.
    pub hidden: Vec<MarkerGroup>,
    /// The size of the icons.
    pub size: IconSize,
}

impl Default for MarkerPreferences {
    fn default() -> Self {
        Self {
            hidden: Vec::new(),
            size: IconSize::Medium,
        }
    }
}

impl MarkerPreferences {
    /// Whether the markers of `group` are shown.
    #[must_use]
    pub fn shows(&self, group: MarkerGroup) -> bool {
        !self.hidden.contains(&group)
    }

    /// Shows or hides the markers of `group`.
    pub fn set_shown(&mut self, group: MarkerGroup, shown: bool) {
        self.hidden.retain(|hidden| *hidden != group);
        if !shown {
            self.hidden.push(group);
        }
    }

    /// Whether no group is shown.
    #[must_use]
    pub fn shows_none(&self) -> bool {
        MarkerGroup::ALL.iter().all(|group| !self.shows(*group))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_158_every_group_is_shown_at_medium_size_by_default() {
        let markers = MarkerPreferences::default();
        assert!(MarkerGroup::ALL.iter().all(|group| markers.shows(*group)));
        assert_eq!(markers.size, IconSize::Medium);
        let read: MarkerPreferences = serde_json::from_str("{}").expect("an empty object");
        assert_eq!(read, markers);
    }

    #[test]
    fn req_editor_158_a_group_is_hidden_and_shown_again() {
        let mut markers = MarkerPreferences::default();
        markers.set_shown(MarkerGroup::Lights, false);
        markers.set_shown(MarkerGroup::Lights, false);
        assert!(!markers.shows(MarkerGroup::Lights));
        assert_eq!(markers.hidden, [MarkerGroup::Lights]);
        markers.set_shown(MarkerGroup::Lights, true);
        assert!(markers.shows(MarkerGroup::Lights));
        assert!(!markers.shows_none());
        for group in MarkerGroup::ALL {
            markers.set_shown(group, false);
        }
        assert!(markers.shows_none());
    }

    #[test]
    fn req_editor_158_the_choices_are_written_by_name() {
        let markers = MarkerPreferences {
            hidden: vec![MarkerGroup::Audio, MarkerGroup::Other],
            size: IconSize::Large,
        };
        let text = serde_json::to_string(&markers).expect("written");
        assert_eq!(text, r#"{"hidden":["Audio","Other"],"size":"Large"}"#);
        let read: MarkerPreferences = serde_json::from_str(&text).expect("read");
        assert_eq!(read, markers);
    }
}
