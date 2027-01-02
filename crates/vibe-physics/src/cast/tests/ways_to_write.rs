//! One surface can be written as triangles in many ways, and a cast that begins in it has one
//! answer (REQ-PHYS-018, Notes).
//!
//! A level floor and a wall are cut at random: along either diagonal, at points in the middle and
//! on the sides, into long strips and needles, with the corners in any order and the faces in any
//! order. Then both are turned together and moved away from the origin. All of it is done in whole
//! numbers that an `f32` holds, so every way to write them is the same surface to the last bit.
//! What is expected is found without the distance to a triangle: the two planes have distances in
//! whole numbers, and the face to keep is the first of the nearer plane with the foot in it.

use super::*;

/// A place on a surface, in steps of its two directions.
type Place = [i128; 2];

/// Steps of the place of the ball in one step of the surfaces: 2^40 at most.
#[derive(Debug, Clone, Copy)]
struct Fine(u32);

/// A floor and a wall, seen from the ball before they are turned.
#[derive(Debug)]
struct Corner {
    /// How far the planes of the floor and of the wall are from zero, in steps.
    far: [i128; 2],
    /// Where the middle of the ball is beside zero, in fine steps: across the wall, up, along.
    middle: [i128; 3],
    fine: Fine,
    /// The columns of a turn that makes every length `longer` times as long.
    turn: [[i128; 3]; 3],
    longer: i128,
    /// Where zero is in the world, in steps.
    zero: [i128; 3],
    /// How long a step is, in metres, as a power of two.
    step: i32,
}

/// Whether the place, in fine steps, is in the triangle or on its border.
fn holds(face: &[Place; 3], place: Place, fine: Fine) -> bool {
    let [a, b, c] = face.map(|at| at.map(|steps| steps << fine.0));
    let side = |from: Place, to: Place| {
        (to[0] - from[0]) * (place[1] - from[1]) - (to[1] - from[1]) * (place[0] - from[0])
    };
    let sides = [side(a, b), side(b, c), side(c, a)];
    sides.iter().all(|side| *side >= 0) || sides.iter().all(|side| *side <= 0)
}

fn area([a, b, c]: &[Place; 3]) -> i128 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

impl Numbers {
    /// A whole number between two, both included.
    fn whole(&mut self, from: i128, to: i128) -> i128 {
        let part = self.next(0.0, 1.0);
        (from + (f64::from(part) * (to - from + 1) as f64) as i128).min(to)
    }

    /// A rectangle around zero, cut into triangles in one of its many ways.
    fn cut(&mut self, [low, high]: [Place; 2]) -> Vec<[Place; 3]> {
        let (other, last) = ([high[0], low[1]], [low[0], high[1]]);
        let mut faces = if self.whole(0, 1) == 0 {
            vec![[low, other, high], [low, high, last]]
        } else {
            vec![[low, other, last], [other, high, last]]
        };
        for _ in 0..self.whole(0, 9) {
            let number = self.whole(0, faces.len() as i128 - 1) as usize;
            let [a, b, c] = faces[number];
            let [one, two] = [self.next(0.0, 1.0), self.next(0.0, 1.0)].map(f64::from);
            let at = [0, 1].map(|axis| {
                let to = |corner: Place| (corner[axis] - a[axis]) as f64;
                a[axis] + (to(b) * one * (1.0 - two) + to(c) * two).round() as i128
            });
            if [a, b, c].contains(&at) || !holds(&[a, b, c], at, Fine(0)) {
                continue;
            }
            faces.swap_remove(number);
            let parts = [[a, b, at], [b, c, at], [c, a, at]];
            faces.extend(parts.into_iter().filter(|part| area(part) != 0));
        }
        faces
    }

    /// A rectangle around zero: wide, or a strip.
    fn around(&mut self) -> [Place; 2] {
        let sides = [0, 1].map(|_| 1 << self.whole(0, 13));
        let low = sides.map(|side| -self.whole(0, side));
        [low, [low[0] + sides[0], low[1] + sides[1]]]
    }

    fn corner(&mut self) -> Corner {
        // Whole numbers w, x, y, z make a turn that is whole when it is not made of length one.
        let [w, x, y, z] = [0; 4].map(|_| self.whole(-3, 3));
        let longer = w * w + x * x + y * y + z * z;
        if longer == 0 {
            return self.corner();
        }
        let turn = [
            [
                longer - 2 * (y * y + z * z),
                2 * (x * y + w * z),
                2 * (x * z - w * y),
            ],
            [
                2 * (x * y - w * z),
                longer - 2 * (x * x + z * z),
                2 * (y * z + w * x),
            ],
            [
                2 * (x * z + w * y),
                2 * (y * z - w * x),
                longer - 2 * (x * x + y * y),
            ],
        ];
        // Far from zero the ball has no finer places than the surfaces.
        let is_far = self.whole(0, 2) == 0;
        let fine = Fine(if is_far { 0 } else { self.whole(0, 40) as u32 });
        let zero = [0; 3].map(|_| {
            if is_far {
                self.whole(-1 << 22, 1 << 22)
            } else {
                0
            }
        });
        let most = 1 << self.whole(3, 12);
        let far = self.whole(4, most);
        // As near, or not: mostly by the least step that there is.
        let beside = if self.whole(0, 3) == 0 {
            self.whole(-3, 3)
        } else {
            0
        };
        Corner {
            far: [far, far + beside],
            middle: [0; 3].map(|_| self.whole(-2, 2)),
            fine,
            turn,
            longer,
            zero,
            step: -(self.whole(0, 16) as i32),
        }
    }
}

