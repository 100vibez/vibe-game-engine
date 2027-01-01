//! Which way a contact with one part of a triangle may point (REQ-PHYS-047).
//!
//! A contact with the face of a triangle points along the normal of the face. At an edge
//! where the surface folds outward it may point anywhere between the normals of the two
//! faces that meet there, at right angles to the edge. At a corner between two such edges,
//! anywhere between the three normals. At an edge where the surface is flat or folds
//! inward, only along the normal of the face.
//!
//! At a corner of the mesh more faces can meet than the triangle knows: it knows its own and
//! those across its two edges there. So at a corner a direction is admitted when it lies in
//! the round cone about the mean normal of all the faces at the corner that is wide enough
//! for the faces that the triangle knows. Where they are all the faces, or the others lie as
//! far from the mean, the cone has every direction that is right, and some beside them.

use crate::rapier::math::{Real, Vector};

/// How near to an edge of a triangle a touched point counts as on it, in m.
///
/// The library puts a point that is on an edge there to the last digit of `f32`, which
/// 4 km from the origin of a collider is a quarter of a millimetre. Nothing that touches a mesh is
/// so small that a millimetre of its face matters: a point that near to an outward fold may
/// have the directions of the fold.
pub(super) const ON_AN_EDGE: Real = 1.0e-3;

/// One less the cosine of the angle under which two directions count as the same: 0.08
/// degrees, three times what `f32` tells apart in the cosine of two directions.
const SAME: Real = 1.0e-6;

/// Whether two unit directions with this cosine between them count as one.
pub(super) fn is_the_same(cosine: Real) -> bool {
    cosine >= 1.0 - SAME
}

/// Under this a length counts as nothing.
const NOTHING: Real = 1.0e-9;

/// A triangle of a cooked mesh and the faces across its edges.
#[derive(Clone, Copy)]
pub(super) struct Folds {
    corners: [Vector; 3],
    /// The normal of the triangle.
    face: Vector,
    /// The normal of the face across each edge: that from the first corner to the second,
    /// from the second to the third, from the third to the first. The normal of the
    /// triangle itself where no face is known there.
    across: [Vector; 3],
    /// How far the surface folds at each edge, as the sine of the angle: above zero outward
    /// as seen from the front, below zero inward.
    fold: [Real; 3],
    /// Whether the back of the triangle pushes too, as in a mesh that is not closed.
    is_two_sided: bool,
}

impl Folds {
    /// Those of a triangle with these corners and this normal. `between` has for each edge
    /// the middle between the normals of the two faces that meet there, of any length:
    /// the face across the edge is the mirror of this one about it. An edge without one
    /// counts as flat. The back of the triangle pushes when it `is_two_sided`.
    pub fn of(
        corners: [Vector; 3],
        face: Vector,
        between: [Vector; 3],
        is_two_sided: bool,
    ) -> Self {
        let (mut across, mut fold) = ([face; 3], [0.0; 3]);
        for edge in 0..3 {
            let along = corners[(edge + 1) % 3] - corners[edge];
            if let Some(known) = over_the_edge(face, between[edge], along) {
                (across[edge], fold[edge]) = known;
            }
        }
        Self {
            corners,
            face,
            across,
            fold,
            is_two_sided,
        }
    }

    /// The rule for a contact whose nearest point on the triangle is `point`.
    pub fn at(&self, point: Vector) -> Rule {
        let mut near = [false; 3];
        for (edge, near) in near.iter_mut().enumerate() {
            let (from, to) = (self.corners[edge], self.corners[(edge + 1) % 3]);
            *near = away(point, from, to) <= ON_AN_EDGE;
        }
        let to_corner = self.corners.map(|corner| point.distance(corner));
        let nearest = (0..3).min_by(|&one, &other| to_corner[one].total_cmp(&to_corner[other]));
        Rule {
            folds: *self,
            near,
            corner: nearest.filter(|&corner| to_corner[corner] <= ON_AN_EDGE),
            cone: None,
        }
    }
}

/// The normal of the face across an edge that goes `along`, and the sine of the angle by
/// which the surface folds there. `None` when no middle is known, or the edge has no length.
fn over_the_edge(face: Vector, between: Vector, along: Vector) -> Option<(Vector, Real)> {
    let middle = between.try_normalize()?;
    let other = (middle * (2.0 * face.dot(middle)) - face).try_normalize()?;
    let out = along.cross(face).try_normalize()?;
    Some((other, other.dot(out)))
}

