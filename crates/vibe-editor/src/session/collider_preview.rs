//! Geometry for selected colliders. Model loading and cooking run on a worker; moving
//! a collider or its entity only changes the matrix used by the viewport.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::SystemTime;

use glam::{Mat4, Vec3};
use uuid::Uuid;
use vibe_assets::{AssetRoot, GltfLoader};
use vibe_physics::Collider;
use vibe_renderer::{Mesh, MeshSource};
use vibe_scene::EntityData;

use super::EditorSession;

type Edges = Arc<Vec<[Vec3; 2]>>;

#[derive(Clone, Debug)]
pub(crate) enum WireStatus {
    Ready(Edges),
    Waiting,
    Invalid,
    Failed,
}

pub(crate) struct ColliderPreview {
    pub id: Uuid,
    pub shown: bool,
    pub pose: Mat4,
    pub status: WireStatus,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    shape: String,
    scale: [u32; 3],
    file: Option<PathBuf>,
    stamp: Option<(SystemTime, u64)>,
    revision: u64,
}

struct Job {
    key: Key,
    collider: Collider,
    scale: Vec3,
}

type ResultOfJob = (Key, WireStatus);

struct Worker {
    jobs: mpsc::SyncSender<Job>,
    done: mpsc::Receiver<ResultOfJob>,
}

impl Worker {
    fn new() -> Self {
        let (jobs, queue) = mpsc::sync_channel::<Job>(4);
        let (done, results) = mpsc::sync_channel(1);
        std::thread::spawn(move || work(queue, done));
        Self {
            jobs,
            done: results,
        }
    }
}

fn work(queue: mpsc::Receiver<Job>, done: mpsc::SyncSender<ResultOfJob>) {
    for mut job in queue {
        let answer = model_edges(&mut job);
        if done.send((job.key, answer)).is_err() {
            break;
        }
    }
}

fn model_edges(job: &mut Job) -> WireStatus {
    let Some(file) = &job.key.file else {
        return WireStatus::Failed;
    };
    let Ok(model) = GltfLoader::load_from_file(file) else {
        return WireStatus::Failed;
    };
    let Some((shape, convex)) = job.collider.shape.model_shape_mut() else {
        return WireStatus::Invalid;
    };
    let Ok(cooked) = vibe_engine::cook_model_collider(&model, shape.mesh.as_ref(), convex) else {
        return WireStatus::Failed;
    };
    shape.set_cooked(cooked);
    built_edges(&job.collider, job.scale)
}

fn built_edges(collider: &Collider, scale: Vec3) -> WireStatus {
    match collider.wire_edges(scale) {
        Some(edges) if !edges.is_empty() => WireStatus::Ready(Arc::new(edges)),
        _ => WireStatus::Invalid,
    }
}

#[derive(Default)]
pub(super) struct ColliderPreviews {
    geometry: HashMap<Key, WireStatus>,
    worker: Option<Worker>,
    revision: u64,
    selected: Vec<ColliderPreview>,
}

impl ColliderPreviews {
    pub(super) fn invalidate(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.geometry.clear();
        self.selected.clear();
    }

    fn poll(&mut self) {
        let Some(worker) = &self.worker else { return };
        while let Ok((key, result)) = worker.done.try_recv() {
            if let Some(entry) = self.geometry.get_mut(&key) {
                *entry = result;
            }
        }
    }

    fn collect(
        &mut self,
        document: &vibe_scene::SceneDocument,
        selected: Vec<Uuid>,
        root: &AssetRoot,
    ) {
        let places = crate::world_transform::places(document);
        let mut keys = HashSet::new();
        for id in selected {
            let (Some(entity), Some(place)) = (document.get_entity(id), places.by_id.get(&id))
            else {
                continue;
            };
            if let Some(preview) = preview_of(self, entity, *place, root, &mut keys) {
                self.selected.push(preview);
            }
        }
        self.geometry.retain(|key, _| keys.contains(key));
    }

    fn preview(
        &mut self,
        collider: Collider,
        scale: Vec3,
        file: Option<PathBuf>,
        keys: &mut HashSet<Key>,
    ) -> WireStatus {
        let is_model = collider.shape.model_shape().is_some();
        let stamp = file.as_ref().and_then(|path| stamp_of(path));
        if is_model && stamp.is_none() {
            return WireStatus::Failed;
        }
        let Ok(shape) = serde_json::to_string(&collider.shape) else {
            return WireStatus::Invalid;
        };
        let key = Key {
            shape,
            scale: scale.to_array().map(f32::to_bits),
            file,
            stamp,
            revision: self.revision,
        };
        keys.insert(key.clone());
        if let Some(status) = self.geometry.get(&key) {
            return status.clone();
        }
        if is_model {
            let worker = self.worker.get_or_insert_with(Worker::new);
            let job = Job {
                key: key.clone(),
                collider,
                scale,
            };
            if worker.jobs.try_send(job).is_ok() {
                self.geometry.insert(key, WireStatus::Waiting);
            }
            return WireStatus::Waiting;
        }
        let status = built_edges(&collider, scale);
        self.geometry.insert(key, status.clone());
        status
    }
}

