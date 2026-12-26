//! The ray geometry of a raster frame, with the current transforms from its object table.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

use glam::Mat4;
use vibe_core::ecs::Entity;
use wgpu::{CommandEncoder, Device};

use super::{RayError, RayScene, LAMP_SHADOW_MASK};
use crate::graph::GraphSubmission;

/// Stable correspondence between a ray instance and its raster entity, piece and mesh version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RasterInstanceKey {
    pub entity: Entity,
    pub piece: u32,
    pub mesh_version: u64,
}

/// Geometry and transforms captured together with the raster table. The scene keeps its BLASes
/// between frames. The consumer records new instance transforms before its queries, in the
/// same encoder, and earlier command buffers retain their previously bound snapshots.
#[derive(Clone)]
pub struct RasterRaySnapshot {
    scene: Arc<Mutex<RayScene>>,
    transforms: Vec<Mat4>,
    keys: Vec<RasterInstanceKey>,
    exclusions: Option<Arc<HashSet<Entity>>>,
}

impl RasterRaySnapshot {
    /// A frame's immutable raster transforms paired with the current ray topology.
    pub fn new(
        scene: Arc<Mutex<RayScene>>,
        transforms: Vec<Mat4>,
        keys: Vec<RasterInstanceKey>,
    ) -> Self {
        assert_eq!(transforms.len(), keys.len(), "one key per ray instance");
        Self {
            scene,
            transforms,
            keys,
            exclusions: None,
        }
    }

    /// Apply the traced lamp's current entity and descendant membership to this frame.
    #[must_use]
    pub fn with_lamp_exclusions(mut self, excluded: Option<Arc<HashSet<Entity>>>) -> Self {
        self.exclusions = excluded.filter(|set| !set.is_empty());
        self
    }

    pub(super) fn same_lamp_membership(&self, previous: &Self) -> bool {
        self.exclusions == previous.exclusions
    }

    /// Whether history can still describe the same geometry, including all rigid transforms.
    #[must_use]
    pub fn same_geometry(&self, previous: &Self) -> bool {
        Arc::ptr_eq(&self.scene, &previous.scene)
            && self.keys == previous.keys
            && self.transforms == previous.transforms
            && self.same_lamp_membership(previous)
    }

    /// Match the previous world transforms to the current instance order, even after an
    /// admission, despawn or material edit. New geometry starts with its current transform.
    pub(super) fn previous_transforms<'a>(
        &'a self,
        previous: &'a Self,
    ) -> (&'a [Mat4], Cow<'a, [Mat4]>) {
        if self.keys == previous.keys {
            return (&self.transforms, Cow::Borrowed(&previous.transforms));
        }
        let before: HashMap<_, _> = previous
            .keys
            .iter()
            .copied()
            .zip(previous.transforms.iter().copied())
            .collect();
        let aligned = self
            .keys
            .iter()
            .zip(&self.transforms)
            .map(|(key, current)| before.get(key).copied().unwrap_or(*current))
            .collect();
        (&self.transforms, Cow::Owned(aligned))
    }

    /// Record any changes in the raster instance list before using the scene in this encoder.
    ///
    /// `recording` is the token of the recording of the graph that the encoder belongs to.
    /// With it the scene builds again in a later frame what the queue refused in this one
    /// (REQ-RND-107). Without it the caller submits the encoder and checks that itself.
    pub fn prepare(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        recording: Option<&Arc<GraphSubmission>>,
    ) -> Result<MutexGuard<'_, RayScene>, RayError> {
        let mut scene = self.scene.lock().expect("ray snapshot lock poisoned");
        let masks: Vec<_> = self
            .keys
            .iter()
            .zip(scene.instance_masks())
            .map(|(key, mask)| {
                if self
                    .exclusions
                    .as_ref()
                    .is_some_and(|set| set.contains(&key.entity))
                {
                    mask & !LAMP_SHADOW_MASK
                } else {
                    mask | LAMP_SHADOW_MASK
                }
            })
            .collect();
        scene.update_in(device, (encoder, recording), &self.transforms, &masks)?;
        Ok(scene)
    }
}
