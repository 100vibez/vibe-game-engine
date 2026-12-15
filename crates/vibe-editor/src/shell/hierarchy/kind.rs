//! The kind of an entity, taken from its components, and the icon and colour of the kind
//! (REQ-EDITOR-110), the kinds that a game names for its components among them
//! (REQ-EDITOR-220, ADR-0094).

use std::collections::HashSet;
use std::sync::OnceLock;

use egui::Color32;
use vibe_scene::{ComponentKind, ComponentTypes, EntityData};

use super::super::icons;
use super::super::theme::tokens;

/// The components that make an entity a character, in 3D and in 2D (ADR-0116).
pub(crate) const CHARACTERS: [&str; 2] = ["CharacterController", "CharacterController2d"];

/// The components that give an entity a collider, in 3D and in 2D (ADR-0116), and colliders
/// of the solid tiles of its tile layer.
pub(crate) const COLLIDERS: [&str; 3] = ["Collider", "Collider2d", "TileColliders"];

/// The names of the light components, with the kind of each.
const LIGHTS: [(&str, Kind); 4] = [
    ("DirectionalLight", Kind::Sun),
    ("PointLight", Kind::Lamp),
    ("SpotLight", Kind::Spot),
    ("AmbientLight", Kind::Ambient),
];

/// The colours of the kinds, by the names that a game gives them: the names of their tokens
/// without `kind.`.
const COLOURS: [(&str, Color32); 11] = [
    ("mesh", tokens::KIND_MESH),
    ("light", tokens::KIND_LIGHT),
    ("camera", tokens::KIND_CAMERA),
    ("sky", tokens::KIND_SKY),
    ("character", tokens::KIND_CHARACTER),
    ("material", tokens::KIND_MATERIAL),
    ("sound", tokens::KIND_SOUND),
    ("scene", tokens::KIND_SCENE),
    ("gameplay", tokens::KIND_GAMEPLAY),
    ("physics", tokens::KIND_PHYSICS),
    ("other", tokens::KIND_OTHER),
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
    /// A reflection probe.
    Probe,
    /// A source or a listener of sound.
    Sound,
    Character,
    /// A collider of 3D or 2D that is a sensor: a door, a trigger, an exit.
    Trigger,
    /// An instance of another scene.
    Scene,
    Mesh,
    /// A picture in 2D.
    Sprite,
    /// A layer of tiles in 2D.
    TileLayer,
    /// An entity whose kind comes from a component of the game: the icon and the colour
    /// that the game names for it, or [`Kind::GAME`].
    Game {
        icon: char,
        colour: Color32,
    },
    /// An entity with a collider of 3D or 2D and nothing that is drawn.
    Collider,
    Empty,
}

impl Kind {
    /// The kind of an entity with a component of the game that names no kind.
    pub(crate) const GAME: Self = Self::Game {
        icon: icons::GAME_COMPONENT,
        colour: tokens::KIND_GAMEPLAY,
    };

    /// The kind of `entity`: the first that applies of camera, light, sky, reflection probe,
    /// sound, character, the kind that a component of the game names, trigger, instance of a
    /// scene, mesh, sprite, tile layer, component of the game, collider, empty. `types` are the component types
    /// that the editor knows; a type that is not one of the engine's is the game's.
    pub(crate) fn of(entity: &EntityData, types: &ComponentTypes) -> Self {
        let has = |name: &str| entity.components.contains_key(name);
        if has("Camera") {
            return Self::Camera;
        }
        if let Some((_, light)) = LIGHTS.iter().find(|(name, _)| has(name)) {
            return *light;
        }
        if has("Skybox") {
            return Self::Sky;
        }
        if has("ReflectionProbe") || has("ProbeVolume") {
            return Self::Probe;
        }
        if has("AudioSource") || has("AudioListener") {
            return Self::Sound;
        }
        if CHARACTERS.iter().any(|name| has(name)) {
            return Self::Character;
        }
        if let Some(named) = named_by_the_game(entity, types) {
            return Self::named(named);
        }
        let ordered = [
            (is_sensor(entity), Self::Trigger),
            (entity.instance.is_some(), Self::Scene),
            (has("Mesh"), Self::Mesh),
            (has("Sprite"), Self::Sprite),
            (has("TileLayer"), Self::TileLayer),
            (game_components(entity).next().is_some(), Self::GAME),
            (COLLIDERS.iter().any(|name| has(name)), Self::Collider),
        ];
        ordered
            .into_iter()
            .find_map(|(applies, kind)| applies.then_some(kind))
            .unwrap_or(Self::Empty)
    }

