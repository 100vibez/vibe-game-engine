//! What the picture of the viewport shows: the lit scene or a view of the renderer's work
//! (REQ-EDITOR-145).

use vibe_renderer::{DebugVisualization, RenderConfig, SunShadows};

/// What the picture of the viewport shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    /// The scene as a game draws it.
    #[default]
    Lit,
    /// The distance of each pixel.
    Depth,
    /// Which cascade of the sun's shadows covers each pixel.
    ShadowCascades,
    /// How often each pixel is drawn.
    Overdraw,
}

impl ViewMode {
    /// Every mode, in the order of the menu.
    pub const ALL: [Self; 4] = [Self::Lit, Self::Depth, Self::ShadowCascades, Self::Overdraw];

    /// The name of the mode.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Lit => "Lit",
            Self::Depth => "Depth",
            Self::ShadowCascades => "Shadow Cascades",
            Self::Overdraw => "Overdraw",
        }
    }

    /// What the mode shows, for its tooltip.
    #[must_use]
    pub fn hint(self) -> &'static str {
        match self {
            Self::Lit => "The scene as the game draws it",
            Self::Depth => "The distance of each pixel: near is bright",
            Self::ShadowCascades => "Which cascade of the sun's shadows covers each pixel",
            Self::Overdraw => "How often each pixel is drawn: more is brighter",
        }
    }

    fn debug_view(self) -> Option<DebugVisualization> {
        match self {
            Self::Lit => None,
            Self::Depth => Some(DebugVisualization::Depth),
            Self::ShadowCascades => Some(DebugVisualization::ShadowCascades),
            Self::Overdraw => Some(DebugVisualization::Overdraw),
        }
    }

    /// Why the mode cannot be drawn with `config`, the render settings of the project; `None`
    /// when it can.
    #[must_use]
    pub fn unavailable(self, config: &RenderConfig) -> Option<&'static str> {
        let no_sun_shadows = config.sun_shadows == SunShadows::None;
        (self == Self::ShadowCascades && no_sun_shadows)
            .then_some("The project's render settings have no shadows of the sun")
    }

    /// `config` with this mode: the same settings, showing the mode's view in place of the
    /// picture. A mode that cannot be drawn leaves it as it is.
    #[must_use]
    pub fn applied_to(self, mut config: RenderConfig) -> RenderConfig {
        if self.unavailable(&config).is_none() {
            config.debug.mode = self.debug_view();
        }
        config
    }
}

#[cfg(test)]
mod tests {
    use vibe_renderer::{QualityTier, SunShadows};

    use super::*;

    #[test]
    fn req_editor_145_a_mode_shows_its_view_and_changes_nothing_else() {
        let config = RenderConfig {
            sun_shadows: SunShadows::of(QualityTier::High),
            ..RenderConfig::default()
        };
        assert_eq!(ViewMode::Lit.applied_to(config.clone()), config);
        for mode in [
            ViewMode::Depth,
            ViewMode::ShadowCascades,
            ViewMode::Overdraw,
        ] {
            let mut applied = mode.applied_to(config.clone());
            assert_eq!(applied.debug.mode, mode.debug_view(), "{mode:?}");
            applied.debug.mode = None;
            assert_eq!(applied, config, "{mode:?}");
        }
    }

    #[test]
    fn req_editor_145_shadow_cascades_need_shadows_of_the_sun() {
        let config = RenderConfig {
            sun_shadows: SunShadows::None,
            ..RenderConfig::default()
        };
        assert!(ViewMode::ShadowCascades.unavailable(&config).is_some());
        assert_eq!(ViewMode::ShadowCascades.applied_to(config.clone()), config);
        assert!(ViewMode::Depth.unavailable(&config).is_none());
    }
}