/// How far a point is from the stretch between two others.
fn away(point: Vector, from: Vector, to: Vector) -> Real {
    let along = to - from;
    let length = along.length_squared();
    if length <= NOTHING * NOTHING {
        return point.distance(from);
    }
    let part = ((point - from).dot(along) / length).clamp(0.0, 1.0);
    point.distance(from + along * part)
}

/// Which way a contact may point that touches a triangle at one of its parts: its face, one
/// of its edges, or a corner.
#[derive(Clone, Copy)]
pub(super) struct Rule {
    folds: Folds,
    /// The edges that the touched point is on. None in the face, two at a corner, and two also
    /// far from the corner where they meet at a sharp angle.
    near: [bool; 3],
    /// The corner that the touched point is at, if it is at one.
    corner: Option<usize>,
    /// At a corner of the mesh: the mean normal of the faces that meet there, and the
    /// cosine of the angle from it within which a direction is admitted.
    cone: Option<(Vector, Real)>,
}

impl Rule {
    /// The directions for a contact on one side of the triangle, `side` being one for the
    /// front and minus one for the back, as seen from that side: with the normal of the
    /// face first. A fold that goes outward from the front goes inward from the back.
    fn admitted(&self, side: Real) -> Admitted {
        let folds = &self.folds;
        let mut admitted = Admitted {
            between: [folds.face; 3],
            count: 1,
            is_at_a_corner: self.corner.is_some(),
        };
        for edge in 0..3 {
            if self.near[edge] && folds.fold[edge] * side > 0.0 && admitted.count < 3 {
                admitted.between[admitted.count] = folds.across[edge];
                admitted.count += 1;
            }
        }
        admitted
    }

    /// Whether a contact may lie on the side of the triangle that `direction` points to: the
    /// back of a triangle of a closed mesh pushes nothing (REQ-PHYS-049).
    pub fn has_the_side(&self, direction: Vector) -> bool {
        self.folds.is_two_sided || direction.dot(self.folds.face) >= 0.0
    }

    /// `direction`, of length one, turned to the nearest that the touched part admits.
    pub fn turned(&self, direction: Vector) -> Vector {
        // The back of a triangle is its front in a mirror.
        let side = if direction.dot(self.folds.face) < 0.0 {
            -1.0
        } else {
            1.0
        };
        self.admitted(side).nearest(direction * side) * side
    }

    /// Whether the touched part admits `direction`, of length one.
    pub fn admits(&self, direction: Vector) -> bool {
        if let Some((mean, cosine)) = self.cone {
            let side = if direction.dot(self.folds.face) < 0.0 {
                -1.0
            } else {
                1.0
            };
            return direction.dot(mean) * side >= cosine - SAME;
        }
        direction.dot(self.turned(direction)) >= 1.0 - SAME
    }

    /// The corner of the triangle that the touched point is at, if it is at one: within
    /// [`ON_AN_EDGE`] of it. To be near the two edges that meet there is not enough: at a sharp
    /// angle they are near each other far from the corner.
    pub fn corner(&self) -> Option<usize> {
        self.corner
    }

    /// The rule that admits the normal of the face alone, which is right at every part.
    pub fn of_the_face(mut self) -> Self {
        (self.near, self.corner, self.cone) = ([false; 3], None, None);
        self
    }

    /// The rule at a corner of the mesh. `around` is the sum of the normals of all the faces
    /// that meet at the corner, each as long as its part of the corner, as the library
    /// keeps it. The cone about it reaches the farthest of the faces that the triangle
    /// knows there. Without a mean, or with a face at a right angle to it or beyond, every
    /// direction is admitted: then the rule of the library stays.
    pub fn among(mut self, corner: usize, around: Vector) -> Self {
        let folds = &self.folds;
        let known = [
            folds.face,
            folds.across[corner],
            folds.across[(corner + 2) % 3],
        ];
        self.cone = Some(match around.try_normalize() {
            Some(mean) => {
                let least = known.iter().map(|normal| normal.dot(mean));
                let least = least.fold(1.0, Real::min);
                (mean, if least > 0.0 { least } else { -1.0 })
            }
            None => (folds.face, -1.0),
        });
        self
    }
}

