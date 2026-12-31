//! A body slides past the seams of a cooked mesh whatever other edges its triangles have
//! (REQ-PHYS-047, ADR-0233, issue #1725).
//!
//! The library keeps the direction of a contact with a triangle of a cooked mesh when it
//! lies in a round cone about the normal of the triangle, as wide as the fold at one of its
//! edges: the one whose middle between the two normals lies nearest to that direction. A
//! triangle of the face of a wall has the top of the wall as one edge. For a direction along
//! the wall a little lean makes that edge the nearest, so it is kept, also at a flat seam, and
//! a body that slides along the wall is stopped there.
//!
//! Here the part of the triangle that is touched decides ([`admitted`]). The library makes
//! the contact of a triangle as it does. When the direction that it found is not one that
//! the touched part admits, the library makes that contact again, with the rule of that
//! part in the place of its cone, until the part that it then touches admits its direction.
//!
//! What this leans on in the library, to be read again when its version moves:
//!
//! - `PersistentQueryDispatcher`, the dispatcher that a `NarrowPhase` is made with: its
//!   `contact_manifolds` is called for each pair of colliders, and
//!   `contact_manifolds_trimesh_shape_shapes` calls the `contact_manifold_convex_convex` of
//!   the dispatcher that it is given once for each triangle near the other shape.
//! - `ContactManifold`: `subshape1` or `subshape2` is the number of that triangle,
//!   `local_n1` and `local_n2` are the direction of the contact out of each shape, the
//!   `local_p1` and `local_p2` of a point lie on each shape, and `mark_shapes_deformed`
//!   makes the next call find the points again and keep their impulses.
//! - `NormalConstraints`: the rule that the makers of contacts ask about a direction, which
//!   is given for the shape that is the triangle of a mesh and for no other.
//! - `TriMesh::pseudo_normals`: for each triangle and each of its edges, in the order of
//!   its corners, the sum of the normals of the faces that share the edge; and for each
//!   corner of the mesh the sum of the normals of the faces that meet there, each times
//!   its angle at the corner. There only for a mesh cooked with
//!   `TriMeshFlags::FIX_INTERNAL_EDGES`. `TriMesh::indices` has the three corners of each
//!   triangle in the same order.
//! - `QueryDispatcher`: all of its queries go to `DefaultQueryDispatcher` unchanged.

mod admitted;
#[cfg(test)]
mod tests;

use crate::rapier::math::{Pose, Real, Vector};
use crate::rapier::parry::query::details::{
    contact_manifolds_trimesh_shape_shapes, NormalConstraints, ShapeCastOptions,
};
use crate::rapier::parry::query::{
    ClosestPoints, Contact, ContactManifold, ContactManifoldsWorkspace, DefaultQueryDispatcher,
    NonlinearRigidMotion, PersistentQueryDispatcher, QueryDispatcher, ShapeCastHit, ShapeDistance,
    ShapeIntersection, Unsupported,
};
use crate::rapier::parry::shape::{Shape, TriMesh, TriMeshFlags};

use admitted::{Folds, Rule};

/// So often a contact is made again with the rule of the part that it touches, before it is
/// made with the normal of the face.
const AGAIN: usize = 2;

/// The dispatcher of the contacts of a world: that of the library, and for the triangles of
/// a cooked mesh the directions that the touched part admits.
#[derive(Clone, Copy, Default)]
pub(crate) struct Contacts<'a> {
    /// The cooked mesh whose triangles are met, while the library goes through them.
    mesh: Option<&'a TriMesh>,
}

impl NormalConstraints for Rule {
    fn project_local_normal_mut(&self, direction: &mut Vector) -> bool {
        // Without the side the library drops the contact.
        let has_the_side = self.has_the_side(*direction);
        *direction = self.turned(*direction);
        has_the_side
    }
}

/// The mesh of a pair, when this module has a say in its contacts: one cooked mesh, and a
/// shape that is not made of parts.
fn cooked<'a>(one: &'a dyn Shape, other: &'a dyn Shape) -> Option<&'a TriMesh> {
    if one.as_composite_shape().is_some() && other.as_composite_shape().is_some() {
        return None;
    }
    let mesh = one.as_trimesh().or_else(|| other.as_trimesh())?;
    let flags = mesh.flags();
    let is_cooked = flags.contains(TriMeshFlags::FIX_INTERNAL_EDGES)
        && !flags.contains(TriMeshFlags::DEFORMABLE)
        && mesh.pseudo_normals().is_some();
    is_cooked.then_some(mesh)
}

