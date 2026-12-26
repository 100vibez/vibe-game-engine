//! A game describes its component types for the editor, and writes them into its project
//! (ADR-0028).

use std::path::Path;

use crate::scene::{ComponentType, ComponentTypes, ComponentTypesError};

use super::Game;

/// The environment variable that makes [`Game::run`] write the description of the
/// component types of the game into the file that it names, and end without a window.
pub const WRITE_COMPONENT_TYPES: &str = "VIBE_WRITE_COMPONENT_TYPES";

impl Game {
    /// Describes a component type for the editor: the data of a new component, and the
    /// kinds of the fields that the editor cannot tell from their values, such as an
    /// [`EntityRef`](crate::scene::EntityRef), a colour or the path of an asset.
    ///
    /// The type is registered with [`Game::register_component`] as well; a description of a
    /// name that is not registered is not written.
    ///
    /// ```
    /// use serde::{Deserialize, Serialize};
    /// use vibe_engine::ecs::component;
    /// use vibe_engine::scene::{ComponentType, EntityRef, FieldKind};
    /// use vibe_engine::Game;
    ///
    /// #[derive(Default, Serialize, Deserialize)]
    /// struct PressurePlate {
    ///     opens: Option<EntityRef>,
    ///     weight: f32,
    /// }
    /// component!(PressurePlate);
    ///
    /// let plate = ComponentType::of::<PressurePlate>("PressurePlate")
    ///     .field("opens", FieldKind::Entity);
    /// let game = Game::new()
    ///     .register_component::<PressurePlate>("PressurePlate")
    ///     .describe_component(plate);
    /// assert!(game.component_types().get("PressurePlate").is_some());
    /// ```
    #[must_use]
    pub fn describe_component(mut self, description: ComponentType) -> Self {
        self.components.describe(description);
        self
    }

    /// The described component types of the game: the built-in ones of the engine and
    /// those of the game.
    #[must_use]
    pub fn component_types(&self) -> ComponentTypes {
        self.components.component_types()
    }

    /// Writes [`Game::component_types`] into the file at `path`. A game writes it into the
    /// folder of its project as
    /// [`COMPONENT_TYPES_FILE`](crate::scene::COMPONENT_TYPES_FILE), where the editor reads
    /// it.
    ///
    /// # Errors
    ///
    /// When the file cannot be written.
    pub fn write_component_types(&self, path: &Path) -> Result<(), ComponentTypesError> {
        self.component_types().write(path)
    }

    /// Registers the components of the physics in 2D and `TileColliders`, so that a scene of
    /// the game can have them: `Collider2d`, `RigidBody2d` and the others of
    /// [`register_physics_2d`](crate::register_physics_2d). They are also written into the
    /// component types of the game, for the editor. A game with physics in 2D adds the
    /// plugin of `vibe-physics-2d` too.
    ///
    /// ```
    /// use vibe_engine::Game;
    ///
    /// let game = Game::new().register_physics_2d();
    /// assert!(game.component_types().get("RigidBody2d").is_some());
    /// ```
    #[cfg(feature = "physics-2d")]
    #[must_use]
    pub fn register_physics_2d(mut self) -> Self {
        crate::register_physics_2d(&mut self.components);
        self
    }

    /// Writes the component types when [`WRITE_COMPONENT_TYPES`] names a file. Returns
    /// whether it was asked to.
    pub(super) fn write_component_types_if_asked(&self) -> bool {
        let Some(path) = std::env::var_os(WRITE_COMPONENT_TYPES) else {
            return false;
        };
        let path = Path::new(&path);
        match self.write_component_types(path) {
            Ok(()) => log::info!("Wrote the component types to {}", path.display()),
            Err(error) => log::error!(
                "Cannot write the component types to {}: {error}",
                path.display()
            ),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_073_run_writes_the_types_when_it_is_asked_to() {
        let file = std::env::temp_dir()
            .join(format!("vibe-types-{}", uuid::Uuid::new_v4()))
            .join(crate::scene::COMPONENT_TYPES_FILE);
        let game = Game::new();
        assert!(!game.write_component_types_if_asked(), "not asked");

        // No other test of this crate reads the variable.
        std::env::set_var(WRITE_COMPONENT_TYPES, &file);
        let asked = game.write_component_types_if_asked();
        std::env::remove_var(WRITE_COMPONENT_TYPES);

        assert!(asked);
        let written = ComponentTypes::read(&file).expect("the file is written");
        // As texts: a number that is read back can differ from the one written in its last digit.
        let text = std::fs::read_to_string(&file).expect("the file is read");
        assert_eq!(text, game.component_types().to_text());
        assert!(written.get("PointLight").is_some());
        let _ = std::fs::remove_dir_all(file.parent().expect("a folder"));
    }
}