/// One direction, the arc between two, or with three: at a corner all that lie between them,
/// and beside two edges the two arcs from the first.
struct Admitted {
    between: [Vector; 3],
    count: usize,
    is_at_a_corner: bool,
}

impl Admitted {
    /// The nearest of them to `direction`.
    fn nearest(&self, direction: Vector) -> Vector {
        let [face, one, other] = self.between;
        match self.count {
            1 => face,
            2 => on_the_arc(direction, face, one).0,
            _ if self.is_at_a_corner && lies_between(direction, self.between) => direction,
            _ => {
                let arcs = [(face, one), (face, other), (one, other)];
                let count = if self.is_at_a_corner { 3 } else { 2 };
                let nearest = arcs.map(|(from, to)| on_the_arc(direction, from, to));
                nearest[..count]
                    .iter()
                    .copied()
                    .fold((face, -1.0), nearer)
                    .0
            }
        }
    }
}

/// Of two directions, each with its cosine, the one with the larger cosine: the first when
/// the two are alike.
fn nearer(one: (Vector, Real), other: (Vector, Real)) -> (Vector, Real) {
    if other.1 > one.1 {
        other
    } else {
        one
    }
}

/// The nearest direction to `direction` on the arc from `from` to `to`, which is less than
/// half a turn, and the cosine of the angle between the two.
fn on_the_arc(direction: Vector, from: Vector, to: Vector) -> (Vector, Real) {
    let cosine = from.dot(to);
    let across = to - from * cosine;
    let sine = across.length();
    if sine <= NOTHING {
        return (from, direction.dot(from));
    }
    let across = across / sine;
    let (along, aside) = (direction.dot(from), direction.dot(across));
    if aside <= 0.0 {
        return (from, along);
    }
    if along * sine - aside * cosine < 0.0 {
        return (to, direction.dot(to));
    }
    let length = (along * along + aside * aside).sqrt();
    ((from * along + across * aside) / length, length)
}

