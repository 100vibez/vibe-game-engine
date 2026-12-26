//! Operations of the viewport: dragging a transform gizmo, focusing the camera on the
//! selection, looking from the camera of a scene and adding a model at a point of the scene.

mod slide;

use std::path::{Component, Path};

use glam::{Mat4, Quat, Vec3};
use uuid::Uuid;
use vibe_core::Transform;
use vibe_renderer::Camera;
use vibe_scene::{EntityData, SceneDocument};

use crate::commands::{AddAssetToSceneCommand, DraggedTransform, TransformDragCommand};
use crate::world_transform::{parent_matrix, rotation_of, world_matrix};

use super::{EditorSession, NoticeLevel};

/// How much room Focus leaves around the selection: the distance is this many times the
/// distance at which the selection would just fill the view.
const FOCUS_MARGIN: f32 = 1.5;
/// The nearest and farthest the camera can be from its focus point, as in its zoom.
const CAMERA_DISTANCE_RANGE: (f32, f32) = (0.5, 500.0);

/// A gizmo drag in progress: the dragged entities with the transforms they had when the drag
/// began. The first is the entity the gizmo is on; the others follow it.
pub(super) struct TransformDrag {
    before: Vec<Dragged>,
    /// Where the gizmo found them when the drag began, which the drag starts from: where the
    /// game draws them while it plays in the Viewport (REQ-EDITOR-273), as `before` otherwise.
    start: Vec<Dragged>,
}

/// An entity of a gizmo drag, as it was when the drag began.
#[derive(Clone, Copy)]
struct Dragged {
    id: Uuid,
    transform: Transform,
    /// The world matrix of its parent. A drag changes no parent of a dragged entity: an
    /// entity with a selected ancestor is not dragged.
    parent: Mat4,
}

impl Dragged {
    fn of(document: &SceneDocument, id: Uuid) -> Option<Self> {
        Some(Self {
            id,
            transform: document.get_entity(id)?.transform,
            parent: parent_matrix(document, id),
        })
    }
}

impl EditorSession {
    /// The entities a gizmo drag changes: the selected entities of the active scene that have
    /// no selected ancestor, in the order of the selection. The gizmo is on the first.
    ///
    /// A transform is relative to the parent, so an entity with a selected ancestor follows
    /// that ancestor without a change of its own.
    #[must_use]
    pub fn gizmo_entities(&self) -> Vec<Uuid> {
        let Some(document) = self.active_document() else {
            return Vec::new();
        };
        let selection = self.selection();
        selection
            .iter()
            .copied()
            .filter(|&id| document.get_entity(id).is_some())
            .filter(|&id| !has_ancestor_in(document, id, selection))
            .collect()
    }

    /// Starts a gizmo drag of `entity` in the active scene, and with it of the other entities
    /// of [`EditorSession::gizmo_entities`] when `entity` is one of them.
    ///
    /// Until [`EditorSession::end_transform_drag`], [`EditorSession::drag_transform`] changes
    /// the transforms directly, with no undo step, and sends them to a game in the Viewport
    /// at each frame of the drag (REQ-EDITOR-261). Refused when the scene cannot be changed
    /// ([`EditorSession::scene_editable`]) and when the entity does not exist. A drag that is
    /// still open is ended first. Returns `true` when the drag started.
    pub fn begin_transform_drag(&mut self, entity: Uuid) -> bool {
        if !self.scene_editable() {
            return false;
        }
        self.end_transform_drag();
        let group = self.gizmo_entities();
        let followers = if group.contains(&entity) {
            group
        } else {
            Vec::new()
        };
        let Some(document) = self.active_document() else {
            return false;
        };
        let Some(lead) = Dragged::of(document, entity) else {
            return false;
        };
        let others = followers.into_iter().filter(|&id| id != entity);
        let before: Vec<Dragged> = std::iter::once(lead)
            .chain(others.filter_map(|id| Dragged::of(document, id)))
            .collect();
        let start = before
            .iter()
            .map(|dragged| self.start_of(dragged))
            .collect();
        self.transform_drag = Some(TransformDrag { before, start });
        true
    }

    /// Where a drag of `dragged` starts: where the gizmo is.
    fn start_of(&self, dragged: &Dragged) -> Dragged {
        match self.gizmo_place(dragged.id) {
            Some((transform, parent)) => Dragged {
                transform,
                parent,
                ..*dragged
            },
            None => *dragged,
        }
    }

