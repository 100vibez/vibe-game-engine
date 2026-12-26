//! Which glowing entities of the table a lamp stands for (REQ-RND-102).

use std::collections::HashSet;

use glam::Vec3;
use vibe_core::ecs::Entity;
use vibe_renderer::gi::TraceObject;

use crate::render::lamp_body::{Body, Glow, Why};
use crate::render::state::RenderState;

/// The box around the glowing ones among the objects of an entity.
pub(super) fn box_of_glow(objects: &[TraceObject]) -> Option<(Vec3, Vec3)> {
    let glowing = objects
        .iter()
        .filter(|object| object.emissive.max_element() > 0.0);
    let boxes = glowing.map(|object| {
        let bounds = object.mesh.bounds();
        (
            bounds.center - bounds.half_size,
            bounds.center + bounds.half_size,
        )
    });
    boxes.reduce(|(low, high), other| (low.min(other.0), high.max(other.1)))
}

impl RenderState {
    /// Leaves out the glow of the bodies of lit lamps from the scene of the rays, where the
    /// lamps are counted.
    pub(in crate::render::state) fn leave_out_lamp_bodies(&mut self, glow: &Glow) {
        let known = &self.known.entities;
        let glowing = known.iter().filter(|known| known.glow.is_some());
        let glows: HashSet<Entity> = glowing.map(|known| known.entity).collect();
        let bodies = || {
            let body = |known: &super::KnownEntity| {
                let (low, high) = known.glow?;
                Some(Body {
                    entity: known.entity,
                    to_world: known.transform,
                    low,
                    high,
                })
            };
            known.iter().filter_map(body).collect()
        };
        let stood_for = self.known.lamp_bodies.judge(glow, &glows, bodies);
        let mut table = self.objects.write().expect("object table lock poisoned");
        table.leave_out_glow(stood_for);
    }

    /// Every glowing entity, with its lamp and why it has it, if it has one.
    pub(crate) fn glowing(&self) -> impl Iterator<Item = (Entity, Option<(Entity, Why)>)> + '_ {
        self.known.lamp_bodies.all()
    }

    /// Says whether an author works on the scene, so that the bodies of lamps are looked for
    /// again in every frame.
    pub(crate) fn set_edited(&mut self, edited: bool) {
        self.known.lamp_bodies.set_edited(edited);
    }
}
