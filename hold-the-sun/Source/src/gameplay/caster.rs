//! The scene collider supplies the local hull. A round post uses every fourth
//! rim vertex of its 96-sided model, so support stays within the drawn shadow.
use crate::projection::{box_vertices, project, Part, Path, Receiver};
use vibe_engine::prelude::*;

pub(super) struct Caster {
    vertices: Vec<Vec3>,
    inputs: Option<(Mat4, Vec3)>,
    pub(super) footprint: Option<Path>,
}

impl Caster {
    pub(super) fn new(collider: &Collider) -> Option<Self> {
        let vertices = match &collider.shape {
            ColliderShape::Box { half_extents } => {
                box_vertices().map(|p| p * *half_extents * 2.0).to_vec()
            }
            ColliderShape::Cylinder {
                radius,
                half_height,
            } => (0..24)
                .flat_map(|i| {
                    let (z, x) = (std::f32::consts::TAU * i as f32 / 24.0).sin_cos();
                    [-half_height, *half_height].map(|y| Vec3::new(x * radius, y, z * radius))
                })
                .collect(),
            _ => return None,
        };
        let rotation = collider.local_rotation();
        Some(Self {
            vertices: vertices
                .into_iter()
                .map(|p| collider.local_position + rotation * p)
                .collect(),
            inputs: None,
            footprint: None,
        })
    }

    /// The receiver is fixed for the lifetime of this scene.
    pub(super) fn refresh(&mut self, transform: Mat4, lamp: Vec3, plane: Receiver) -> bool {
        if self.inputs == Some((transform, lamp)) {
            return false;
        }
        self.footprint = project(
            &Part {
                marked: true,
                transform,
                vertices: &self.vertices,
            },
            lamp,
            plane,
        );
        self.inputs = Some((transform, lamp));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_round_caster_uses_every_fourth_rim_vertex_and_lands_within_the_visible_edge() {
        let mut caster = Caster::new(&Collider::cylinder(0.6, 0.4)).expect("column");
        assert_eq!(caster.vertices.len(), 48);
        for (i, pair) in caster.vertices.as_chunks::<2>().0.iter().enumerate() {
            let angle = std::f32::consts::TAU * (4 * i) as f32 / 96.0;
            let (z, x) = angle.sin_cos();
            for (&point, y) in pair.iter().zip([-0.6, 0.6]) {
                assert!(point.distance(Vec3::new(0.4 * x, y, 0.4 * z)) < 1e-6);
            }
        }
        let plane = Receiver {
            origin: Vec3::ZERO,
            across: Vec3::X,
            along: Vec3::NEG_Z,
            min: Vec2::new(-2.5, -0.2),
            max: Vec2::new(2.5, 6.5),
        };
        caster.refresh(
            Mat4::from_translation(Vec3::new(0.0, 0.6, 0.1)),
            Vec3::new(0.0, 1.5, 1.6),
            plane,
        );
        let path = caster.footprint.expect("shadow on far bank");
        for sign in [-1.0, 1.0] {
            assert!(path.contains(Vec2::new(sign * 1.986, 6.0)));
            assert!(!path.contains(Vec2::new(sign * 1.988, 6.0)));
        }
        assert!(path.contains(Vec2::new(0.0, 6.49)));
    }
    #[test]
    fn a_still_post_reuses_its_projection_until_the_lamp_or_post_moves() {
        let mut caster = Caster::new(&Collider::cylinder(0.6, 0.4)).expect("column");
        let plane = Receiver {
            origin: Vec3::ZERO,
            across: Vec3::X,
            along: Vec3::NEG_Z,
            min: Vec2::new(-3.0, -0.5),
            max: Vec2::new(3.0, 9.0),
        };
        let transform = Mat4::from_translation(Vec3::new(0.0, 0.6, 0.1));
        let lamp = Vec3::new(0.0, 1.5, 1.6);
        assert!(caster.refresh(transform, lamp, plane));
        let initial = caster.footprint.clone().expect("shadow");
        for _ in 0..40 {
            assert!(!caster.refresh(transform, lamp, plane));
        }
        assert!(caster.refresh(transform, lamp + Vec3::X * 0.1, plane));
        assert_ne!(caster.footprint.as_ref(), Some(&initial));
        assert!(caster.refresh(Mat4::IDENTITY, lamp + Vec3::X * 0.1, plane));
        assert!(caster.refresh(transform, lamp, plane));
        assert_eq!(caster.footprint, Some(initial));
    }
}