    /// The kind that a game names: its icon and its colour, each by name, or those of
    /// [`Kind::GAME`] for a name that the editor does not know.
    pub(crate) fn named(kind: &ComponentKind) -> Self {
        let icon = icons::ALL
            .iter()
            .find(|(_, name, _)| *name == kind.icon)
            .map_or(icons::GAME_COMPONENT, |(_, _, icon)| *icon);
        let colour = COLOURS
            .iter()
            .find(|(name, _)| *name == kind.color)
            .map_or(tokens::KIND_GAMEPLAY, |(_, colour)| *colour);
        Self::Game { icon, colour }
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
            Self::Probe => icons::REFLECTION_PROBE,
            Self::Sound => icons::AUDIO_SOURCE,
            Self::Character => icons::CHARACTER,
            Self::Trigger => icons::DOOR,
            Self::Scene => icons::SCENE,
            Self::Mesh => icons::MESH,
            Self::Sprite => icons::TEXTURE,
            Self::TileLayer => icons::TILE_LAYER,
            Self::Game { icon, .. } => icon,
            Self::Collider => icons::COLLIDER,
            Self::Empty => icons::EMPTY,
        }
    }

    /// The colour of the icon: that of the kind.
    pub(crate) fn colour(self) -> Color32 {
        match self {
            Self::Camera => tokens::KIND_CAMERA,
            Self::Sun | Self::Lamp | Self::Spot | Self::Ambient => tokens::KIND_LIGHT,
            Self::Sky | Self::Probe => tokens::KIND_SKY,
            Self::Sound => tokens::KIND_SOUND,
            Self::Character => tokens::KIND_CHARACTER,
            Self::Scene => tokens::KIND_SCENE,
            Self::Mesh => tokens::KIND_MESH,
            Self::Sprite | Self::TileLayer => tokens::KIND_TEXTURE,
            Self::Trigger => tokens::KIND_GAMEPLAY,
            Self::Game { colour, .. } => colour,
            Self::Collider => tokens::KIND_PHYSICS,
            Self::Empty => tokens::KIND_OTHER,
        }
    }
}

/// The component types of the engine, made once.
fn engine_types() -> &'static ComponentTypes {
    static TYPES: OnceLock<ComponentTypes> = OnceLock::new();
    TYPES.get_or_init(|| crate::session::engine_registry().component_types())
}

/// The names of the components that the engine registers, made once: also those whose
/// fields it does not describe, such as `RigidBody`.
fn engine_names() -> &'static HashSet<String> {
    static NAMES: OnceLock<HashSet<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let registry = crate::session::engine_registry();
        registry.registered_names().map(str::to_owned).collect()
    })
}

/// Whether a collider of `entity`, of 3D or 2D, is a sensor: it reports what enters it and
/// stops nothing.
pub(crate) fn is_sensor(entity: &EntityData) -> bool {
    let colliders = COLLIDERS
        .iter()
        .filter_map(|name| entity.components.get(*name));
    let sensor = |data: &vibe_scene::ComponentData| data.get("sensor")?.as_bool();
    colliders.filter_map(sensor).any(|sensor| sensor)
}

/// The names of the components of `entity` that are not the engine's, in the order of
/// their names.
fn game_components(entity: &EntityData) -> impl Iterator<Item = &str> {
    let (names, types) = (engine_names(), engine_types());
    entity
        .components
        .keys()
        .map(String::as_str)
        .filter(|name| !names.contains(*name) && types.get(name).is_none())
}