    /// Whether a gizmo drag of `entity` is open.
    pub(super) fn is_dragging(&self, entity: Uuid) -> bool {
        let drag = self.transform_drag.as_ref();
        drag.is_some_and(|drag| drag.before.iter().any(|dragged| dragged.id == entity))
    }

    /// Gives the dragged entity `transform`, relative to its parent as every transform, and
    /// every entity that follows it the same change in the world: the same distance moved,
    /// the same turn around its own position, the same factor of scale. Returns `false` when
    /// no drag is open or the entity is gone.
    pub fn drag_transform(&mut self, transform: Transform) -> bool {
        self.apply_drag(transform, false)
    }

    fn apply_drag(&mut self, transform: Transform, slide: bool) -> bool {
        let Some(before) = self.transform_drag.as_ref().map(|drag| drag.start.clone()) else {
            return false;
        };
        let Some(document) = self.active_document_mut() else {
            return false;
        };
        let Some(lead) = before.first().copied() else {
            return false;
        };
        let Some(entity) = document.get_entity_mut(lead.id) else {
            return false;
        };
        let mut moves = vec![(lead.id, entity.transform)];
        entity.transform = transform;
        let mut shared = transform;
        if slide {
            shared.rotation = lead.transform.rotation;
        }
        for follower in &before[1..] {
            if let Some(entity) = document.get_entity_mut(follower.id) {
                moves.push((follower.id, entity.transform));
                entity.transform = with_same_change(follower, &lead, &shared);
            }
        }
        self.send_drag(&moves);
        true
    }

    /// Ends the gizmo drag and records it as one undo step, from the transforms the entities
    /// had when the drag began to the ones they have now.
    ///
    /// Returns `true` when a step was recorded: not when no drag was open, the entities are
    /// gone or no transform changed.
    pub fn end_transform_drag(&mut self) -> bool {
        let Some(drag) = self.transform_drag.take() else {
            return false;
        };
        let Some(document) = self.active_document() else {
            return false;
        };
        let mut first_name = None;
        let mut changes = Vec::new();
        for Dragged {
            id: entity_id,
            transform: before,
            ..
        } in drag.before
        {
            let Some(entity) = document.get_entity(entity_id) else {
                continue;
            };
            let after = entity.transform;
            if same_transform(&before, &after) {
                continue;
            }
            first_name.get_or_insert_with(|| entity.name.clone());
            changes.push(DraggedTransform {
                entity_id,
                before,
                after,
            });
        }
        let Some(first_name) = first_name else {
            return false;
        };
        self.execute_command(Box::new(TransformDragCommand::new(&first_name, changes)))
    }

