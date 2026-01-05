use bevy_ecs::component::Component;
use serde::{Deserialize, Serialize};

/// Debug name for an entity
#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub struct Name(pub String);

impl Name {
    /// Create a new name from any type that can be converted to a String
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// Get the name as a string slice
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Name {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_name_new() {
        let name = Name::new("Player");
        assert_eq!(name.as_str(), "Player");
    }

    #[test]
    fn test_name_from_str() {
        let name = Name::from("Enemy");
        assert_eq!(name.as_str(), "Enemy");
    }

    #[test]
    fn test_name_from_string() {
        let name = Name::new(String::from("Camera"));
        assert_eq!(name.as_str(), "Camera");
    }
}
