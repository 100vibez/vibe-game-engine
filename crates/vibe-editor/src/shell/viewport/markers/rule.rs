//! Which entities get a marker, and the group of the Gizmos menu that each is in
//! (REQ-EDITOR-149, REQ-EDITOR-158).
//!
//! A marker stands for something that the picture does not show: a light, a camera, a sound,
//! a trigger, a probe, an empty entity. What draws, or holds something that draws, is seen and
//! clicked in the picture itself and gets none.

use vibe_scene::EntityData;

use crate::preferences::MarkerGroup;
use crate::session::Lineage;
use crate::shell::hierarchy::{is_sensor, Kind, COLLIDERS};

/// The components that give an entity no more than a part in physics: a shape that collides,
/// and how it moves, in 3D and in 2D (ADR-0116).
const PHYSICS: [&str; 20] = [
    "Collider",
    "RigidBody",
    "Velocity",
    "GravityScale",
    "Damping",
    "LockedAxes",
    "Ccd",
    "CollisionGroups",
    "ExternalForce",
    "Collider2d",
    "RigidBody2d",
    "Velocity2d",
    "GravityScale2d",
    "Damping2d",
    "LockedAxes2d",
    "Ccd2d",
    "CollisionGroups2d",
    "ExternalForce2d",
    "OneWay",
    "PassOneWay",
];

/// Whether `entity`, which draws nothing itself, gets a marker. `kind` is its kind and
/// `lineage` where it stands among what draws.
///
/// None when a descendant draws: the group is seen and selected by what it holds. None for an
/// entity of no kind of its own with children: a group of other entities, which have their own
/// markers. None for the collider of something that draws: it is the shape of that thing in
/// physics, and the thing is clicked instead.
pub(super) fn has_marker(entity: &EntityData, kind: Kind, lineage: Lineage) -> bool {
    if lineage.draws_below {
        return false;
    }
    if kind == Kind::Empty && lineage.has_children {
        return false;
    }
    !(lineage.draws_above && is_physics_shape(entity))
}

/// Whether `entity` is a shape of physics and nothing else: a collider of 3D or 2D that is not
/// a sensor, with only the components of physics.
fn is_physics_shape(entity: &EntityData) -> bool {
    let components = &entity.components;
    let physics = components
        .keys()
        .all(|name| PHYSICS.contains(&name.as_str()));
    let collider = COLLIDERS.iter().any(|name| components.contains_key(*name));
    collider && !is_sensor(entity) && physics
}

