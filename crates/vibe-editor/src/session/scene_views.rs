//! Per-project viewport state (ADR-0110, ADR-0148). Keep the old mode map intact.
//! Decode each camera independently so a bad value costs only that view.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::ProjectState;
use crate::scene::OpenScene;
use crate::viewport::OrbitCamera;

/// Name of the per-user scene views file under the project's saved folder.
pub const SCENE_VIEWS_FILE: &str = "scene_views.json";

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Mode {
    #[serde(rename = "3d")]
    ThreeD,
    #[serde(rename = "2d")]
    TwoD,
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct SceneViews {
    scenes: BTreeMap<PathBuf, Mode>,
    #[serde(default)]
    orbit: BTreeMap<PathBuf, Value>,
    #[serde(default)]
    plane: BTreeMap<PathBuf, Value>,
}

#[derive(Serialize, Deserialize)]
enum Projection {
    Perspective,
    Orthographic,
}

#[derive(Serialize, Deserialize)]
struct Orbit {
    target: [f32; 3],
    distance: f32,
    yaw: f32,
    pitch: f32,
    projection: Projection,
}

#[derive(Serialize, Deserialize)]
struct Plane {
    centre: [f32; 2],
    height: f32,
}

fn bounded(value: f32, min: f32, max: f32) -> Option<f32> {
    let clamped = value.clamp(min, max);
    ((value - clamped).abs() <= 1e-5 * clamped.max(1.)).then_some(clamped)
}

impl Orbit {
    fn camera(value: &Value) -> Option<OrbitCamera> {
        let view: Self = serde_json::from_value(value.clone()).ok()?;
        let target = glam::Vec3::from_array(view.target);
        if !target.is_finite()
            || !view.yaw.is_finite()
            || view.pitch.abs() > std::f32::consts::FRAC_PI_2
        {
            return None;
        }
        Some(OrbitCamera {
            target,
            distance: bounded(view.distance, 0.5, 500.)?,
            yaw: view.yaw,
            pitch: view.pitch,
            orthographic: matches!(view.projection, Projection::Orthographic),
            ..OrbitCamera::default()
        })
    }

    fn encode(camera: &OrbitCamera) -> Value {
        let projection = if camera.orthographic {
            Projection::Orthographic
        } else {
            Projection::Perspective
        };
        serde_json::json!(Self {
            target: camera.target.to_array(),
            distance: camera.distance,
            yaw: camera.yaw,
            pitch: camera.pitch,
            projection,
        })
    }
}

impl Plane {
    fn camera(value: &Value) -> Option<OrbitCamera> {
        let view: Self = serde_json::from_value(value.clone()).ok()?;
        let centre = glam::Vec2::from_array(view.centre);
        if !centre.is_finite() {
            return None;
        }
        let mut camera = OrbitCamera::two_d_start();
        let scale = 2. * (camera.fov / 2.).tan();
        camera.show_in_plane(centre, bounded(view.height, 0.5 * scale, 500. * scale)?);
        Some(camera)
    }

    fn encode(camera: &OrbitCamera) -> Value {
        serde_json::json!(Self {
            centre: camera.target.truncate().to_array(),
            height: camera.orthographic_height(),
        })
    }
}

impl SceneViews {
    pub(super) fn read(project: &ProjectState) -> Self {
        let file = file(project);
        match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .inspect_err(|e| log::warn!("Ignoring {}: {e}", file.display()))
                .unwrap_or_default(),
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    log::warn!("Ignoring {}: {e}", file.display());
                }
                Self::default()
            }
        }
    }

    pub(super) fn restore(&self, project: &ProjectState, scene: &mut OpenScene) {
        let Some(key) = scene.path().and_then(|path| key(project, path)) else {
            return;
        };
        scene.orbit = self.orbit.get(&key).and_then(Orbit::camera);
        scene.plane = self.plane.get(&key).and_then(Plane::camera);
        if let Some(mode) = self.scenes.get(&key) {
            scene.set_2d(matches!(mode, Mode::TwoD));
        }
    }

    pub(super) fn keep(&mut self, project: &ProjectState, scene: &OpenScene) {
        let Some(key) = scene.path().and_then(|path| key(project, path)) else {
            return;
        };
        let mode = if scene.is_2d() {
            Mode::TwoD
        } else {
            Mode::ThreeD
        };
        self.scenes.insert(key.clone(), mode);
        self.orbit.remove(&key);
        self.plane.remove(&key);
        if let Some(camera) = &scene.orbit {
            self.orbit.insert(key.clone(), Orbit::encode(camera));
        }
        if let Some(camera) = &scene.plane {
            self.plane.insert(key, Plane::encode(camera));
        }
        self.scenes.retain(|path, _| valid_file(project, path));
        self.orbit.retain(|path, _| self.scenes.contains_key(path));
        self.plane.retain(|path, _| self.scenes.contains_key(path));
        let file = file(project);
        if let Err(e) = self.write(&file) {
            log::warn!("Failed to write {}: {e}", file.display());
        }
    }

    /// Gives the views of the scene that was `old` to `file`, where it is now. Those that were
    /// kept for another scene of that name go, also when `old` has none.
    pub(super) fn follow(&mut self, project: &ProjectState, old: &Path, file: &Path) {
        let Some(new) = key(project, file) else {
            return;
        };
        fn follow<V>(views: &mut BTreeMap<PathBuf, V>, old: &Path, new: &Path) -> bool {
            let before = views.remove(new);
            let view = views.remove(old);
            let is_changed = before.is_some() || view.is_some();
            views.extend(view.map(|view| (new.to_owned(), view)));
            is_changed
        }
        let changes = [
            follow(&mut self.scenes, old, &new),
            follow(&mut self.orbit, old, &new),
            follow(&mut self.plane, old, &new),
        ];
        let to = self::file(project);
        if let Some(Err(e)) = changes.contains(&true).then(|| self.write(&to)) {
            log::warn!("Failed to write {}: {e}", to.display());
        }
    }

    fn write(&self, file: &Path) -> Result<(), String> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(file, text).map_err(|e| e.to_string())
    }
}

fn file(project: &ProjectState) -> PathBuf {
    project.paths.saved_dir().join(SCENE_VIEWS_FILE)
}

pub(super) fn key(project: &ProjectState, path: &Path) -> Option<PathBuf> {
    let file = path.canonicalize().ok()?;
    Some(
        file.strip_prefix(project.root.canonicalize().ok()?)
            .ok()?
            .to_owned(),
    )
}

fn valid_file(project: &ProjectState, path: &Path) -> bool {
    let file = project.root.join(path);
    file.is_file() && key(project, &file).as_deref() == Some(path)
}
