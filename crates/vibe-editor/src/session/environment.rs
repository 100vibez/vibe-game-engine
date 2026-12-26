//! The environment of the active scene: the entities and settings that give it its sky, its
//! sun, its ambient light, its fog, its bloom, its colour grading, its film grain and its exposure (REQ-EDITOR-270), and the additions of
//! those it lacks (REQ-EDITOR-271, ADR-0127).

use glam::{Quat, Vec3};
use uuid::Uuid;
use vibe_renderer::{
    AmbientLight, Camera, CameraExposure, FogMode, FogSettings, SceneBloom, SceneBouncedLight,
    SceneFilm, SceneGrade, SceneSmoothing, Skybox,
};
use vibe_scene::{ComponentData, EntityData, SceneDocument};

use crate::commands::CreateEntityCommand;
use crate::scene::starter;

use super::EditorSession;

/// The name of the entity that the editor makes for a setting of the scene when no entity
/// carries one yet.
pub const ENVIRONMENT_ENTITY: &str = "Environment";

/// The density of fog that Add Fog adds, per metre: an exponential haze that hides about a
/// sixth of what is 20 m away and two thirds of what is 100 m away, so that it shows in a
/// courtyard as on open ground. The engine's default (0.01 with the falloff squared) hides
/// 4% at 20 m, which looks as if nothing was added.
pub const NEW_FOG_DENSITY: f32 = 0.01;

/// A setting of the whole scene that an entity carries (`vibe_scene::SCENE_SETTINGS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneSetting {
    /// The light that comes from everywhere.
    AmbientLight,
    /// The fog.
    Fog,
    /// How strong and how wide the bloom is.
    Bloom,
    /// The colour grading.
    Grade,
    /// The film grain and the vignette.
    Film,
    /// How evenly the light that bounces changes.
    BouncedLight,
    /// What temporal smoothing keeps.
    Smoothing,
}

impl SceneSetting {
    /// The name of the setting in a scene file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::AmbientLight => "AmbientLight",
            Self::Fog => "FogSettings",
            Self::Bloom => "SceneBloom",
            Self::Grade => "SceneGrade",
            Self::Film => "SceneFilm",
            Self::BouncedLight => "SceneBouncedLight",
            Self::Smoothing => "SceneSmoothing",
        }
    }

    /// The data of a new setting: the engine's default ambient light, which the scene has
    /// without one, fog that is on, of [`NEW_FOG_DENSITY`] with an exponential falloff,
    /// the bloom that a project with bloom has without one, and grading, film grain and a
    /// vignette that change nothing, and the steps of bounced light and the smoothing that a scene
    /// has without them.
    fn data(self) -> Option<ComponentData> {
        let data = match self {
            Self::AmbientLight => ComponentData::from_value(&AmbientLight::default()),
            Self::Fog => ComponentData::from_value(&FogSettings {
                enabled: true,
                mode: FogMode::Exponential,
                density: NEW_FOG_DENSITY,
                ..FogSettings::default()
            }),
            Self::Bloom => ComponentData::from_value(&SceneBloom::default()),
            Self::Grade => ComponentData::from_value(&SceneGrade::default()),
            Self::Film => ComponentData::from_value(&SceneFilm::default()),
            Self::BouncedLight => ComponentData::from_value(&SceneBouncedLight::default()),
            Self::Smoothing => ComponentData::from_value(&SceneSmoothing::default()),
        };
        data.ok()
    }
}

/// The entities that give the active scene its environment, each the first in the order of
/// the document of those that the scene spawns, as a game reads them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneEnvironment {
    /// The sun: the first directional light that casts shadows, or else the first one.
    pub sun: Option<Uuid>,
    /// The first entity with a `Skybox`.
    pub sky: Option<Uuid>,
    /// The active camera, whose `CameraExposure` is the exposure of the picture.
    pub camera: Option<Uuid>,
    /// The entity whose `AmbientLight` the scene has.
    pub ambient_light: Option<Uuid>,
    /// The entity whose `FogSettings` the scene has.
    pub fog: Option<Uuid>,
    /// The entity whose `SceneBloom` the scene has.
    pub bloom: Option<Uuid>,
    /// The entity whose `SceneGrade` the scene has.
    pub grade: Option<Uuid>,
    /// The entity whose `SceneFilm` the scene has.
    pub film: Option<Uuid>,
    /// The entity whose `SceneBouncedLight` the scene has.
    pub bounced_light: Option<Uuid>,
    /// The entity whose `SceneSmoothing` the scene has.
    pub smoothing: Option<Uuid>,
}