/// The kind that the first component of the game of `entity` that names one names.
fn named_by_the_game<'a>(
    entity: &EntityData,
    types: &'a ComponentTypes,
) -> Option<&'a ComponentKind> {
    game_components(entity).find_map(|name| types.get(name)?.kind.as_ref())
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use vibe_scene::{ComponentData, ComponentType};

    use super::*;

    fn entity(components: &[(&str, serde_json::Value)]) -> EntityData {
        let add = |entity: EntityData, (name, value): &(&str, serde_json::Value)| {
            entity.with_component(*name, ComponentData(value.clone()))
        };
        components.iter().fold(EntityData::new("Entity"), add)
    }

    fn kind(components: &[(&str, serde_json::Value)]) -> Kind {
        Kind::of(&entity(components), engine_types())
    }

    /// The types of the engine and those of a game that names the kind of `Door` and of
    /// `Exit`, and describes `Pickup` without a kind.
    fn with_game_kinds() -> ComponentTypes {
        let game = ComponentTypes::new([
            ComponentType::new("Door", json!({})).shown_as("door-open", "gameplay"),
            ComponentType::new("Exit", json!({})).shown_as("flag-checkered", "sky"),
            ComponentType::new("Odd", json!({})).shown_as("no-such-icon", "no-such-colour"),
            ComponentType::new("Pickup", json!({})),
        ]);
        engine_types().clone().and_missing_from(&game)
    }

    fn kind_in_game(components: &[(&str, serde_json::Value)]) -> Kind {
        Kind::of(&entity(components), &with_game_kinds())
    }

    #[test]
    fn req_editor_110_the_kind_comes_from_the_components() {
        assert_eq!(kind(&[("Camera", json!({}))]), Kind::Camera);
        assert_eq!(kind(&[("DirectionalLight", json!({}))]), Kind::Sun);
        assert_eq!(kind(&[("PointLight", json!({}))]), Kind::Lamp);
        assert_eq!(kind(&[("SpotLight", json!({}))]), Kind::Spot);
        assert_eq!(kind(&[("Skybox", json!({}))]), Kind::Sky);
        assert_eq!(kind(&[("ReflectionProbe", json!({}))]), Kind::Probe);
        assert_eq!(kind(&[("ProbeVolume", json!({}))]), Kind::Probe);
        assert_eq!(kind(&[("AudioSource", json!({}))]), Kind::Sound);
        assert_eq!(kind(&[("AudioListener", json!({}))]), Kind::Sound);
        assert_eq!(kind(&[("Mesh", json!({}))]), Kind::Mesh);
        assert_eq!(kind(&[("Collider", json!({}))]), Kind::Collider);
        // The engine registers a rigid body without describing its fields.
        let body = [("Collider", json!({})), ("RigidBody", json!("Fixed"))];
        assert_eq!(kind(&body), Kind::Collider);
        assert_eq!(kind(&[]), Kind::Empty);
    }

    #[test]
    fn req_editor_110_a_collider_and_a_character_of_2d_have_the_kinds_of_3d() {
        let wall = [("Collider2d", json!({})), ("RigidBody2d", json!("Fixed"))];
        assert_eq!(kind(&wall), Kind::Collider);
        let platform = [("Collider2d", json!({})), ("OneWay", json!({}))];
        assert_eq!(kind(&platform), Kind::Collider);
        let player = [
            ("CharacterController2d", json!({})),
            ("Collider2d", json!({})),
            ("PassOneWay", json!({})),
        ];
        assert_eq!(kind(&player), Kind::Character);
        let exit = [("Collider2d", json!({ "sensor": true }))];
        assert_eq!(kind(&exit), Kind::Trigger);
        let drawn = [("Collider2d", json!({})), ("Mesh", json!({}))];
        assert_eq!(kind(&drawn), Kind::Mesh);
    }

    #[test]
    fn req_editor_110_a_sprite_and_a_tile_layer_have_kinds_of_their_own() {
        assert_eq!(kind(&[("Sprite", json!({}))]), Kind::Sprite);
        let walking = [("Sprite", json!({})), ("SpriteAnimation", json!({}))];
        assert_eq!(kind(&walking), Kind::Sprite);
        let clouds = [("TileLayer", json!({})), ("Parallax", json!({}))];
        assert_eq!(kind(&clouds), Kind::TileLayer);
        let ground = [("TileLayer", json!({})), ("TileColliders", json!({}))];
        assert_eq!(kind(&ground), Kind::TileLayer, "what is drawn comes first");
        assert_eq!(kind(&[("TileColliders", json!({}))]), Kind::Collider);
        let player = [("Sprite", json!({})), ("CharacterController2d", json!({}))];
        assert_eq!(kind(&player), Kind::Character);
        let coin = [("Sprite", json!({})), ("Pickup", json!({}))];
        assert_eq!(kind(&coin), Kind::Sprite, "as a mesh");
        let drawn = [("Mesh", json!({})), ("Sprite", json!({}))];
        assert_eq!(kind(&drawn), Kind::Mesh);
        assert_eq!(Kind::Sprite.icon(), icons::TEXTURE);
        assert_eq!(Kind::TileLayer.icon(), icons::TILE_LAYER);
        assert_eq!(Kind::TileLayer.colour(), tokens::KIND_TEXTURE);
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
        assert_eq!(kind(&pickup), Kind::GAME);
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
            Kind::Probe,
            Kind::Sound,
            Kind::Character,
            Kind::Trigger,
            Kind::Scene,
            Kind::Mesh,
            Kind::Sprite,
            Kind::TileLayer,
            Kind::GAME,
            Kind::Collider,
            Kind::Empty,
        ];
        for kind in all {
            assert!(icons::ALL.iter().any(|(_, _, icon)| *icon == kind.icon()));
        }
    }

    #[test]
    fn req_editor_110_only_an_empty_entity_is_grey() {
        assert_eq!(Kind::Trigger.colour(), tokens::KIND_GAMEPLAY);
        assert_eq!(Kind::GAME.colour(), tokens::KIND_GAMEPLAY);
        assert_eq!(Kind::GAME.icon(), icons::GAME_COMPONENT);
        assert_eq!(Kind::Collider.colour(), tokens::KIND_PHYSICS);
        assert_eq!(Kind::Empty.colour(), tokens::KIND_OTHER);
    }

    #[test]
    fn req_editor_220_a_game_names_the_icon_and_the_colour_of_its_component() {
        let door = [
            ("Collider", json!({})),
            ("Door", json!({})),
            ("RigidBody", json!("KinematicPositionBased")),
        ];
        let named = Kind::Game {
            icon: icons::DOOR_OPEN,
            colour: tokens::KIND_GAMEPLAY,
        };
        assert_eq!(kind_in_game(&door), named);
        assert_eq!(kind_in_game(&door).icon(), icons::DOOR_OPEN);
        let exit = [("Collider", json!({ "sensor": true })), ("Exit", json!({}))];
        let flag = Kind::Game {
            icon: icons::FINISH,
            colour: tokens::KIND_SKY,
        };
        assert_eq!(kind_in_game(&exit), flag, "before the trigger");
        let pickup = [("Collider", json!({})), ("Pickup", json!({}))];
        assert_eq!(kind_in_game(&pickup), Kind::GAME, "no kind named");
        assert_eq!(
            kind_in_game(&[("Odd", json!({}))]),
            Kind::GAME,
            "unknown names"
        );
    }

    #[test]
    fn req_editor_220_the_named_kind_comes_after_the_character_and_before_the_mesh() {
        let player = [("CharacterController", json!({})), ("Door", json!({}))];
        assert_eq!(kind_in_game(&player), Kind::Character);
        let lamp = [("PointLight", json!({})), ("Door", json!({}))];
        assert_eq!(kind_in_game(&lamp), Kind::Lamp);
        let drawn = [("Mesh", json!({})), ("Door", json!({}))];
        assert_eq!(kind_in_game(&drawn).icon(), icons::DOOR_OPEN);
        let drawn_plain = [("Mesh", json!({})), ("Pickup", json!({}))];
        assert_eq!(kind_in_game(&drawn_plain), Kind::Mesh);
        // Of two that name a kind, the first by name decides.
        let both = [("Exit", json!({})), ("Door", json!({}))];
        assert_eq!(kind_in_game(&both).icon(), icons::DOOR_OPEN);
    }

    #[test]
    fn req_editor_220_every_colour_that_a_game_names_is_a_colour_of_a_kind() {
        for (name, colour) in COLOURS {
            let kind = ComponentKind {
                icon: "key".to_owned(),
                color: name.to_owned(),
            };
            assert_eq!(Kind::named(&kind).colour(), colour, "{name}");
            assert_eq!(Kind::named(&kind).icon(), icons::KEY);
        }
    }
}
