//! Adding components to an entity and removing them.

use uuid::Uuid;
use vibe_engine::{CameraLens, Parallax, SpriteAnimation, TileLayer};
use vibe_physics::{Collider, RigidBodyType};
use vibe_renderer::{
    Camera, CameraExposure, DirectionalLight, Material, Mesh, PixelArtView, PointLight, Skybox,
    SpotLight, Sprite, TextInWorld, TextOnScreen,
};
use vibe_scene::ComponentData;

use super::EditorSession;

/// A component that the Inspector can add: one that a game reads from a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewComponent {
    /// The view of a game.
    Camera,
    /// How bright the light of the scene is shown when the camera of the entity is active.
    CameraExposure,
    /// What is sharp before the camera of the entity, and how soft the rest is.
    CameraLens,
    /// The shape that touches other bodies.
    Collider,
    /// A light from one direction, such as the sun.
    DirectionalLight,
    /// The colour and surface of a mesh.
    Material,
    /// A shape or a model.
    Mesh,
    /// Makes the sprites and tile layers of the entity follow the camera by a part.
    Parallax,
    /// Keeps pixel art sharp in the view of the camera.
    PixelArtView,
    /// A light from one point in all directions.
    PointLight,
    /// How physics moves the entity.
    RigidBody,
    /// The sky and its light.
    Skybox,
    /// A light from one point in a cone.
    SpotLight,
    /// A picture in the world, at the entity.
    Sprite,
    /// A list of frames of a sheet that the sprite of the entity plays.
    SpriteAnimation,
    /// A text in the world, at the entity.
    TextInWorld,
    /// A layer of a tile map, at the entity.
    TileLayer,
    /// A text on the screen.
    TextOnScreen,
}

impl NewComponent {
    /// Every choice, in the order of the Add Component menu.
    pub const ALL: [Self; 18] = [
        Self::Camera,
        Self::CameraExposure,
        Self::CameraLens,
        Self::Collider,
        Self::DirectionalLight,
        Self::Material,
        Self::Mesh,
        Self::Parallax,
        Self::PixelArtView,
        Self::PointLight,
        Self::RigidBody,
        Self::Skybox,
        Self::SpotLight,
        Self::Sprite,
        Self::SpriteAnimation,
        Self::TextInWorld,
        Self::TextOnScreen,
        Self::TileLayer,
    ];

    /// The name of the component in a scene file, which is also its text in the menu.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Camera => "Camera",
            Self::CameraExposure => "CameraExposure",
            Self::CameraLens => "CameraLens",
            Self::Collider => "Collider",
            Self::DirectionalLight => "DirectionalLight",
            Self::Material => "Material",
            Self::Mesh => "Mesh",
            Self::Parallax => "Parallax",
            Self::PixelArtView => "PixelArtView",
            Self::PointLight => "PointLight",
            Self::RigidBody => "RigidBody",
            Self::Skybox => "Skybox",
            Self::SpotLight => "SpotLight",
            Self::Sprite => "Sprite",
            Self::SpriteAnimation => "SpriteAnimation",
            Self::TextInWorld => "TextInWorld",
            Self::TextOnScreen => "TextOnScreen",
            Self::TileLayer => "TileLayer",
        }
    }

    /// The data of a new component: the default values of the engine's type, so that a game
    /// reads what the editor writes.
    fn data(self) -> Option<ComponentData> {
        let data = match self {
            Self::Camera => ComponentData::from_value(&Camera::default()),
            Self::CameraExposure => ComponentData::from_value(&CameraExposure::default()),
            Self::CameraLens => ComponentData::from_value(&CameraLens::default()),
            Self::Collider => ComponentData::from_value(&Collider::default()),
            Self::DirectionalLight => ComponentData::from_value(&DirectionalLight::default()),
            Self::Material => ComponentData::from_value(&Material::default()),
            Self::Mesh => ComponentData::from_value(&Mesh::default()),
            Self::Parallax => ComponentData::from_value(&Parallax::default()),
            Self::PixelArtView => ComponentData::from_value(&PixelArtView::default()),
            Self::PointLight => ComponentData::from_value(&PointLight::default()),
            Self::RigidBody => ComponentData::from_value(&RigidBodyType::default()),
            Self::Skybox => ComponentData::from_value(&Skybox::default()),
            Self::SpotLight => ComponentData::from_value(&SpotLight::default()),
            Self::Sprite => ComponentData::from_value(&Sprite::default()),
            Self::SpriteAnimation => ComponentData::from_value(&SpriteAnimation::default()),
            Self::TextInWorld => ComponentData::from_value(&TextInWorld::default()),
            Self::TextOnScreen => ComponentData::from_value(&TextOnScreen::default()),
            Self::TileLayer => ComponentData::from_value(&TileLayer::default()),
        };
        data.ok()
    }
}

impl EditorSession {
    /// The components that can be added to an entity: those it does not have. Empty when the
    /// active scene has no such entity.
    #[must_use]
    pub fn addable_components(&self, entity_id: Uuid) -> Vec<NewComponent> {
        let entity = self
            .active_document()
            .and_then(|document| document.get_entity(entity_id));
        let Some(entity) = entity else {
            return Vec::new();
        };
        let missing = |component: &NewComponent| !entity.has_component(component.name());
        NewComponent::ALL.into_iter().filter(missing).collect()
    }

    /// Adds a component with its default values to an entity, as one undo step. Returns
    /// `true` when it was added, and `false` when the entity already has that component.
    pub fn add_component(&mut self, entity_id: Uuid, component: NewComponent) -> bool {
        if !self.addable_components(entity_id).contains(&component) {
            return false;
        }
        let Some(data) = component.data() else {
            return false;
        };
        self.insert_component(entity_id, component.name(), data)
    }

    /// Adds the component `name` with `data` to an entity, as one undo step.
    pub(super) fn insert_component(
        &mut self,
        entity_id: Uuid,
        name: &str,
        data: ComponentData,
    ) -> bool {
        self.set_entity_values(
            entity_id,
            None,
            |entity_name| format!("Add {name} to '{entity_name}'"),
            |values| {
                values.components.insert(name.to_string(), data);
            },
        )
    }

    /// Removes the component `name` from an entity, as one undo step. Any component can be
    /// removed, also one that the editor cannot add. Returns `true` when it was removed.
    pub fn remove_component(&mut self, entity_id: Uuid, name: &str) -> bool {
        self.set_entity_values(
            entity_id,
            None,
            |entity_name| format!("Remove {name} from '{entity_name}'"),
            |values| {
                values.components.remove(name);
            },
        )
    }
}
