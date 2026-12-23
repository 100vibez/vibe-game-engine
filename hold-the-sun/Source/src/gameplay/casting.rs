//! The physical caster, retained footing and drawn support share one projection.
use super::Play;
use crate::projection::{box_vertices, project, Part};
use vibe_engine::prelude::*;

impl Play {
    pub(super) fn cast(&mut self, world: &mut World, dt: f32) {
        let lamp = self.light();
        let plane = self.scene.receiver;
        let t = world.get::<Transform>(self.scene.caster).expect("post");
        let preview = project(
            &Part {
                marked: true,
                transform: t.to_matrix(),
                vertices: &box_vertices(),
            },
            lamp,
            plane,
        );
        let feet = plane.local(self.feet(world));
        let on_bridge = world
            .get::<CharacterState>(self.player)
            .is_some_and(|state| {
                state.grounded && state.ground.is_some_and(|g| self.bridge.is_support(g))
            });
        self.shadow
            .keep_footing(self.bowl.is_open(), feet, on_bridge);
        let ground = self.feet(world);
        let landed =
            ground.z >= self.scene.banks.near_lip() || ground.z <= self.scene.banks.far_lip();
        self.shadow.leave_footing(feet, landed);
        self.shadow.update(
            self.bowl.is_open(),
            self.bowl.resting(),
            lamp,
            preview.as_ref(),
            dt,
        );
        let landing = plane
            .local(Vec3::new(0.0, 0.0, self.scene.banks.far_lip()))
            .y;
        self.bridge.sync(
            world,
            plane,
            &self.shadow,
            preview
                .as_ref()
                .filter(|_| self.bowl.is_open() && !self.shadow.is_patch()),
            landing,
            dt,
        );
    }
}
