//! The kind of an entity, taken from its components, and the icon and colour of the kind
//! (REQ-EDITOR-110).

use std::sync::OnceLock;

use egui::Color32;
use vibe_scene::{ComponentTypes, EntityData};

use super::super::icons;
use super::super::theme::tokens;

/// The names of the light components, with the kind of each.
const LIGHTS: [(&str, Kind); 4] = [
    ("DirectionalLight", Kind::Sun),
    ("PointLight", Kind::Lamp),
    ("SpotLight", Kind::Spot),
    ("AmbientLight", Kind::Ambient),
];

/// What an entity is, as its icon in the Hierarchy says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Camera,
    Sun,
    Lamp,
    Spot,
    Ambient,
    Sky,
    Character,
    /// A collider that is a sensor: a door, a trigger, an exit.
    Trigger,
    /// An instance of another scene.
    Scene,
    Mesh,
    /// An entity with a component of the game and nothing that is drawn.
    Logic,
    /// An entity with a collider and nothing that is drawn.
    Collider,
    Empty,
}

impl Kind {
    /// The kind of `entity`: the first that applies of camera, light, sky, character,
    /// trigger, instance of a scene, mesh, component of the game, collider, empty.
    /// `engine` has the component types of the engine; another type is the game's.
    pub(crate) fn of(entity: &EntityData, engine: &ComponentTypes) -> Self {
        let has = |name: &str| entity.components.contains_key(name);
        if has("Camera") {
            return Self::Camera;
        }
        if let Some((_, light)) = LIGHTS.iter().find(|(name, _)| has(name)) {
            return *light;
        }
        let ordered = [
            (has("Skybox"), Self::Sky),
            (has("CharacterController"), Self::Character),
            (is_sensor(entity), Self::Trigger),
            (entity.instance.is_some(), Self::Scene),
            (has("Mesh"), Self::Mesh),
            (has_game_component(entity, engine), Self::Logic),
            (has("Collider"), Self::Collider),
        ];
        ordered
            .into_iter()
            .find_map(|(applies, kind)| applies.then_some(kind))
            .unwrap_or(Self::Empty)
    }

    /// The kind of `entity`, with the component types of the engine.
    pub(crate) fn of_entity(entity: &EntityData) -> Self {
        Self::of(entity, engine_types())
    }

    /// The icon of the kind.
    pub(crate) fn icon(self) -> char {
        match self {
            Self::Camera => icons::CAMERA,
            Self::Sun => icons::DIRECTIONAL_LIGHT,
            Self::Lamp => icons::POINT_LIGHT,
            Self::Spot => icons::SPOT_LIGHT,
            Self::Ambient => icons::LIT,
            Self::Sky => icons::SKY,
            Self::Character => icons::CHARACTER,
            Self::Trigger => icons::DOOR,
            Self::Scene => icons::SCENE,
            Self::Mesh => icons::MESH,
            Self::Logic => icons::SCRIPT,
            Self::Collider => icons::COLLIDER,
            Self::Empty => icons::EMPTY,
        }
    }

    /// The colour of the icon: that of the kind, or a grey for kinds that have none.
    pub(crate) fn colour(self) -> Color32 {
        match self {
            Self::Camera => tokens::KIND_CAMERA,
            Self::Sun | Self::Lamp | Self::Spot | Self::Ambient => tokens::KIND_LIGHT,
            Self::Sky => tokens::KIND_SKY,
            Self::Character => tokens::KIND_CHARACTER,
            Self::Scene => tokens::KIND_SCENE,
            Self::Mesh => tokens::KIND_MESH,
            Self::Trigger | Self::Logic | Self::Collider => tokens::TEXT_SECONDARY,
            Self::Empty => tokens::KIND_OTHER,
        }
    }
}

/// The component types of the engine, made once.
fn engine_types() -> &'static ComponentTypes {
    static TYPES: OnceLock<ComponentTypes> = OnceLock::new();
    TYPES.get_or_init(|| vibe_engine::component_registry().component_types())
}

/// Whether the collider of `entity` is a sensor: it reports what enters it and stops nothing.
fn is_sensor(entity: &EntityData) -> bool {
    let collider = entity.components.get("Collider");
    let sensor = collider.and_then(|data| data.get("sensor"));
    sensor.and_then(serde_json::Value::as_bool).unwrap_or(false)
}

/// Whether `entity` has a component that is not one of the engine's.
fn has_game_component(entity: &EntityData, engine: &ComponentTypes) -> bool {
    entity
        .components
        .keys()
        .any(|name| engine.get(name).is_none())
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use vibe_scene::ComponentData;

    use super::*;

    fn entity(components: &[(&str, serde_json::Value)]) -> EntityData {
        let add = |entity: EntityData, (name, value): &(&str, serde_json::Value)| {
            entity.with_component(*name, ComponentData(value.clone()))
        };
        components.iter().fold(EntityData::new("Entity"), add)
    }

    fn kind(components: &[(&str, serde_json::Value)]) -> Kind {
        Kind::of_entity(&entity(components))
    }

    #[test]
    fn req_editor_110_the_kind_comes_from_the_components() {
        assert_eq!(kind(&[("Camera", json!({}))]), Kind::Camera);
        assert_eq!(kind(&[("DirectionalLight", json!({}))]), Kind::Sun);
        assert_eq!(kind(&[("PointLight", json!({}))]), Kind::Lamp);
        assert_eq!(kind(&[("SpotLight", json!({}))]), Kind::Spot);
        assert_eq!(kind(&[("Skybox", json!({}))]), Kind::Sky);
        assert_eq!(kind(&[("Mesh", json!({}))]), Kind::Mesh);
        assert_eq!(kind(&[("Collider", json!({}))]), Kind::Collider);
        assert_eq!(kind(&[]), Kind::Empty);
    }

    #[test]
    fn req_editor_110_a_character_a_trigger_and_a_component_of_the_game() {
        let player = [
            ("CharacterController", json!({})),
            ("Collider", json!({})),
            ("Player", json!({})),
        ];
        assert_eq!(kind(&player), Kind::Character);
        let exit = [
            ("Collider", json!({ "sensor": true })),
            ("LevelExit", json!({})),
        ];
        assert_eq!(kind(&exit), Kind::Trigger);
        let pickup = [("Collider", json!({})), ("Pickup", json!({}))];
        assert_eq!(kind(&pickup), Kind::Logic);
        let wall = [("Collider", json!({})), ("Mesh", json!({}))];
        assert_eq!(kind(&wall), Kind::Mesh, "what is drawn comes first");
    }

    #[test]
    fn req_editor_110_every_kind_has_an_icon_of_the_icon_font() {
        let all = [
            Kind::Camera,
            Kind::Sun,
            Kind::Lamp,
            Kind::Spot,
            Kind::Ambient,
            Kind::Sky,
            Kind::Character,
            Kind::Trigger,
            Kind::Scene,
            Kind::Mesh,
            Kind::Logic,
            Kind::Collider,
            Kind::Empty,
        ];
        for kind in all {
            assert!(icons::ALL.iter().any(|(_, _, icon)| *icon == kind.icon()));
        }
    }
}
