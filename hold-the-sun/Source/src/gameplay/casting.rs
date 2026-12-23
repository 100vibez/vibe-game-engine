//! The physical caster, retained footing and drawn support share one projection.
use super::Play;
use vibe_engine::prelude::*;

impl Play {
    pub(super) fn cast(&mut self, world: &mut World, dt: f32) {
        let lamp = self.light();
        let plane = self.scene.receiver;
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
        let post = world.get::<Transform>(self.scene.caster).expect("post");
        self.scene.projection.refresh(post.to_matrix(), lamp, plane);
        let preview = self.scene.projection.footprint.as_ref();
        self.shadow
            .update(self.bowl.is_open(), self.bowl.resting(), lamp, preview, dt);
        let landing = plane
            .local(Vec3::new(0.0, 0.0, self.scene.banks.far_lip()))
            .y;
        self.bridge.sync(
            world,
            plane,
            &self.shadow,
            preview.filter(|_| self.bowl.is_open() && !self.shadow.is_patch()),
            landing,
            dt,
        );
    }
}