impl Contacts<'_> {
    /// The rule for the contact of a triangle of the mesh, when the direction that the
    /// library found is not one that the touched part admits. `first` says whether the
    /// triangle is the first of the two shapes of the contact.
    fn refused<ManifoldData, ContactData>(
        &self,
        manifold: &ContactManifold<ManifoldData, ContactData>,
        first: bool,
    ) -> Option<Rule>
    where
        ContactData: Default + Copy,
    {
        let mesh = self.mesh?;
        let nearest = manifold.find_deepest_contact()?;
        let (index, direction, point) = if first {
            (manifold.subshape1, manifold.local_n1, nearest.local_p1)
        } else {
            (manifold.subshape2, manifold.local_n2, nearest.local_p2)
        };
        let triangle = mesh.triangle(index);
        let face = triangle.normal()?;
        // Every part of a triangle admits the normal of its face, from either side where the
        // mesh has two: most contacts of a body that lies or rolls on a mesh end here.
        if admitted::is_the_same(direction.dot(face).abs()) {
            return None;
        }
        let kept = mesh.pseudo_normals()?;
        let between = kept.edges_pseudo_normal.get(index as usize)?;
        let corners = [triangle.a, triangle.b, triangle.c];
        let two_sided = TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED;
        let is_two_sided = mesh.flags().contains(two_sided);
        let mut rule = Folds::of(corners, face, *between, is_two_sided).at(point);
        if let Some(corner) = rule.corner() {
            let number = mesh.indices().get(index as usize)?[corner];
            let around = kept.vertices_pseudo_normal.get(number as usize)?;
            rule = rule.among(corner, *around);
        }
        (!rule.admits(direction)).then_some(rule)
    }
}

impl<ManifoldData, ContactData> PersistentQueryDispatcher<ManifoldData, ContactData>
    for Contacts<'_>
where
    ManifoldData: Default + Clone + Send + Sync,
    ContactData: Default + Copy + Send + Sync,
{
    fn contact_manifolds(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        prediction: Real,
        manifolds: &mut Vec<ContactManifold<ManifoldData, ContactData>>,
        workspace: &mut Option<ContactManifoldsWorkspace>,
    ) -> Result<(), Unsupported> {
        let Some(mesh) = cooked(g1, g2) else {
            let library = DefaultQueryDispatcher;
            return library.contact_manifolds(pos12, g1, g2, prediction, manifolds, workspace);
        };
        let on_the_mesh = Contacts { mesh: Some(mesh) };
        contact_manifolds_trimesh_shape_shapes(
            &on_the_mesh,
            pos12,
            g1,
            g2,
            prediction,
            manifolds,
            workspace,
        );
        Ok(())
    }

    fn contact_manifold_convex_convex(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        normal_constraints1: Option<&dyn NormalConstraints>,
        normal_constraints2: Option<&dyn NormalConstraints>,
        prediction: Real,
        manifold: &mut ContactManifold<ManifoldData, ContactData>,
    ) -> Result<(), Unsupported> {
        let library = DefaultQueryDispatcher;
        let (one, other) = (normal_constraints1, normal_constraints2);
        library.contact_manifold_convex_convex(pos12, g1, g2, one, other, prediction, manifold)?;
        // The library gives its cone for the shape that is the triangle of the mesh.
        let first = one.is_some();
        if one.is_some() == other.is_some() {
            return Ok(());
        }
        // With another direction the deepest point can come to lie on another part of the
        // triangle, whose rule then decides. The normal of the face is right at every part.
        for round in 0..=AGAIN {
            let Some(rule) = self.refused(manifold, first) else {
                break;
            };
            let rule = if round < AGAIN {
                rule
            } else {
                rule.of_the_face()
            };
            manifold.mark_shapes_deformed();
            let rule: &dyn NormalConstraints = &rule;
            let (one, other) = if first {
                (Some(rule), None)
            } else {
                (None, Some(rule))
            };
            library
                .contact_manifold_convex_convex(pos12, g1, g2, one, other, prediction, manifold)?;
        }
        Ok(())
    }
}

impl QueryDispatcher for Contacts<'_> {
    fn intersection_test(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
    ) -> Result<ShapeIntersection, Unsupported> {
        DefaultQueryDispatcher.intersection_test(pos12, g1, g2)
    }

    fn distance(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
    ) -> Result<ShapeDistance, Unsupported> {
        DefaultQueryDispatcher.distance(pos12, g1, g2)
    }

    fn contact(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        prediction: Real,
    ) -> Result<Option<Contact>, Unsupported> {
        DefaultQueryDispatcher.contact(pos12, g1, g2, prediction)
    }

    fn closest_points(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        max_dist: Real,
    ) -> Result<ClosestPoints, Unsupported> {
        DefaultQueryDispatcher.closest_points(pos12, g1, g2, max_dist)
    }

    fn cast_shapes(
        &self,
        pos12: &Pose,
        local_vel12: Vector,
        g1: &dyn Shape,
        g2: &dyn Shape,
        options: ShapeCastOptions,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        DefaultQueryDispatcher.cast_shapes(pos12, local_vel12, g1, g2, options)
    }

    fn cast_shapes_nonlinear(
        &self,
        motion1: &NonlinearRigidMotion,
        g1: &dyn Shape,
        motion2: &NonlinearRigidMotion,
        g2: &dyn Shape,
        start_time: Real,
        end_time: Real,
        stop_at_penetration: bool,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        DefaultQueryDispatcher.cast_shapes_nonlinear(
            motion1,
            g1,
            motion2,
            g2,
            start_time,
            end_time,
            stop_at_penetration,
        )
    }
}