impl SceneEnvironment {
    /// The environment of `document`.
    #[must_use]
    pub fn of(document: &SceneDocument) -> Self {
        let spawned = document.spawned_entities();
        let first = |name: &str| {
            spawned
                .iter()
                .find(|entity| entity.has_component(name))
                .map(|entity| entity.id)
        };
        Self {
            sun: sun_of(&spawned).or_else(|| first("DirectionalLight")),
            sky: first("Skybox"),
            camera: active_camera(&spawned),
            ambient_light: first(SceneSetting::AmbientLight.name()),
            fog: first(SceneSetting::Fog.name()),
            bloom: first(SceneSetting::Bloom.name()),
            grade: first(SceneSetting::Grade.name()),
            film: first(SceneSetting::Film.name()),
            bounced_light: first(SceneSetting::BouncedLight.name()),
            smoothing: first(SceneSetting::Smoothing.name()),
        }
    }

    /// The entity that carries `setting`.
    #[must_use]
    pub fn setting(&self, setting: SceneSetting) -> Option<Uuid> {
        match setting {
            SceneSetting::AmbientLight => self.ambient_light,
            SceneSetting::Fog => self.fog,
            SceneSetting::Bloom => self.bloom,
            SceneSetting::Grade => self.grade,
            SceneSetting::Film => self.film,
            SceneSetting::BouncedLight => self.bounced_light,
            SceneSetting::Smoothing => self.smoothing,
        }
    }
}

/// The first directional light that casts shadows, the sun of the renderer.
fn sun_of(spawned: &[&EntityData]) -> Option<Uuid> {
    let casts_shadows = |entity: &&&EntityData| {
        let light = entity.components.get("DirectionalLight");
        let flag = light.and_then(|data| data.get("cast_shadows"));
        flag.and_then(serde_json::Value::as_bool).unwrap_or(false)
    };
    spawned.iter().find(casts_shadows).map(|entity| entity.id)
}

/// The first camera that is active.
fn active_camera(spawned: &[&EntityData]) -> Option<Uuid> {
    let is_active = |entity: &&&EntityData| {
        let Some(camera) = entity.components.get("Camera") else {
            return false;
        };
        let flag = camera.get("is_active").and_then(serde_json::Value::as_bool);
        flag.unwrap_or(Camera::default().is_active)
    };
    spawned.iter().find(is_active).map(|entity| entity.id)
}

/// The rotation of `entity` in the world: its own, after those of its parents.
#[must_use]
pub fn world_rotation(document: &SceneDocument, entity: Uuid) -> Quat {
    let mut rotation = Quat::IDENTITY;
    let mut next = document.get_entity(entity);
    // A parent is never its own ancestor in a valid document; the count guards a damaged one.
    let mut left = document.entities.len();
    while let (Some(current), true) = (next, left > 0) {
        rotation = current.transform.rotation * rotation;
        next = current
            .parent
            .and_then(|parent| document.get_entity(parent));
        left -= 1;
    }
    rotation
}

impl EditorSession {
    /// The environment of the active scene, or `None` without one.
    #[must_use]
    pub fn scene_environment(&self) -> Option<SceneEnvironment> {
        self.active_document().map(SceneEnvironment::of)
    }

    /// Adds a sun to the active scene as one undo step: "Sun", the directional light of a new
    /// scene, beside the sky when the sky is in a group. Returns its id, or `None` when the
    /// scene has a sun already or cannot be changed.
    pub fn add_sun(&mut self) -> Option<Uuid> {
        let environment = self.scene_environment()?;
        if environment.sun.is_some() {
            return None;
        }
        let data = ComponentData::from_value(&starter::sun()).ok()?;
        let parent = self.parent_of(environment.sky);
        let mut sun = EntityData::new("Sun").with_component("DirectionalLight", data);
        sun.parent = parent;
        sun.transform.position = starter::SUN_POSITION;
        self.add_entity("Add Sun", sun)
    }

    /// Adds a sky to the active scene as one undo step: "Sky", the sky of a clear day that
    /// the sun lights, beside the sun when the sun is in a group. Returns its id, or `None`
    /// when the scene has a sky already or cannot be changed.
    pub fn add_sky(&mut self) -> Option<Uuid> {
        let environment = self.scene_environment()?;
        if environment.sky.is_some() {
            return None;
        }
        let data = ComponentData::from_value(&Skybox::procedural()).ok()?;
        let mut sky = EntityData::new("Sky").with_component("Skybox", data);
        sky.parent = self.parent_of(environment.sun);
        self.add_entity("Add Sky", sky)
    }