    /// Gives up the gizmo drag: every dragged entity gets back the transform it had when the
    /// drag began, and no undo step is recorded. Returns `false` when no drag was open.
    pub fn cancel_transform_drag(&mut self) -> bool {
        let Some(drag) = self.transform_drag.take() else {
            return false;
        };
        let Some(document) = self.active_document_mut() else {
            return true;
        };
        let mut moves = Vec::with_capacity(drag.before.len());
        for dragged in drag.before {
            if let Some(entity) = document.get_entity_mut(dragged.id) {
                moves.push((dragged.id, entity.transform));
                entity.transform = dragged.transform;
            }
        }
        self.send_drag(&moves);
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
    /// Each entity counts with the bounds of its mesh at its world transform
    /// (REQ-EDITOR-069), and as a cube of one unit when it has no mesh. Returns `false`, and
    /// leaves the camera, when nothing is selected.
    pub fn focus_on_selection(&mut self) -> bool {
        let Some((centre, radius)) = enclosing_sphere(&self.selected_spheres()) else {
            return false;
        };
        let camera = if self.game_in_viewport() {
            let Some(camera) = self.play_camera_mut() else {
                return false;
            };
            camera
        } else {
            &mut self.camera
        };
        let fit = radius / (camera.fov / 2.0).sin();
        let (nearest, farthest) = CAMERA_DISTANCE_RANGE;
        // The camera of the 2D mode keeps its focus on the plane Z = 0 (REQ-EDITOR-148).
        let depth = camera.target.z;
        camera.focus_on(centre);
        if camera.two_d {
            camera.target.z = depth;
        }
        camera.distance = (fit * FOCUS_MARGIN).clamp(nearest, farthest);
        self.send_play_camera();
        true
    }

    /// Puts the camera where the active camera of the active scene stands, looking where it
    /// looks (REQ-EDITOR-170); in the 2D mode, over its place in the plane (REQ-EDITOR-148).
    /// Returns `false`, and leaves the camera, when the scene has no enabled entity with an
    /// active `Camera`.
    pub(super) fn look_from_scene_camera(&mut self) -> bool {
        let Some(document) = self.active_document() else {
            return false;
        };
        let camera = document
            .entities
            .iter()
            .filter(|e| is_active_camera(e))
            .find_map(|e| {
                let matrix = world_matrix(document, e.id)?;
                let forward = matrix.transform_vector3(Vec3::NEG_Z);
                (matrix.is_finite() && forward.try_normalize().is_some())
                    .then_some((e, matrix, forward))
            });
        let Some((entity, matrix, forward)) = camera else {
            return false;
        };
        if self.is_2d() {
            let lens = entity
                .components
                .get("Camera")
                .and_then(|c| c.to_value().ok());
            self.look_in_plane_from(matrix.transform_point3(Vec3::ZERO), lens);
            return true;
        }
        self.camera
            .look_from(matrix.transform_point3(Vec3::ZERO), forward);
        true
    }

    /// Adds an entity for the model file at `path` to the active scene, at `position`, as one
    /// undo step.
    ///
    /// The scene stores the path relative to the folder of the open project, so `path` has to
    /// be inside it. Refused when the scene cannot be changed
    /// ([`EditorSession::scene_editable`]), when no scene or no project is open, and for a file
    /// outside the project folder; a notice says why. Returns `true` when the entity was added.
    pub fn add_model(&mut self, path: &Path, position: Vec3) -> bool {
        self.add_turned_model(path, position, Quat::IDENTITY)
    }

    pub(super) fn add_turned_model(&mut self, path: &Path, position: Vec3, rotation: Quat) -> bool {
        if self.refused_edit("add a model") {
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
        let mut command =
            AddAssetToSceneCommand::new(self.name_of_asset(&stored), position.to_array());
        command.rotation = rotation;
        let added = self.execute_command(Box::new(command));
        if added {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            self.notify(NoticeLevel::Info, format!("Added model: {name}"));
        }
        added
    }
}

/// Whether `entity` is enabled and has a `Camera` that is active.
fn is_active_camera(entity: &EntityData) -> bool {
    let camera = entity.components.get("Camera");
    let camera = camera.and_then(|data| data.to_value::<Camera>().ok());
    entity.enabled && camera.is_some_and(|camera| camera.is_active)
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

/// Whether an ancestor of `id` is one of `ids`.
fn has_ancestor_in(document: &SceneDocument, id: Uuid, ids: &[Uuid]) -> bool {
    let mut parent = document.get_entity(id).and_then(|entity| entity.parent);
    // A chain is no longer than the scene; the limit ends a chain that is a circle.
    for _ in 0..document.entities.len() {
        let Some(current) = parent else {
            return false;
        };
        if ids.contains(&current) {
            return true;
        }
        parent = document
            .get_entity(current)
            .and_then(|entity| entity.parent);
    }
    false
}

/// The transform of `follower` with the change that led the lead from its transform when
/// the drag began to `lead_now`: the same distance moved in the world, the same turn in the
/// world around its own position and the same factor of scale on each axis. The change is
/// taken into the world with the parent of the lead and out of it with the parent of the
/// follower. A part that the lead did not change is kept exactly.
fn with_same_change(follower: &Dragged, lead: &Dragged, lead_now: &Transform) -> Transform {
    let (start, lead_before) = (&follower.transform, &lead.transform);
    let mut transform = *start;
    if lead_now.position != lead_before.position {
        let moved = lead
            .parent
            .transform_vector3(lead_now.position - lead_before.position);
        transform.position += follower.parent.inverse().transform_vector3(moved);
    }
    if lead_now.rotation != lead_before.rotation {
        let turn = lead_now.rotation * lead_before.rotation.inverse();
        let (lead_parent, follower_parent) =
            (rotation_of(lead.parent), rotation_of(follower.parent));
        let turn = follower_parent.inverse()
            * lead_parent
            * turn
            * lead_parent.inverse()
            * follower_parent;
        transform.rotation = (turn * start.rotation).normalize();
    }
    if lead_now.scale != lead_before.scale {
        transform.scale *= scale_factor(lead_before.scale, lead_now.scale);
    }
    transform
}

/// By how much each axis of a scale grew from `before` to `now`; 1 for an axis that was 0.
fn scale_factor(before: Vec3, now: Vec3) -> Vec3 {
    let axis = |before: f32, now: f32| if before == 0.0 { 1.0 } else { now / before };
    Vec3::new(
        axis(before.x, now.x),
        axis(before.y, now.y),
        axis(before.z, now.z),
    )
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