/// Whether `direction` lies between three directions, on the sphere.
fn lies_between(direction: Vector, [first, second, third]: [Vector; 3]) -> bool {
    let turn = first.dot(second.cross(third));
    if turn.abs() <= NOTHING {
        return false;
    }
    let sides = [first.cross(second), second.cross(third), third.cross(first)];
    sides
        .into_iter()
        .all(|side| direction.dot(side) * turn >= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(one: Vector, other: Vector) -> bool {
        one.distance(other) < 1.0e-5
    }

    /// The normal of the face across the third edge of the triangle below.
    const INWARD: Vector = Vector::new(0.0, 0.707_106_77, -0.707_106_77);

    /// A triangle of the face of a wall that looks along -x: its first edge is the top of the
    /// wall, where the surface turns by 90 degrees to a top that looks up, its second edge a
    /// flat seam, and its third a seam where the wall turns inward by 90 degrees.
    fn at_the_top_of_a_wall() -> Folds {
        let corners = [
            Vector::new(0.0, 1.0, 1.0),
            Vector::new(0.0, 1.0, 0.0),
            Vector::new(0.0, 0.0, 0.0),
        ];
        let face = Vector::NEG_X;
        let between = [face + Vector::Y, face + face, face + INWARD];
        Folds::of(corners, face, between, true)
    }

    #[test]
    fn req_phys_047_the_part_that_is_touched_decides_what_is_admitted() {
        let folds = at_the_top_of_a_wall();
        let along = Vector::new(-0.02, 0.0, -1.0).normalize();
        let up_and_out = Vector::new(-0.6, 0.8, 0.0);
        // In the face and at the flat seam: only the normal of the face.
        for point in [Vector::new(0.0, 0.7, 0.4), Vector::new(0.0, 0.5, 0.0)] {
            let rule = folds.at(point);
            assert!(close(rule.turned(along), Vector::NEG_X), "{point}");
            assert!(close(rule.turned(up_and_out), Vector::NEG_X), "{point}");
            assert!(rule.admits(Vector::NEG_X) && !rule.admits(up_and_out));
        }
        // At the top edge: between the face and the top, and nothing along the edge.
        let rule = folds.at(Vector::new(0.0, 1.0, 0.5));
        assert!(rule.admits(up_and_out) && rule.admits(Vector::Y));
        assert!(close(rule.turned(along), Vector::NEG_X));
        // At the edge that folds inward: only the face, from the front. From the back that
        // fold goes outward, and the top edge inward.
        let rule = folds.at(Vector::new(0.0, 0.5, 0.5));
        let inward = Vector::NEG_X * 0.6 + INWARD * 0.8;
        assert!(close(rule.turned(inward), Vector::NEG_X));
        assert!(rule.admits(-inward), "{}", rule.turned(-inward));
        let rule = folds.at(Vector::new(0.0, 1.0, 0.5));
        assert!(close(rule.turned(Vector::new(0.6, -0.8, 0.0)), Vector::X));
    }

    #[test]
    fn req_phys_047_within_a_millimetre_of_an_edge_a_point_is_on_it() {
        let folds = at_the_top_of_a_wall();
        let up_and_out = Vector::new(-0.6, 0.8, 0.0);
        assert!(folds.at(Vector::new(0.0, 0.9991, 0.5)).admits(up_and_out));
        assert!(!folds.at(Vector::new(0.0, 0.9989, 0.5)).admits(up_and_out));
        // At the corner of the top edge and the flat seam the top edge still counts.
        assert!(folds.at(Vector::new(0.0, 1.0, 0.0)).admits(up_and_out));
    }

    #[test]
    fn req_phys_047_at_a_corner_of_the_mesh_the_faces_around_it_decide() {
        // The corner at the top of a wall where a flat seam ends: the faces around it are
        // the face of the wall and its top, and the triangle knows both.
        let folds = at_the_top_of_a_wall();
        let corner = Vector::new(0.0, 1.0, 0.0);
        let rule = folds.at(corner);
        assert_eq!(rule.corner(), Some(1));
        let rule = rule.among(1, Vector::NEG_X + Vector::Y);
        let along = Vector::new(-0.02, 0.0, -1.0).normalize();
        assert!(!rule.admits(along) && close(rule.turned(along), Vector::NEG_X));
        assert!(rule.admits(Vector::NEG_X) && rule.admits(Vector::Y));
        assert!(rule.admits(Vector::new(-0.6, 0.8, 0.0)));
        // The corner of a block, with a third face that this triangle does not know: its
        // end, which looks along -z. What points out of the corner between the three faces
        // is admitted, also toward the face that is not known.
        let around = Vector::NEG_X + Vector::Y + Vector::NEG_Z;
        let rule = folds.at(corner).among(1, around);
        assert!(rule.admits(Vector::new(-1.0, 1.0, -1.0).normalize()));
        assert!(rule.admits(Vector::new(-0.2, 0.3, -1.0).normalize()));
        assert!(rule.admits(Vector::NEG_Z) && rule.admits(Vector::Y));
        assert!(!rule.admits(Vector::Z) && !rule.admits(Vector::NEG_Y));
        // From behind, the same in a mirror.
        assert!(rule.admits(Vector::new(1.0, -1.0, 1.0).normalize()));
        // Without a mean every direction is admitted.
        assert!(folds.at(corner).among(1, Vector::ZERO).admits(Vector::Z));
    }

    #[test]
    fn req_phys_047_near_two_edges_and_far_from_their_corner_is_not_at_the_corner() {
        // Two edges that meet at a sharp angle are both within a millimetre of a point that
        // is up to 20 mm from where they meet. There the top edge of the wall admits only
        // what lies between the face and the top, and nothing along the wall.
        let between = [
            Vector::NEG_X + Vector::Y,
            Vector::NEG_X * 2.0,
            Vector::NEG_X * 2.0,
        ];
        let middle = Vector::new(-1.0, 1.0, 0.0).normalize();
        let (sine, cosine) = Real::to_radians(44.0).sin_cos();
        let along = middle * cosine + Vector::Z * sine;
        for (low, far) in [(0.965, 0.020), (0.7, 0.002)] {
            let corners = [
                Vector::new(0.0, 1.0, 1.0),
                Vector::new(0.0, 1.0, 0.0),
                Vector::new(0.0, low, 1.0),
            ];
            let folds = Folds::of(corners, Vector::NEG_X, between, true);
            let rule = folds.at(Vector::new(0.0, 1.0, far));
            assert_eq!(rule.corner(), None, "{far} m from the corner");
            assert!(rule.admits(middle) && !rule.admits(along), "{far}");
        }
    }

    #[test]
    fn req_phys_047_at_a_corner_the_cone_is_wider_than_the_faces() {
        // What is left at a corner. The cone is round, and what lies between the faces is
        // not: so the cone admits directions beside them. At the top of a wall it reaches
        // 45 degrees from the middle between the face and the top to every side, also
        // along the wall, where the faces admit nothing.
        let folds = at_the_top_of_a_wall();
        let corner = Vector::new(0.0, 1.0, 0.0);
        let middle = Vector::new(-1.0, 1.0, 0.0).normalize();
        let rule = folds.at(corner).among(1, Vector::NEG_X + Vector::Y);
        let leaning = |degrees: Real| {
            let (sine, cosine) = degrees.to_radians().sin_cos();
            middle * cosine + Vector::Z * sine
        };
        assert!(rule.admits(leaning(44.0)) && rule.admits(leaning(-44.0)));
        assert!(!rule.admits(leaning(46.0)) && !rule.admits(leaning(-46.0)));
        // What the cone refuses goes to the nearest between the faces, not to the rim of
        // the cone: it loses all of its lean along the wall.
        assert!(close(rule.turned(leaning(46.0)), middle));
        // More than a millimetre from the corner, on the edge, only the arc between the two
        // faces is admitted, and no lean along the wall.
        let rule = folds.at(Vector::new(0.0, 1.0, 0.0011));
        assert_eq!(rule.corner(), None);
        assert!(rule.admits(middle) && !rule.admits(leaning(1.0)));
        // At the corner of a block the cone reaches the three faces, 54.7 degrees from the
        // diagonal, and so 19.5 degrees past the middle between two of them.
        let around = Vector::NEG_X + Vector::Y + Vector::NEG_Z;
        let rule = folds.at(corner).among(1, around);
        let between_two = Vector::new(-1.0, 1.0, 0.0).normalize();
        let past = |degrees: Real| {
            let (sine, cosine) = degrees.to_radians().sin_cos();
            between_two * cosine + Vector::Z * sine
        };
        assert!(rule.admits(past(19.0)) && !rule.admits(past(20.0)));
    }

    #[test]
    fn req_phys_047_on_an_arc_a_direction_keeps_only_what_lies_in_its_plane() {
        let (face, top) = (Vector::NEG_X, Vector::Y);
        // In the plane of the arc and between its ends: kept.
        let inside = Vector::new(-0.6, 0.8, 0.0);
        assert!(close(on_the_arc(inside, face, top).0, inside));
        // Along the edge, with a little of the face in it: the face.
        let along = Vector::new(-0.02, 0.0, 1.0).normalize();
        assert!(close(on_the_arc(along, face, top).0, face));
        // Past the end of the arc: its end.
        let past = Vector::new(0.5, 0.8, 0.0).normalize();
        assert!(close(on_the_arc(past, face, top).0, top));
        // Leaning along the edge: what is left of it in the plane.
        let leaning = Vector::new(-0.6, 0.8, 0.5).normalize();
        assert!(close(on_the_arc(leaning, face, top).0, inside));
    }

    #[test]
    fn req_phys_047_between_three_directions_all_are_kept() {
        let corner = [Vector::X, Vector::Y, Vector::Z];
        let middle = Vector::ONE.normalize();
        assert!(lies_between(middle, corner));
        assert!(lies_between(middle, [Vector::X, Vector::Z, Vector::Y]));
        assert!(!lies_between(
            Vector::new(1.0, 1.0, -0.2).normalize(),
            corner
        ));
        let admitted = Admitted {
            between: corner,
            count: 3,
            is_at_a_corner: true,
        };
        assert!(close(admitted.nearest(middle), middle));
        let outside = Vector::new(1.0, 1.0, -0.2).normalize();
        let wanted = Vector::new(1.0, 1.0, 0.0).normalize();
        assert!(close(admitted.nearest(outside), wanted));
        // Beside two edges, away from their corner, only the arcs from the face: what lies
        // between all three goes to the nearer of them.
        let beside = Admitted {
            is_at_a_corner: false,
            ..admitted
        };
        let leaning = Vector::new(1.0, 1.0, 0.2).normalize();
        assert!(close(beside.nearest(leaning), wanted));
    }
}
