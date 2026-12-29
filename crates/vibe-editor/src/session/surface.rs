//! Placement of model origins on drawn triangles (REQ-EDITOR-279, ADR-0149).
use std::collections::HashMap;
use std::path::Path;

use glam::{Mat4, Quat, Vec3};
use uuid::Uuid;
use vibe_renderer::Ray;

use super::{EditorSession, Look};

#[derive(Default, Clone, Copy, PartialEq)]
pub(crate) enum Alignment {
    #[default]
    Off,
    Up,
    Front,
}

impl Alignment {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Off => "Surface alignment: Off",
            Self::Up => "Surface alignment: Up",
            Self::Front => "Surface alignment: Front",
        }
    }

    pub(crate) fn next(self) -> Self {
        match self {
            Self::Off => Self::Up,
            Self::Up => Self::Front,
            Self::Front => Self::Off,
        }
    }

    /// The shortest turn from the starting orientation. Use atan2 near opposite
    /// vectors, where the rounded dot product alone cannot resolve the angle.
    pub(super) fn turn(self, start: Quat, normal: Vec3) -> Quat {
        let axis = match self {
            Self::Off => return start,
            Self::Up => Vec3::Y,
            Self::Front => Vec3::Z,
        };
        let from = start * axis;
        let cross = from.cross(normal);
        let dot = from.dot(normal);
        let Some(around) = cross.try_normalize() else {
            if dot < 0. {
                return Quat::from_axis_angle(from.any_orthonormal_vector(), std::f32::consts::PI)
                    * start;
            }
            return start;
        };
        (Quat::from_axis_angle(around, cross.length().atan2(dot)) * start).normalize()
    }
}

pub(super) struct Surface {
    pub point: Vec3,
    pub normal: Option<Vec3>,
}

impl Surface {
    fn fallback(ray: &Ray, eye: Vec3) -> Self {
        let distance = -ray.origin.y / ray.direction.y;
        if ray.direction.y.abs() > f32::EPSILON && distance > 0. && distance < 100. {
            return Self {
                point: ray.point_at(distance),
                normal: Some(Vec3::Y),
            };
        }
        Self {
            point: eye + ray.direction * 5.,
            normal: None,
        }
    }
}

impl EditorSession {
    /// Locked meshes still support placement. Later entities win ties.
    pub(super) fn surface(
        &mut self,
        ray: &Ray,
        eye: Vec3,
        excluded: &[Uuid],
        places: Option<&HashMap<Uuid, Mat4>>,
    ) -> Surface {
        let folder = self.asset_root().clone();
        let entities = self.visible_entities();
        let shadow_only = self.shows_shadow_only();
        let hits = entities.iter().rev().filter_map(|entity| {
            let Look::Mesh(source, both) = &entity.look else {
                return None;
            };
            if !excluded.is_empty() && self.moves_with(entity.id, excluded) {
                return None;
            }
            let matrix = match places {
                Some(game) => *game.get(&entity.id)?,
                None => entity.place,
            };
            let shape = self.shapes.of(source, &folder)?;
            shape.surface(ray, matrix, *both, shadow_only)
        });
        match hits.min_by(|a, b| a.0.total_cmp(&b.0)) {
            Some((distance, normal)) => Surface {
                point: ray.point_at(distance),
                normal: Some(normal),
            },
            None => Surface::fallback(ray, eye),
        }
    }

    pub(crate) fn drop_model(
        &mut self,
        path: &Path,
        ray: &Ray,
        eye: Vec3,
        alignment: Alignment,
        places: Option<&HashMap<Uuid, Mat4>>,
    ) {
        if self.refused_edit("add a model") {
            return;
        }
        if self.is_2d() {
            self.add_model(path, plane_point(ray, eye));
            return;
        }
        let hit = self.surface(ray, eye, &[], places);
        let turn = hit
            .normal
            .map_or(Quat::IDENTITY, |n| alignment.turn(Quat::IDENTITY, n));
        self.add_turned_model(path, hit.point, turn);
    }
}

#[cfg(test)]
mod tests;

/// Placement in 2D still uses Z = 0 at any distance (REQ-EDITOR-148).
fn plane_point(ray: &Ray, camera_position: Vec3) -> Vec3 {
    if ray.direction.z.abs() > f32::EPSILON {
        let distance = -ray.origin.z / ray.direction.z;
        if distance > 0. && distance.is_finite() {
            return ray.point_at(distance);
        }
    }
    camera_position + ray.direction * 5.
}
