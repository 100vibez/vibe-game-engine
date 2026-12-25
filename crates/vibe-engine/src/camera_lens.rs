//! The lens of a camera: what is sharp, and how soft the rest is (REQ-RND-099,
//! `docs/decisions/ADR-0179-the-lens-of-the-camera.md`).

use serde::{Deserialize, Serialize};
use vibe_renderer::LensSettings;
use vibe_scene::EntityRef;

/// Gives the camera of its entity a lens: things at the distance of the focus are sharp, and
/// what is nearer or farther gets soft. Bright lamps far behind become discs.
///
/// Without it everything is sharp, and nothing is computed. A camera without perspective has
/// no blur either. The size of the blur is that of a real lens in front of film 24 mm high, so
/// a wide view blurs almost nothing and a narrow one much. The aperture does not change how
/// bright the picture is: [`CameraExposure`](vibe_renderer::CameraExposure) does that.
///
/// Only the picture that the camera of the game draws has the blur. The free view of the
/// editor stays sharp.
///
/// ```
/// use vibe_engine::prelude::*;
///
/// fn spawn_camera(mut commands: Commands) {
///     // A close-up: a narrow view, wide open, a metre and a half before the camera.
///     commands.spawn((
///         Transform::from_xyz(0.0, 1.6, 5.0),
///         Camera::perspective(40.0, 0.1, 500.0),
///         CameraLens { focus_distance: 1.5, aperture: 1.4, ..CameraLens::default() },
///     ));
/// }
/// ```
///
/// In a scene file, a field that is left out has its default:
///
/// ```json
/// "CameraLens": { "aperture": 1.4, "focus_on": "<id of an entity>" }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraLens {
    /// How far from the camera, along its view, things are sharp, in metres. A new number
    /// counts at once, so a game can move it as it likes.
    pub focus_distance: f32,
    /// The f-number of the lens. A lower one blurs more: 1.4 is wide open, 16 nearly closed.
    pub aperture: f32,
    /// An entity that stays sharp wherever it goes. `focus_distance` does not count then. When
    /// the entity is gone, or behind the camera, the focus stays where it was.
    pub focus_on: Option<EntityRef>,
    /// How long the focus takes to go to another thing, in seconds, when `focus_on` changes.
    /// 0 is at once.
    pub pull_seconds: f32,
    /// The largest blur, as a part of the height of the picture: 0.04, and at most 0.08. For a
    /// game that sets it in its code; a scene file does not hold it.
    #[serde(skip, default = "largest_blur")]
    pub largest_blur: f32,
}
vibe_core::component!(CameraLens);

fn largest_blur() -> f32 {
    LensSettings::LARGEST_BLUR
}

impl Default for CameraLens {
    fn default() -> Self {
        Self {
            focus_distance: 5.0,
            aperture: 2.8,
            focus_on: None,
            pull_seconds: 0.3,
            largest_blur: largest_blur(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_core::ecs::World;
    use vibe_scene::{ComponentData, EntityIdMap, SceneBuilderExt, SceneDocument, SceneSpawner};

    // REQ-RND-099, criterion 9
    #[test]
    fn req_rnd_099_a_scene_file_keeps_the_lens_and_the_entity_it_is_focused_on() {
        let mut scene = SceneDocument::new("Close-up");
        let hero = scene.spawn("Hero").build();
        let data = serde_json::json!({ "aperture": 1.5, "focus_on": hero });
        let camera = scene.spawn("Camera").build();
        let entity = scene.get_entity_mut(camera).expect("the camera");
        let data = ComponentData(data);
        entity.components.insert("CameraLens".to_owned(), data);
        let text = serde_json::to_string(&scene).expect("a scene is text");
        let scene: SceneDocument = serde_json::from_str(&text).expect("and is read again");

        let mut world = World::new();
        world.insert_resource(crate::component_registry());
        let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, &scene).expect("spawned");
        assert!(warnings.is_empty(), "{warnings:?}");
        let ids = world.resource::<EntityIdMap>().clone();
        let entity = |id| ids.get_entity(id).expect("the entity is in the world");
        let lens = world.get::<CameraLens>(entity(camera)).expect("a lens");
        assert_eq!(lens.focus_on.map(|on| on.entity()), Some(entity(hero)));
        let left_out = CameraLens::default();
        assert_eq!(
            (lens.aperture, lens.focus_distance),
            (1.5, left_out.focus_distance)
        );
        assert_eq!(lens.largest_blur, left_out.largest_blur);
        let written = serde_json::to_value(lens).expect("a lens is data");
        assert_eq!(written["focus_on"], serde_json::json!(hero));
    }
}
