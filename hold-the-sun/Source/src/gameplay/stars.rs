//! Short rays through the temporary lid pattern. A point disappears as its ray clears stone.
use crate::{projection::Receiver, shadow::Shadow};
use vibe_engine::prelude::*;

pub(super) struct Stars {
    surfaces: Vec<Mat4>,
    dots: Vec<(Vec3, f32, Entity)>,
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
                .with_facing(SpriteFacing::Entity)
                .with_color((Vec3::new(1.0, 0.48, 0.12) * strength).extend(1.0));
            let t = Transform::from_xyz(0.0, -100.0, 0.0).with_scale(Vec3::splat(radius));
            let e = world.spawn((t, GlobalTransform::from(t), sprite));
            dots.push((dir, radius, e));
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
        for &(dir, radius, e) in &self.dots {
            let hit = (aperture < 0.5)
                .then(|| self.hit(at, dir, plane, shadow))
                .flatten();
            let mut dot = world.get_mut::<Transform>(e).expect("star dot");
            if let Some(hit) = hit {
                *dot = hit.spot(at, dir, radius);
            } else {
                dot.position = Vec3::Y * -100.0;
            }
        }
    }

    fn hit(&self, at: Vec3, dir: Vec3, plane: Receiver, shadow: &Shadow) -> Option<Hit> {
        let stone = self
            .surfaces
            .iter()
            .filter_map(|inv| box_hit(*inv, at, dir))
            .min_by(|a, b| a.t.total_cmp(&b.t));
        let normal = plane.across.cross(plane.along).normalize();
        let t = (plane.origin - at).dot(normal) / dir.dot(normal);
        if t > 0.07
            && t < stone.map_or(5.0, |h| h.t)
            && shadow
                .surfaces()
                .any(|p| p.contains(plane.local(at + dir * t)))
        {
            Some(Hit { t, normal })
        } else {
            stone
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Hit {
    pub(super) t: f32,
    pub(super) normal: Vec3,
}

impl Hit {
    pub(super) fn spot(self, at: Vec3, dir: Vec3, opening: f32) -> Transform {
        let normal = self.normal * -self.normal.dot(dir).signum();
        let across = normal
            .cross(dir)
            .try_normalize()
            .unwrap_or_else(|| normal.any_orthonormal_vector());
        let along = across.cross(normal);
        let radius = opening * (0.32 + self.t * 0.68);
        let stretch = normal.dot(dir).abs().max(0.18);
        Transform::from_position(at + self.t * dir + normal * 0.002)
            .with_rotation(Quat::from_mat3(&glam::Mat3::from_cols(
                along, across, normal,
            )))
            .with_scale(Vec3::new(radius / stretch, radius, 1.0))
    }
}

fn box_hit(inv: Mat4, origin: Vec3, direction: Vec3) -> Option<Hit> {
    let at = inv.transform_point3(origin);
    let dir = inv.transform_vector3(direction);
    let mut enter = 0.0_f32;
    let mut exit = 5.0_f32;
    let mut face = 0;
    for axis in 0..3 {
        if dir[axis].abs() < 1e-7 {
            if at[axis].abs() > 0.5 {
                return None;
            }
            continue;
        }
        let a = (-0.5 - at[axis]) / dir[axis];
        let b = (0.5 - at[axis]) / dir[axis];
        if a.min(b) > enter {
            enter = a.min(b);
            face = axis;
        }
        exit = exit.min(a.max(b));
    }
    if enter <= 0.07 || enter > exit {
        return None;
    }
    let mut normal = Vec3::ZERO;
    normal[face] = -dir[face].signum();
    Some(Hit {
        t: enter,
        normal: inv.transpose().transform_vector3(normal).normalize(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spots_follow_the_face_and_widen_with_distance_and_incidence() {
        let inv = Mat4::from_scale_rotation_translation(
            Vec3::new(0.5, 2.0, 3.0),
            Quat::from_rotation_y(0.4),
            Vec3::new(1.0, 2.0, 3.0),
        )
        .inverse();
        let normal = Quat::from_rotation_y(0.4) * Vec3::X;
        let dir = -normal;
        let at = Vec3::new(1.0, 2.0, 3.0) + normal * 2.0;
        let hit = box_hit(inv, at, dir).expect("rotated box");
        let near = hit.spot(at, dir, 0.015);
        assert!(near.rotation.mul_vec3(Vec3::Z).dot(normal) > 0.99999);
        let far = Hit { t: 3.0, ..hit }.spot(at, dir, 0.015);
        assert!(far.scale.y > near.scale.y);
        let oblique = (dir + Vec3::Y * 2.0).normalize();
        let grazing = hit.spot(at, oblique, 0.015);
        assert!(grazing.scale.x > 2.0 * near.scale.x);
        assert!(grazing.rotation.mul_vec3(Vec3::X).dot(Vec3::Y).abs() > 0.999);
    }
}
