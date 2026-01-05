//! Loading state tracking for assets.

/// The loading state of an asset.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum LoadState {
    /// The asset has not been loaded yet.
    #[default]
    NotLoaded,
    /// The asset is currently being loaded.
    Loading,
    /// The asset has been successfully loaded.
    Loaded,
    /// The asset failed to load with an error message.
    Failed(String),
}

impl LoadState {
    /// Returns true if the asset is not loaded.
    #[must_use]
    pub fn is_not_loaded(&self) -> bool {
        matches!(self, LoadState::NotLoaded)
    }

    /// Returns true if the asset is currently loading.
    #[must_use]
    pub fn is_loading(&self) -> bool {
        matches!(self, LoadState::Loading)
    }

    /// Returns true if the asset has been successfully loaded.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        matches!(self, LoadState::Loaded)
    }

    /// Returns true if the asset failed to load.
    #[must_use]
    pub fn is_failed(&self) -> bool {
        matches!(self, LoadState::Failed(_))
    }

    /// Gets the error message if the asset failed to load.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        match self {
            LoadState::Failed(msg) => Some(msg),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_state_default() {
        let state = LoadState::default();
        assert_eq!(state, LoadState::NotLoaded);
    }

    #[test]
    fn load_state_not_loaded() {
        let state = LoadState::NotLoaded;
        assert!(state.is_not_loaded());
        assert!(!state.is_loading());
        assert!(!state.is_loaded());
        assert!(!state.is_failed());
        assert_eq!(state.error(), None);
    }

    #[test]
    fn load_state_loading() {
        let state = LoadState::Loading;
        assert!(!state.is_not_loaded());
        assert!(state.is_loading());
        assert!(!state.is_loaded());
        assert!(!state.is_failed());
        assert_eq!(state.error(), None);
    }

    #[test]
    fn load_state_loaded() {
        let state = LoadState::Loaded;
        assert!(!state.is_not_loaded());
        assert!(!state.is_loading());
        assert!(state.is_loaded());
        assert!(!state.is_failed());
        assert_eq!(state.error(), None);
    }

    #[test]
    fn load_state_failed() {
        let state = LoadState::Failed("error message".to_string());
        assert!(!state.is_not_loaded());
        assert!(!state.is_loading());
        assert!(!state.is_loaded());
        assert!(state.is_failed());
        assert_eq!(state.error(), Some("error message"));
    }

    #[test]
    fn load_state_clone() {
        let state1 = LoadState::Failed("error".to_string());
        let state2 = state1.clone();
        assert_eq!(state1, state2);
    }

    #[test]
    fn load_state_equality() {
        assert_eq!(LoadState::NotLoaded, LoadState::NotLoaded);
        assert_eq!(LoadState::Loading, LoadState::Loading);
        assert_eq!(LoadState::Loaded, LoadState::Loaded);
        assert_eq!(
            LoadState::Failed("error".to_string()),
            LoadState::Failed("error".to_string())
        );
        assert_ne!(
            LoadState::Failed("error1".to_string()),
            LoadState::Failed("error2".to_string())
        );
        assert_ne!(LoadState::NotLoaded, LoadState::Loading);
    }

    #[test]
    fn load_state_debug() {
        let state = LoadState::Loading;
        let debug_str = format!("{:?}", state);
        assert!(debug_str.contains("Loading"));
    }
}
