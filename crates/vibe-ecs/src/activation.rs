//! Runtime activation (REQ-CORE-028). Local choices and their inherited result
//! are separate. A table filter excludes entire inactive groups before iteration.
use crate::{Commands, Entity, Parent, Tick, Without, World};
use std::collections::{BTreeMap, BTreeSet};

/// The engine places this marker on effectively inactive entities.
/// To change activation, use [World::set_active] or [Commands::set_active].
pub struct Inactive(());
crate::component!(Inactive);

/// Query filter for entities that are on and have no inactive ancestor.
pub type Active = Without<Inactive>;

struct LocallyOff;
crate::component!(LocallyOff);

#[derive(Default)]
struct Activation {
    requests: BTreeMap<Entity, bool>,
    moved: BTreeSet<Entity>,
    changes: Vec<Entity>,
    cutoff: Option<Tick>,
    running: bool,
}
crate::resource!(Activation);

impl World {
    /// Whether a live entity is locally on, regardless of its ancestors.
    #[must_use]
    pub fn is_locally_active(&self, entity: Entity) -> bool {
        self.contains(entity) && self.get::<LocallyOff>(entity).is_none()
    }

    /// Whether this entity participates now. Missing entities return false.
    #[must_use]
    pub fn is_active(&self, entity: Entity) -> bool {
        self.contains(entity) && self.get::<Inactive>(entity).is_none()
    }

    /// Asks for a local choice before the next Input. The last request wins.
    /// Returns false for a missing entity. Despawning cancels its requests.
    pub fn set_active(&mut self, entity: Entity, on: bool) -> bool {
        if !self.contains(entity) {
            return false;
        }
        self.init_resource::<Activation>();
        self.resource_mut::<Activation>()
            .requests
            .insert(entity, on);
        true
    }

    /// Starts a freshly spawned branch off immediately. Call during construction,
    /// before the branch participates. Rejects entities from an earlier boundary.
    pub fn start_inactive(&mut self, entity: Entity) -> bool {
        if !self.new_entity(entity) {
            return false;
        }
        self.init_resource::<Activation>();
        self.insert(entity, LocallyOff);
        self.resource_mut::<Activation>().moved.insert(entity);
        for child in self.with_descendants(entity) {
            if self.new_entity(child) && self.is_active(child) {
                self.insert(child, Inactive(()));
            }
        }
        true
    }

    fn new_entity(&self, entity: Entity) -> bool {
        let world = self.library();
        let Ok(found) = world.get_entity(entity.library()) else {
            return false;
        };
        self.get_resource::<Activation>()
            .and_then(|state| state.cutoff)
            .is_none_or(|cutoff| {
                found
                    .spawn_tick()
                    .is_newer_than(cutoff, world.read_change_tick())
            })
    }

    /// Entities whose effective state changed at the last frame boundary.
    /// Handles of entities removed since that boundary can still be present.
    #[must_use]
    pub fn activation_changes(&self) -> &[Entity] {
        self.get_resource::<Activation>()
            .map_or(&[], |state| state.changes.as_slice())
    }

    /// Advances a standalone world's activation boundary. An app does this
    /// automatically and ignores calls made by systems during a frame.
    pub fn apply_activation(&mut self) {
        self.init_resource::<Activation>();
        if self.resource::<Activation>().running {
            return;
        }
        let (requests, mut roots) = {
            let mut state = self.resource_mut::<Activation>();
            state.changes.clear();
            (
                std::mem::take(&mut state.requests),
                std::mem::take(&mut state.moved),
            )
        };
        for (entity, on) in requests {
            if !self.contains(entity) || self.is_locally_active(entity) == on {
                continue;
            }
            if on {
                self.remove::<LocallyOff>(entity);
            } else {
                self.insert(entity, LocallyOff);
            }
            roots.insert(entity);
        }
        // Resolve only after all choices have been installed: two opposing
        // changes must not briefly remove and re-add a physics body.
        for root in roots {
            if !self.contains(root) {
                continue;
            }
            self.resolve_branch(root);
        }
        let cutoff = self.library_mut().increment_change_tick();
        self.resource_mut::<Activation>().cutoff = Some(cutoff);
    }

    fn resolve_branch(&mut self, root: Entity) {
        for child in self.with_descendants(root) {
            let on = self.is_locally_active(child)
                && self
                    .ancestors(child)
                    .iter()
                    .all(|&a| self.get::<LocallyOff>(a).is_none());
            if self.mark(child, on) {
                self.resource_mut::<Activation>().changes.push(child);
            }
        }
    }

    fn mark(&mut self, entity: Entity, on: bool) -> bool {
        if self.is_active(entity) == on {
            return false;
        }
        if on {
            self.remove::<Inactive>(entity);
        } else {
            self.insert(entity, Inactive(()));
        }
        true
    }

    pub(crate) fn running_frame(&mut self, running: bool) {
        self.resource_mut::<Activation>().running = running;
    }

    pub(crate) fn parent_changed(&mut self, child: Entity) {
        if !self.contains(child) {
            return;
        }
        let on = self.inherits_activity(child);
        if self.is_active(child) == on {
            return;
        }
        self.resource_mut::<Activation>().moved.insert(child);
        if self.new_entity(child) && self.mark(child, on) {
            // During construction parents and children may be attached in
            // either order. Already participating descendants wait a frame.
            self.inherit_new_children(child);
        }
    }

    fn inherits_activity(&self, child: Entity) -> bool {
        self.is_locally_active(child)
            && self
                .get::<Parent>(child)
                .is_none_or(|p| self.get::<Inactive>(p.0).is_none())
    }

    fn inherit_new_children(&mut self, root: Entity) {
        for child in self.with_descendants(root).into_iter().skip(1) {
            if self.new_entity(child) {
                self.mark(child, self.inherits_activity(child));
            }
        }
    }
}

pub(super) fn changed(world: &mut bevy_ecs::world::DeferredWorld<'_>, child: Entity) {
    // An ordinary attachment between two active entities needs no work.
    let inactive = |entity: Entity| world.get::<Inactive>(entity.library()).is_some();
    if inactive(child)
        || world
            .get::<Parent>(child.library())
            .is_some_and(|p| inactive(p.0))
    {
        world
            .commands()
            .queue(move |w: &mut bevy_ecs::world::World| World::wrap_mut(w).parent_changed(child));
    }
}

impl Commands<'_, '_> {
    /// Queue a local choice for the next frame boundary.
    pub fn set_active(&mut self, entity: Entity, on: bool) {
        self.queue_for_world(move |world| {
            world.set_active(entity, on);
        });
    }

    /// Initialize a newly spawned branch off when the commands are applied.
    pub fn start_inactive(&mut self, entity: Entity) {
        self.queue_for_world(move |world| {
            world.start_inactive(entity);
        });
    }
}