/// The group of the Gizmos menu that the marker of `entity`, of the kind `kind`, is in.
pub(super) fn group_of(entity: &EntityData, kind: Kind) -> MarkerGroup {
    match kind {
        Kind::Camera => MarkerGroup::Cameras,
        Kind::Sun | Kind::Lamp | Kind::Spot | Kind::Ambient | Kind::Sky => MarkerGroup::Lights,
        Kind::Probe => MarkerGroup::Probes,
        Kind::Sound => MarkerGroup::Audio,
        Kind::Trigger => MarkerGroup::Triggers,
        // A kind that the game names for a sensor, such as an exit.
        _ if is_sensor(entity) => MarkerGroup::Triggers,
        _ => MarkerGroup::Other,
    }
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

    const ALONE: Lineage = Lineage {
        has_children: false,
        draws_below: false,
        draws_above: false,
    };
    const GROUP_THAT_DRAWS: Lineage = Lineage {
        has_children: true,
        draws_below: true,
        draws_above: false,
    };
    const GROUP_OF_MARKERS: Lineage = Lineage {
        has_children: true,
        draws_below: false,
        draws_above: false,
    };
    const IN_SOMETHING_THAT_DRAWS: Lineage = Lineage {
        has_children: false,
        draws_below: false,
        draws_above: true,
    };

    fn marked(components: &[(&str, serde_json::Value)], kind: Kind, lineage: Lineage) -> bool {
        has_marker(&entity(components), kind, lineage)
    }

    #[test]
    fn req_editor_149_lights_cameras_sounds_triggers_and_probes_have_markers() {
        let lamp = [("PointLight", json!({}))];
        assert!(marked(&lamp, Kind::Lamp, ALONE));
        assert!(
            marked(&lamp, Kind::Lamp, IN_SOMETHING_THAT_DRAWS),
            "in a lantern"
        );
        assert!(marked(&lamp, Kind::Lamp, GROUP_OF_MARKERS));
        let camera = [("Camera", json!({}))];
        assert!(marked(&camera, Kind::Camera, ALONE));
        assert!(marked(&[("AudioSource", json!({}))], Kind::Sound, ALONE));
        assert!(marked(
            &[("ReflectionProbe", json!({}))],
            Kind::Probe,
            ALONE
        ));
        assert!(marked(&[("ProbeVolume", json!({}))], Kind::Probe, ALONE));
        let trigger = [("Collider", json!({ "sensor": true }))];
        assert!(marked(&trigger, Kind::Trigger, IN_SOMETHING_THAT_DRAWS));
    }

    #[test]
    fn req_editor_149_an_empty_entity_without_children_has_a_marker() {
        assert!(marked(&[], Kind::Empty, ALONE));
        assert!(marked(&[], Kind::Empty, IN_SOMETHING_THAT_DRAWS));
    }

    #[test]
    fn req_editor_149_a_group_has_no_marker() {
        // A lamp of a model, a glow and a light; a group of lights.
        assert!(!marked(&[], Kind::Empty, GROUP_THAT_DRAWS));
        assert!(!marked(&[], Kind::Empty, GROUP_OF_MARKERS));
        // A door of the game whose child is its model.
        let door = [("Collider", json!({})), ("Door", json!({}))];
        assert!(!marked(&door, Kind::GAME, GROUP_THAT_DRAWS));
        let lamp = [("PointLight", json!({}))];
        assert!(!marked(&lamp, Kind::Lamp, GROUP_THAT_DRAWS));
    }

    #[test]
    fn req_editor_149_the_collider_of_something_that_draws_has_no_marker() {
        let shape = [("Collider", json!({})), ("RigidBody", json!("Fixed"))];
        assert!(!marked(&shape, Kind::Collider, IN_SOMETHING_THAT_DRAWS));
        // An invisible wall cannot be clicked in the picture otherwise.
        assert!(marked(&shape, Kind::Collider, ALONE));
        // A collider with a part in the game is more than a shape.
        let pickup = [("Collider", json!({})), ("Pickup", json!({}))];
        assert!(marked(&pickup, Kind::GAME, IN_SOMETHING_THAT_DRAWS));
    }

    #[test]
    fn req_editor_149_a_collider_of_2d_is_marked_as_one_of_3d() {
        let shape = [
            ("Collider2d", json!({})),
            ("RigidBody2d", json!("Fixed")),
            ("OneWay", json!({})),
        ];
        assert!(!marked(&shape, Kind::Collider, IN_SOMETHING_THAT_DRAWS));
        assert!(marked(&shape, Kind::Collider, ALONE));
        let trigger = [("Collider2d", json!({ "sensor": true }))];
        assert!(marked(&trigger, Kind::Trigger, IN_SOMETHING_THAT_DRAWS));
        let player = [
            ("CharacterController2d", json!({})),
            ("Collider2d", json!({})),
        ];
        assert!(marked(&player, Kind::Character, IN_SOMETHING_THAT_DRAWS));
    }

    #[test]
    fn req_editor_158_each_kind_is_in_its_group() {
        let none = entity(&[]);
        let groups = [
            (Kind::Camera, MarkerGroup::Cameras),
            (Kind::Sun, MarkerGroup::Lights),
            (Kind::Lamp, MarkerGroup::Lights),
            (Kind::Spot, MarkerGroup::Lights),
            (Kind::Ambient, MarkerGroup::Lights),
            (Kind::Sky, MarkerGroup::Lights),
            (Kind::Sound, MarkerGroup::Audio),
            (Kind::Trigger, MarkerGroup::Triggers),
            (Kind::Probe, MarkerGroup::Probes),
            (Kind::Character, MarkerGroup::Other),
            (Kind::GAME, MarkerGroup::Other),
            (Kind::Collider, MarkerGroup::Other),
            (Kind::Empty, MarkerGroup::Other),
        ];
        for (kind, group) in groups {
            assert_eq!(group_of(&none, kind), group, "{kind:?}");
        }
        let exit = entity(&[("Collider", json!({ "sensor": true })), ("Exit", json!({}))]);
        assert_eq!(group_of(&exit, Kind::GAME), MarkerGroup::Triggers);
    }
}
