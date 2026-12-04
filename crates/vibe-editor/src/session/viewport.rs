//! Operations of the viewport: dragging a transform gizmo, focusing the camera on the
//! selection and adding a model at a point of the scene.

use std::path::{Component, Path};

use glam::Vec3;
use uuid::Uuid;
use vibe_core::Transform;

use crate::commands::{AddAssetToSceneCommand, TransformDragCommand};

use super::{EditorSession, NoticeLevel};

/// Half the size of the cube an entity is drawn as, before its scale.
const ENTITY_HALF_SIZE: f32 = 0.5;
/// How much room Focus leaves around the selection: the distance is this many times the
/// distance at which the selection would just fill the view.
const FOCUS_MARGIN: f32 = 1.5;
/// The nearest and farthest the camera can be from its focus point, as in its zoom.
const CAMERA_DISTANCE_RANGE: (f32, f32) = (0.5, 500.0);

/// A gizmo drag in progress: the entity and its transform when the drag began.
pub(super) struct TransformDrag {
    entity: Uuid,
    before: Transform,
}

impl EditorSession {
    /// Starts a gizmo drag of `entity` in the active scene.
    ///
    /// Until [`EditorSession::end_transform_drag`], [`EditorSession::drag_transform`] changes
    /// the entity's transform directly, with no undo step. Refused in play mode and when the
    /// entity does not exist. A drag that is still open is ended first. Returns `true` when the
    /// drag started.
    pub fn begin_transform_drag(&mut self, entity: Uuid) -> bool {
        if self.play_state.is_play_mode() {
            return false;
        }
        self.end_transform_drag();
        let Some(before) = self
            .active_document()
            .and_then(|document| document.get_entity(entity))
            .map(|data| data.transform)
        else {
            return false;
        };
        self.transform_drag = Some(TransformDrag { entity, before });
        true
    }

    /// Gives the dragged entity `transform`. Returns `false` when no drag is open or the
    /// entity is gone.
    pub fn drag_transform(&mut self, transform: Transform) -> bool {
        let Some(entity_id) = self.transform_drag.as_ref().map(|drag| drag.entity) else {
            return false;
        };
        let Some(entity) = self
            .active_document_mut()
            .and_then(|document| document.get_entity_mut(entity_id))
        else {
            return false;
        };
        entity.transform = transform;
        true
    }

    /// Ends the gizmo drag and records it as one undo step, from the transform the entity had
    /// when the drag began to the one it has now.
    ///
    /// Returns `true` when a step was recorded: not when no drag was open, the entity is gone or
    /// its transform did not change.
    pub fn end_transform_drag(&mut self) -> bool {
        let Some(drag) = self.transform_drag.take() else {
            return false;
        };
        let Some(entity) = self
            .active_document()
            .and_then(|document| document.get_entity(drag.entity))
        else {
            return false;
        };
        let after = entity.transform;
        if same_transform(&drag.before, &after) {
            return false;
        }
        let command = TransformDragCommand::new(drag.entity, &entity.name, drag.before, after);
        self.execute_command(Box::new(command))
    }

    /// Gives up the gizmo drag: the entity gets back the transform it had when the drag
    /// began, and no undo step is recorded. Returns `false` when no drag was open.
    pub fn cancel_transform_drag(&mut self) -> bool {
        let Some(drag) = self.transform_drag.take() else {
            return false;
        };
        if let Some(entity) = self
            .active_document_mut()
            .and_then(|document| document.get_entity_mut(drag.entity))
        {
            entity.transform = drag.before;
        }
        true
    }

    /// Whether a gizmo drag is open.
    #[must_use]
    pub fn is_dragging_transform(&self) -> bool {
        self.transform_drag.is_some()
    }

    /// Points the camera at the centre of the selected entities and moves it to a distance
    /// from which they fit in the view, keeping its direction.
    ///
    /// Each entity counts as the cube it is drawn as. Returns `false`, and leaves the camera,
    /// when nothing is selected.
    pub fn focus_on_selection(&mut self) -> bool {
        let Some(document) = self.active_document() else {
            return false;
        };
        let spheres: Vec<(Vec3, f32)> = self
            .selection()
            .iter()
            .filter_map(|&id| document.get_entity(id))
            .map(|entity| {
                let transform = &entity.transform;
                (
                    transform.position,
                    transform.scale.abs().length() * ENTITY_HALF_SIZE,
                )
            })
            .collect();
        let Some((centre, radius)) = enclosing_sphere(&spheres) else {
            return false;
        };
        let fit = radius / (self.camera.fov / 2.0).sin();
        let (nearest, farthest) = CAMERA_DISTANCE_RANGE;
        self.camera.focus_on(centre);
        self.camera.distance = (fit * FOCUS_MARGIN).clamp(nearest, farthest);
        true
    }

    /// Adds an entity for the model file at `path` to the active scene, at `position`, as one
    /// undo step.
    ///
    /// The scene stores the path relative to the folder of the open project, so `path` has to
    /// be inside it. Refused in play mode, when no scene or no project is open, and for a file
    /// outside the project folder; a notice says why. Returns `true` when the entity was added.
    pub fn add_model(&mut self, path: &Path, position: Vec3) -> bool {
        if self.play_state.is_play_mode() {
            self.notify(NoticeLevel::Warn, "Cannot add a model during Play");
            return false;
        }
        if self.active_document().is_none() {
            self.notify(NoticeLevel::Warn, "Cannot add a model: no scene is open");
            return false;
        }
        let Some(project) = &self.project else {
            self.notify(NoticeLevel::Warn, "Cannot add a model: no project is open");
            return false;
        };
        let Some(stored) = path_in_project(&project.root, path) else {
            self.notify(
                NoticeLevel::Warn,
                "Cannot add a model: the file is not inside the project folder",
            );
            return false;
        };
        let command = AddAssetToSceneCommand::new(stored, position.to_array());
        let added = self.execute_command(Box::new(command));
        if added {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            self.notify(NoticeLevel::Info, format!("Added model: {name}"));
        }
        added
    }
}

/// `path` relative to the project folder `root`, with `/` between its parts. `None` when the
/// file is not inside `root`, or a part of the path is not a plain name.
fn path_in_project(root: &Path, path: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for part in path.strip_prefix(root).ok()?.components() {
        let Component::Normal(name) = part else {
            return None;
        };
        parts.push(name.to_str()?);
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn same_transform(a: &Transform, b: &Transform) -> bool {
    a.position == b.position && a.rotation == b.rotation && a.scale == b.scale
}

/// A sphere that holds every sphere of `spheres`, given as centre and radius: around the
/// centre of their bounding box. `None` when there are none.
fn enclosing_sphere(spheres: &[(Vec3, f32)]) -> Option<(Vec3, f32)> {
    let (first, _) = spheres.first()?;
    let (min, max) = spheres
        .iter()
        .fold((*first, *first), |(min, max), &(centre, radius)| {
            (min.min(centre - radius), max.max(centre + radius))
        });
    let centre = (min + max) / 2.0;
    let radius = spheres
        .iter()
        .map(|&(at, radius)| at.distance(centre) + radius)
        .fold(0.0, f32::max);
    Some((centre, radius))
}
