//! The far end closes when it lands. A stroke travels down the edges on arrival or capture.
use crate::projection::{Path, Receiver};
use vibe_engine::prelude::{Entity, GlobalTransform, Sprite, Transform, Vec2, Vec3, World};

#[derive(Default)]
pub(super) struct Outline {
    segments: Vec<(Entity, f32, f32)>,
    landed: bool,
    closed: bool,
    elapsed: f32,
    phase: f32,
}

impl Outline {
    pub(super) fn catch(&mut self) {
        self.elapsed = 0.0;
    }

    pub(super) fn clear(&mut self, world: &mut World) {
        for (entity, _, _) in self.segments.drain(..) {
            world.despawn(entity);
        }
    }

    pub(super) fn build(&mut self, world: &mut World, plane: Receiver, path: &Path, landing: f32) {
        let end = path.0.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let lands = end >= landing;
        if lands != self.landed {
            self.elapsed = 0.0;
        }
        self.landed = lands;
        for (&a, &b) in path.0.iter().zip(path.0.iter().cycle().skip(1)) {
            let far = (a.y - end).abs() < 0.005 && (b.y - end).abs() < 0.005;
            if far && !lands {
                self.edge(world, plane, a, a.lerp(b, 0.2), true, landing);
                self.edge(world, plane, a.lerp(b, 0.8), b, true, landing);
            } else {
                self.edge(world, plane, a, b, false, landing);
            }
        }
    }

    fn edge(
        &mut self,
        world: &mut World,
        plane: Receiver,
        a: Vec2,
        b: Vec2,
        dim: bool,
        landing: f32,
    ) {
        let length = a.distance(b);
        if length < 0.001 {
            return;
        }
        let steps = (length / 0.4).ceil() as usize;
        let delta = plane.world(b) - plane.world(a);
        let rot = super::footfalls::pictures::stroke(delta);
        for i in 0..steps {
            let mid = a.lerp(b, (i as f32 + 0.5) / steps as f32);
            let t = Transform::from_position(plane.world(mid) + Vec3::Y * 0.012)
                .with_rotation(rot)
                .with_scale(Vec3::new(0.018, length / steps as f32, 1.0));
            let stripe = super::footfalls::pictures::sprite(56).with_pixels_per_unit(160.0);
            let entity = world.spawn((t, GlobalTransform::from(t), stripe));
            let along = ((mid.y - plane.min.y) / (landing - plane.min.y)).clamp(0.0, 1.08);
            self.segments
                .push((entity, along, if dim { 0.25 } else { 1.0 }));
        }
    }

    pub(super) fn animate(&mut self, world: &mut World, closed: bool, dt: f32) {
        if closed != self.closed {
            self.elapsed = 0.0;
        }
        self.closed = closed;
        self.elapsed += dt;
        self.phase += dt;
        for &(entity, along, brightness) in &self.segments {
            let wave = (self.phase * 18.0 + along * 16.0).sin();
            let stroke = if self.landed || closed {
                (1.0 - ((self.elapsed / 0.4 - along) / 0.15).abs()).max(0.0)
            } else {
                0.0
            };
            let firm = closed && self.elapsed / 0.4 >= along;
            let mut t = world.get_mut::<Transform>(entity).expect("edge");
            t.scale.x = if firm { 0.008 } else { 0.0065 + 0.0007 * wave };
            let fleck = 0.86 + 0.14 * (along * 47.0).sin();
            let level = brightness * fleck * (1.0 - 0.52 * along.min(1.0));
            let pale = Vec3::new(0.82, 0.75, 0.65);
            let hue = Vec3::new(1.0, 0.43, 0.18).lerp(pale, along.min(1.0));
            world.get_mut::<Sprite>(entity).expect("edge").color =
                (hue * (level + stroke * 3.2)).extend(1.0).to_array();
        }
    }
}