    /// Adds `setting` to the active scene as one undo step, with its defaults (fog that is
    /// on): to the entity that carries another setting of the scene, or else to a new
    /// entity [`ENVIRONMENT_ENTITY`]. Returns the entity, or `None` when the scene has the
    /// setting already or cannot be changed.
    pub fn add_scene_setting(&mut self, setting: SceneSetting) -> Option<Uuid> {
        let environment = self.scene_environment()?;
        if environment.setting(setting).is_some() {
            return None;
        }
        let data = setting.data()?;
        let carriers = [
            environment.ambient_light,
            environment.fog,
            environment.bloom,
            environment.grade,
            environment.film,
            environment.bounced_light,
            environment.smoothing,
        ];
        if let Some(carrier) = carriers.into_iter().flatten().next() {
            return self
                .insert_component(carrier, setting.name(), data)
                .then_some(carrier);
        }
        let entity = EntityData::new(ENVIRONMENT_ENTITY).with_component(setting.name(), data);
        let describe = match setting {
            SceneSetting::AmbientLight => "Add Ambient Light",
            SceneSetting::Fog => "Add Fog",
            SceneSetting::Bloom => "Add Bloom",
            SceneSetting::Grade => "Add Color Grading",
            SceneSetting::Film => "Add Film Grain and Vignette",
            SceneSetting::BouncedLight => "Add Bounced Light",
            SceneSetting::Smoothing => "Add Smoothing",
        };
        self.add_entity(describe, entity)
    }

    /// Adds a `CameraExposure` of a sunny day to the active camera, as one undo step.
    /// Returns `true` when it was added, and `false` when the scene has no active camera or
    /// it has an exposure already.
    pub fn add_exposure(&mut self) -> bool {
        let Some(camera) = self.scene_environment().and_then(|found| found.camera) else {
            return false;
        };
        let Ok(data) = ComponentData::from_value(&CameraExposure::default()) else {
            return false;
        };
        let has = self
            .active_document()
            .and_then(|document| document.get_entity(camera))
            .is_some_and(|entity| entity.has_component("CameraExposure"));
        !has && self.insert_component(camera, "CameraExposure", data)
    }

    /// The parent of `entity`, when it has one.
    fn parent_of(&self, entity: Option<Uuid>) -> Option<Uuid> {
        let document = self.active_document()?;
        document.get_entity(entity?)?.parent
    }

    /// Adds `entity` to the active scene as one undo step described as `describe`.
    fn add_entity(&mut self, describe: &str, entity: EntityData) -> Option<Uuid> {
        let id = entity.id;
        let command = CreateEntityCommand::of_entity(describe.to_owned(), entity);
        self.execute_command(Box::new(command)).then_some(id)
    }
}

/// The direction that a light travels in, from the elevation and the azimuth of where it
/// comes from, in degrees: the elevation above the horizon, the azimuth from -Z (the
/// middle of a sky's picture) towards +X.
#[must_use]
pub fn direction_from_angles(elevation: f32, azimuth: f32) -> Vec3 {
    let (elevation, azimuth) = (elevation.to_radians(), azimuth.to_radians());
    let towards = Vec3::new(
        elevation.cos() * azimuth.sin(),
        elevation.sin(),
        -elevation.cos() * azimuth.cos(),
    );
    -towards
}

/// The elevation and the azimuth, in degrees, of where a light that travels in `direction`
/// comes from: see [`direction_from_angles`]. The azimuth is from 0 to 360; it is 0 for a
/// light straight above or below.
#[must_use]
pub fn angles_of_direction(direction: Vec3) -> (f32, f32) {
    let towards = -direction.normalize_or(Vec3::NEG_Y);
    let elevation = towards.y.clamp(-1.0, 1.0).asin().to_degrees();
    let flat = Vec3::new(towards.x, 0.0, towards.z);
    if flat.length_squared() < 1e-10 {
        return (elevation, 0.0);
    }
    let azimuth = towards.x.atan2(-towards.z).to_degrees().rem_euclid(360.0);
    (elevation, azimuth)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn req_editor_270_the_angles_of_a_direction_give_the_direction_back() {
        for (elevation, azimuth) in [(24.0, 217.0), (48.0, 10.0), (-5.0, 300.0), (89.0, 90.0)] {
            let direction = direction_from_angles(elevation, azimuth);
            let (e, a) = angles_of_direction(direction);
            assert!(close(e, elevation) && close(a, azimuth), "{e} {a}");
        }
    }

    #[test]
    fn req_editor_270_a_sun_at_an_azimuth_of_0_stands_behind_the_middle_of_the_sky() {
        // The sun stands 30 degrees high in the middle of the sky's picture (-Z), so its
        // light travels down and towards +Z.
        let direction = direction_from_angles(30.0, 0.0);
        assert!(direction.y < 0.0 && direction.z > 0.0, "{direction}");
        let (_, straight_down) = angles_of_direction(Vec3::NEG_Y);
        assert_eq!(straight_down, 0.0);
    }
}
