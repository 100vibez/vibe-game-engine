//! Short rays through the temporary lid pattern. A point disappears as its ray clears stone.
use crate::{projection::Receiver, shadow::Shadow};
use vibe_engine::prelude::*;

pub(super) struct Stars {
    surfaces: Vec<Mat4>,
    dots: Vec<(Vec3, Entity)>,
}
impl Stars {
    pub(super) fn new(world: &mut World) -> Self {
        let surfaces = world
            .query_filtered::<&Transform, (With<Collider>, With<Mesh>)>()
            .iter(world)
            .map(|t| t.to_matrix().inverse())
            .collect();
        let mut dots = Vec::new();
        for i in 0..66 {
            let angle = i as f32 * 2.399_963;
            let y = ((i % 11) as f32 - 6.0) / 8.0;
            let r = (1.0 - y * y).sqrt();
            let dir = Vec3::new(angle.cos() * r, y, angle.sin() * r);
            let radius = 0.010 + 0.0007 * ((i * 17) % 11) as f32;
            let strength = 4.5 + 0.32 * ((i * 13) % 9) as f32;
            let sprite = super::footfalls::pictures::sprite(55)
                .with_facing(SpriteFacing::Camera)
                .with_color((Vec3::new(1.0, 0.48, 0.12) * strength).extend(1.0));
            let t = Transform::from_xyz(0.0, -100.0, 0.0).with_scale(Vec3::splat(radius));
            let e = world.spawn((t, GlobalTransform::from(t), sprite));
            dots.push((dir, e));
        }
        Self { surfaces, dots }
    }
    pub(super) fn draw(
        &self,
        world: &mut World,
        at: Vec3,
        aperture: f32,
        plane: Receiver,
        shadow: &Shadow,
    ) {
        for &(dir, e) in &self.dots {
            let distance = if aperture < 0.5 {
                self.hit_distance(at, dir, plane, shadow)
            } else {
                5.0
            };
            let mut dot = world.get_mut::<Transform>(e).expect("star dot");
            dot.position = if distance < 5.0 {
                at + dir * (distance - 0.017)
            } else {
                Vec3::Y * -100.0
            };
        }
    }
    fn hit_distance(&self, at: Vec3, dir: Vec3, plane: Receiver, shadow: &Shadow) -> f32 {
        let stone = self
            .surfaces
            .iter()
            .filter_map(|inv| box_hit(inv.transform_point3(at), inv.transform_vector3(dir)))
            .fold(5.0, f32::min);
        let t = (plane.origin.y - at.y) / dir.y;
        if t > 0.0
            && t < stone
            && shadow
                .surfaces()
                .any(|p| p.contains(plane.local(at + dir * t)))
        {
            t
        } else {
            stone
        }
    }
}

fn box_hit(at: Vec3, dir: Vec3) -> Option<f32> {
    let mut enter = 0.0_f32;
    let mut exit = 5.0_f32;
    for axis in 0..3 {
        if dir[axis].abs() < 1e-7 {
            if at[axis].abs() > 0.5 {
                return None;
            }
        } else {
            let a = (-0.5 - at[axis]) / dir[axis];
            let b = (0.5 - at[axis]) / dir[axis];
            enter = enter.max(a.min(b));
            exit = exit.min(a.max(b));
        }
    }
    (enter > 0.07 && enter <= exit).then_some(enter)
}
