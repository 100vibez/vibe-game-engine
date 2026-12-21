//! A Shift drag starts from the original transforms at every pointer position.
use super::{has_ancestor_in, rotation_of, EditorSession, Uuid, Vec3};
use crate::session::Alignment;
use vibe_renderer::Ray;

impl EditorSession {
    pub(in crate::session) fn moves_with(&self, id: Uuid, roots: &[Uuid]) -> bool {
        roots.contains(&id)
            || self
                .active_document()
                .is_some_and(|doc| has_ancestor_in(doc, id, roots))
    }

    pub(crate) fn begin_slide(&mut self, id: Uuid) -> bool {
        if !self.begin_transform_drag(id) {
            return false;
        }
        let usable = self.transform_drag.as_ref().is_some_and(|drag| {
            drag.start.iter().all(|item| {
                let d = item.parent.determinant();
                d.is_finite() && d != 0. && item.parent.inverse().is_finite()
            })
        });
        if !usable {
            self.transform_drag = None;
        }
        usable
    }

    pub(crate) fn slide(&mut self, ray: &Ray, eye: Vec3, alignment: Alignment) {
        let Some(drag) = &self.transform_drag else {
            return;
        };
        let roots: Vec<_> = drag.start.iter().map(|d| d.id).collect();
        let lead = drag.start[0];
        let hit = self.surface(ray, eye, &roots, None);
        let mut local = lead.transform;
        local.position = lead.parent.inverse().transform_point3(hit.point);
        if let Some(normal) = hit.normal.filter(|_| alignment != Alignment::Off) {
            let parent = rotation_of(lead.parent);
            let world = (parent * local.rotation).normalize();
            local.rotation = (parent.inverse() * alignment.turn(world, normal)).normalize();
        }
        self.apply_drag(local, true);
    }
}
