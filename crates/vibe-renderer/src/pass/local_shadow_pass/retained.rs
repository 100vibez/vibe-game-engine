//! Decides whether a physical depth layer still contains the required caster depths.
use std::collections::HashSet;
use std::sync::{Arc, RwLock, Weak};

use glam::Mat4;
use vibe_core::ecs::Entity;

use crate::{culling::Frustum, objects::ObjectTable, pass::PassResources, work::LampMapRedraw};

#[derive(Default)]
pub(super) struct Retained {
    layers: Vec<Layer>,
    table: Weak<RwLock<ObjectTable>>,
    world: u64,
    frame: u32,
    submission: Option<Arc<crate::graph::GraphSubmission>>,
}

struct Layer {
    owner: Option<(Entity, bool, usize)>,
    matrix: Mat4,
    excluded: Option<Arc<HashSet<Entity>>>,
}

impl Retained {
    /// Untracked callers redraw every used layer on every submission. Their
    /// writers may share an array until a tracked frame could keep its depth.
    /// Detach on an empty frame too, before forgetting the last writers.
    pub(super) fn needs_isolation(&self, next: &PassResources) -> bool {
        if self.layers.is_empty() {
            return false;
        }
        match &self.submission {
            Some(writer) => writer.pending(),
            None => next.shadow_submission.is_some() || next.local_shadow_matrices.is_empty(),
        }
    }

    fn unconfirmed(&self) -> bool {
        !self.layers.is_empty() && !self.submission.as_ref().is_some_and(|s| s.accepted())
    }

    pub(super) fn begin(
        &mut self,
        resources: &PassResources,
        table: &ObjectTable,
        new_array: bool,
    ) -> Option<LampMapRedraw> {
        use LampMapRedraw as R;
        let objects = resources
            .objects
            .as_ref()
            .expect("the object table is locked");
        let reason = if self.layers.is_empty() {
            Some(R::NewLayer)
        } else if self.unconfirmed() || resources.shadow_submission.is_none() {
            Some(R::Unconfirmed)
        } else if new_array {
            Some(R::NewLayer)
        } else if self.world != resources.shadow_world
            || resources.shadow_world == 0
            || !self.table.ptr_eq(&Arc::downgrade(objects))
        {
            Some(R::Scene)
        } else if self.frame.wrapping_add(1) != table.frame() {
            Some(R::FrameGap)
        } else {
            None
        };
        self.layers.truncate(resources.local_shadow_matrices.len());
        self.table = Arc::downgrade(objects);
        self.world = resources.shadow_world;
        self.frame = table.frame();
        self.submission.clone_from(&resources.shadow_submission);
        reason
    }

    pub(super) fn layer(
        &mut self,
        index: usize,
        resources: &PassResources,
        table: &ObjectTable,
        reset: Option<LampMapRedraw>,
    ) -> Option<LampMapRedraw> {
        let next = Layer {
            matrix: resources.local_shadow_matrices[index],
            owner: resources.shadow_owners.get(index).copied().flatten(),
            excluded: resources
                .local_shadow_exclusions
                .get(index)
                .cloned()
                .flatten(),
        };
        let Some(old) = self.layers.get_mut(index) else {
            self.layers.push(next);
            return Some(reset.unwrap_or(LampMapRedraw::NewLayer));
        };
        let reason = reset.or_else(|| old.changed(&next, table));
        *old = next;
        reason
    }
}

impl Layer {
    fn changed(&self, next: &Self, table: &ObjectTable) -> Option<LampMapRedraw> {
        use LampMapRedraw as R;
        if next.owner.is_none() || self.owner != next.owner {
            return Some(R::Owner);
        }
        if self.matrix != next.matrix {
            return Some(R::Projection);
        }
        if self.excluded != next.excluded {
            return Some(R::Exclusions);
        }
        if table.changes().is_empty() {
            return None;
        }
        let frustum = Frustum::from_view_proj(&next.matrix);
        table
            .caster_changes()
            .any(|(entity, bounds)| {
                !next
                    .excluded
                    .as_ref()
                    .is_some_and(|set| set.contains(&entity))
                    && frustum.intersects_sphere(bounds.center, bounds.radius)
            })
            .then_some(R::Caster)
    }
}