impl Corner {
    /// How far the ball is from the floor and from the wall, in fine steps.
    fn distances(&self) -> [i128; 2] {
        let [across, up, _] = self.middle;
        let [floor, wall] = self.far.map(|far| far << self.fine.0);
        [floor + up, wall + across]
    }

    /// A place of 0 the floor or 1 the wall, turned and moved.
    fn in_the_world(&self, surface: usize, [one, along]: Place) -> Vec3 {
        let far = -self.far[surface];
        let at = [[one, far, along], [far, one, along]][surface];
        let turned = self.turned(at);
        let steps = [0, 1, 2].map(|axis| (turned[axis] + self.zero[axis]) as f32);
        Vec3::from(steps) * 2.0_f32.powi(self.step)
    }

    fn turned(&self, at: [i128; 3]) -> [i128; 3] {
        let along = |axis: usize| (0..3).map(|n| self.turn[n][axis] * at[n]).sum();
        [along(0), along(1), along(2)]
    }

    /// The middle of the ball.
    fn ball(&self) -> Vec3 {
        let fine = self.turned(self.middle).map(|steps| steps as f32);
        let beside = Vec3::from(fine) * 2.0_f32.powi(self.step - self.fine.0 as i32);
        Vec3::from(self.zero.map(|steps| steps as f32)) * 2.0_f32.powi(self.step) + beside
    }

    /// The first face of the nearer surface that the foot of the ball is in, and that surface.
    fn expected(&self, faces: &[(usize, [Place; 3])]) -> (u32, usize) {
        let distances = self.distances();
        let nearest = distances[0].min(distances[1]);
        let [across, up, along] = self.middle;
        let feet = [[across, along], [up, along]];
        let number = faces.iter().position(|(surface, face)| {
            distances[*surface] == nearest && holds(face, feet[*surface], self.fine)
        });
        let number = number.expect("the foot is in the surface");
        (number as u32, faces[number].0)
    }

    /// What a cast of a ball that lies in both gives.
    fn hit(&self, mesh: &TriMesh) -> ShapeCastHit {
        let far = self.far[0].max(self.far[1]) * self.longer;
        let size = far as f32 * 2.0_f32.powi(self.step);
        let pose = Pose::from_parts(self.ball(), Quat::IDENTITY);
        let options = ShapeCastOptions::with_max_time_of_impact(0.1);
        let hit = hit((&pose, Vec3::NEG_Y), mesh, &Ball::new(size * 1.5), options);
        hit.expect("it begins in both")
    }
}

/// A floor and a wall as the faces of one mesh, each with the surface that it is of.
type Faces = Vec<(usize, [Place; 3])>;

impl Numbers {
    /// One of the many ways to write the two rectangles.
    fn way_to_write(&mut self, rectangles: &[[Place; 2]; 2]) -> Faces {
        let mut faces = Faces::new();
        for (surface, rectangle) in rectangles.iter().enumerate() {
            let cut = self.cut(*rectangle);
            faces.extend(cut.into_iter().map(|face| (surface, face)));
        }
        for last in (1..faces.len()).rev() {
            faces.swap(last, self.whole(0, last as i128) as usize);
        }
        for (_, face) in &mut faces {
            face.rotate_left(self.whole(0, 2) as usize);
            if self.whole(0, 1) == 0 {
                face.swap(0, 1);
            }
        }
        faces
    }
}

/// How the cast answered over all the ways to write.
#[derive(Debug, Default)]
struct Wrong {
    /// Not the face that is expected, or not its normal.
    faces: u32,
    /// A face of the surface that is further away.
    surfaces: u32,
    /// The face that is expected, with another normal.
    normals: u32,
    first: Option<String>,
}

impl Wrong {
    fn hold(&mut self, corner: &Corner, faces: &Faces) {
        let places = faces.iter().flat_map(|(surface, face)| {
            let in_the_world = |at| corner.in_the_world(*surface, at);
            face.map(in_the_world)
        });
        let numbered = (0..faces.len() as u32).map(|n| [3 * n, 3 * n + 1, 3 * n + 2]);
        let mesh = TriMesh::new(places.collect(), numbered.collect()).expect("a mesh");
        let (kept, surface) = corner.expected(faces);
        let hit = corner.hit(&mesh);
        let up = corner.turn[[1, 0][surface]].map(|part| part as f32);
        let is_normal = hit.normal1.dot(Vec3::from(up)) > 0.999 * corner.longer as f32;
        let is_kept = (hit.time_of_impact, hit.subshape1) == (0.0, kept);
        if is_kept && is_normal {
            return;
        }
        self.faces += 1;
        self.surfaces += u32::from(faces[hit.subshape1 as usize].0 != surface);
        self.normals += u32::from(is_kept);
        let told = || format!("{corner:?}\n{faces:?}\n{kept} is expected, and got {hit:?}");
        self.first.get_or_insert_with(told);
    }
}

/// In 3,000 corners of a floor and a wall, each written in eight ways, the cast gives the face that
/// is nearest by whole numbers, and of several as near the first, with the normal of its surface.
#[test]
fn req_phys_018_a_surface_has_one_answer_in_every_way_to_write_it() {
    let (mut numbers, mut wrong) = (Numbers(1730), Wrong::default());
    for _ in 0..3_000 {
        let corner = numbers.corner();
        // The foot can be two fine steps beside zero, so the surface goes two steps around it.
        let rectangles = [numbers.around(), numbers.around()]
            .map(|[low, high]| [low.map(|at| at - 2), high.map(|at| at + 2)]);
        for _ in 0..8 {
            let faces = numbers.way_to_write(&rectangles);
            wrong.hold(&corner, &faces);
        }
    }
    let first = wrong.first.take().unwrap_or_default();
    assert!(wrong.faces == 0, "of 24,000: {wrong:?}; the first: {first}");
}