fn stamp_of(path: &Path) -> Option<(SystemTime, u64)> {
    let data = path.metadata().ok()?;
    data.is_file()
        .then_some((data.modified().ok()?, data.len()))
}

fn model_file(entity: &EntityData, collider: &Collider, root: &AssetRoot) -> Option<PathBuf> {
    let (model, _) = collider.shape.model_shape()?;
    if let Some(file) = &model.model {
        return Some(root.path_of(file).ok()?.to_path_buf(root.folder()));
    }
    let mesh: Mesh = entity.get_component("Mesh")?.to_value().ok()?;
    let MeshSource::Asset(file) = mesh.source else {
        return None;
    };
    Some(root.path_of(&file).ok()?.to_path_buf(root.folder()))
}

impl EditorSession {
    /// Refreshes the geometry of the selection. Returns whether a model is pending.
    pub(crate) fn prepare_collider_previews(&mut self) -> bool {
        let root = self.asset_root().clone();
        let selected = self.selection().to_vec();
        let mut previews = std::mem::take(&mut self.picture.collider_previews);
        previews.poll();
        previews.selected.clear();
        if let Some(document) = self.viewport_document() {
            previews.collect(&document, selected, &root);
        } else {
            previews.geometry.clear();
        }
        let waiting = previews
            .selected
            .iter()
            .any(|preview| matches!(preview.status, WireStatus::Waiting));
        self.picture.collider_previews = previews;
        waiting
    }

    pub(crate) fn collider_previews(&self) -> &[ColliderPreview] {
        &self.picture.collider_previews.selected
    }
}

fn preview_of(
    previews: &mut ColliderPreviews,
    entity: &EntityData,
    place: crate::world_transform::Place,
    root: &AssetRoot,
    keys: &mut HashSet<Key>,
) -> Option<ColliderPreview> {
    let data = entity.get_component("Collider")?;
    let mut preview = ColliderPreview {
        id: entity.id,
        shown: place.enabled,
        pose: Mat4::IDENTITY,
        status: WireStatus::Invalid,
    };
    let Ok(collider) = data.to_value::<Collider>() else {
        return Some(preview);
    };
    let matrix = collider.shape_matrix(place.matrix);
    if !matrix.is_finite() {
        return Some(preview);
    }
    let (scale, rotation, position) = matrix.to_scale_rotation_translation();
    preview.pose = Mat4::from_rotation_translation(rotation, position);
    let file = model_file(entity, &collider, root);
    preview.status = previews.preview(collider, scale, file, keys);
    Some(preview)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use vibe_scene::ComponentData;

    #[test]
    fn req_editor_280_the_selected_collider_wire_uses_its_pose_even_without_a_mesh() {
        let dir = tempfile::tempdir().expect("private session");
        let mut session = EditorSession::with_preferences_path(dir.path().join("prefs"));
        session.new_scene();
        assert!(session.create_entity("Box"));
        let doc = session.active_document_mut().expect("scene");
        let entity = &mut doc.entities[0];
        let id = entity.id;
        entity.components.insert(
            "Collider".to_owned(),
            ComponentData(json!({
                "shape":{"Box":{"half_extents":[0.5,0.25,0.125]}},
                "local_position":[1.,0.,0.], "local_rotation_degrees":[0.,0.,90.]
            })),
        );
        entity.transform.scale = Vec3::new(2., 1., 1.);
        session.set_selection(vec![id]);
        assert!(!session.prepare_collider_previews());
        let preview = &session.collider_previews()[0];
        assert!(preview.shown);
        let WireStatus::Ready(edges) = &preview.status else {
            panic!("no wire")
        };
        assert_eq!(edges.len(), 12);
        let corners: Vec<_> = edges
            .iter()
            .flatten()
            .map(|p| preview.pose.transform_point3(*p))
            .collect();
        let min = corners.iter().copied().reduce(Vec3::min).expect("corners");
        let max = corners.iter().copied().reduce(Vec3::max).expect("corners");
        assert!(min.abs_diff_eq(Vec3::new(1.75, -1., -0.125), 1e-4));
        assert!(max.abs_diff_eq(Vec3::new(2.25, 1., 0.125), 1e-4));
        session.set_hidden(id, true);
        session.prepare_collider_previews();
        assert!(!session.collider_previews()[0].shown);
        session.set_selection(Vec::new());
        session.prepare_collider_previews();
        assert!(session.collider_previews().is_empty());
    }
}

#[cfg(test)]
#[path = "collider_preview_model_tests.rs"]
pub(in crate::session) mod model_tests;
