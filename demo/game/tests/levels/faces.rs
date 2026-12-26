//! REQ-DEMO-003, criteria 4 and 5: the boxes of a level share no visible plane, and no joint
//! of theirs is only an edge.
//!
//! The test knows boxes only: not the models, and not what hangs in front of a box. Doors and
//! what the player carries are where the scene has them, and hide nothing.

use super::*;
use vibe_engine::prelude::*;

/// Two faces that are nearer than this are in one plane for the depth of a picture.
const SAME_PLANE: f32 = 0.002;
/// How far in front of a face it is asked whether another box covers it.
const IN_FRONT: f32 = 0.004;
/// The points of a shared part along each of its sides.
const POINTS: u16 = 7;
/// The height of the eyes over the ground.
const EYES: f32 = 1.6;
/// A joint that is shorter lets no light in that is seen, as at the end of a kerb.
const JOINT: f32 = 0.3;

/// A box of a level, in the world.
struct Block {
    name: String,
    centre: Vec3,
    turn: Quat,
    half: Vec3,
    /// Whether it is away at times: a leaf of a door, or a crate that is carried.
    moves: bool,
}

/// One face of a box.
struct Face<'a> {
    block: &'a Block,
    axis: usize,
    normal: Vec3,
    middle: Vec3,
}

impl Block {
    fn faces(&self) -> impl Iterator<Item = Face<'_>> {
        (0..6).map(|side| {
            let (axis, sign) = (side / 2, if side % 2 == 0 { 1.0 } else { -1.0 });
            let normal = self.turn * (Vec3::AXES[axis] * sign);
            let middle = self.centre + normal * self.half[axis];
            Face {
                block: self,
                axis,
                normal,
                middle,
            }
        })
    }

    fn holds(&self, point: Vec3) -> bool {
        let inside = self.turn.inverse() * (point - self.centre);
        inside.abs().cmplt(self.half).all()
    }

    /// Whether the box is between two points.
    fn blocks(&self, from: Vec3, to: Vec3) -> bool {
        let back = self.turn.inverse();
        let (start, way) = (back * (from - self.centre), back * (to - from));
        // A way along a side of the box is taken as very slightly turned.
        let is_along = way.abs().cmplt(Vec3::splat(1e-7));
        let way = Vec3::select(is_along, Vec3::splat(1e-7), way);
        let (a, b) = ((-self.half - start) / way, (self.half - start) / way);
        let enters = a.min(b).max_element().max(1e-4);
        let leaves = a.max(b).min_element().min(0.9995);
        enters < leaves
    }

    /// The corners of the box along the axes of the world, if it is not turned.
    fn corners(&self) -> Option<(Vec3, Vec3)> {
        let straight = self.turn.abs_diff_eq(Quat::IDENTITY, 1e-5);
        straight.then_some((self.centre - self.half, self.centre + self.half))
    }
}

impl Face<'_> {
    /// Points on the part that both faces have, in the plane of this one.
    fn shared(&self, other: &Self) -> Vec<Vec3> {
        let (b, o) = (self.block, other.block);
        let [u, v] = [(self.axis + 1) % 3, (self.axis + 2) % 3];
        // The other face, seen along the sides of this one.
        let turn = b.turn.inverse() * o.turn;
        let at = b.turn.inverse() * (o.centre - b.centre);
        let reach = |side: usize| -> f32 {
            (0..3)
                .map(|k| (turn * Vec3::AXES[k])[side].abs() * o.half[k])
                .sum()
        };
        let part = |side: usize| {
            let low = (-b.half[side]).max(at[side] - reach(side));
            (low, b.half[side].min(at[side] + reach(side)) - low)
        };
        let ((u0, u_length), (v0, v_length)) = (part(u), part(v));
        if u_length < 1e-3 || v_length < 1e-3 {
            return Vec::new();
        }
        let step = |i: u16| (f32::from(i) + 0.5) / f32::from(POINTS);
        let grid = (0..POINTS).flat_map(|i| (0..POINTS).map(move |j| (step(i), step(j))));
        let points = grid.map(|(i, j)| {
            let along = Vec3::AXES[u] * (u0 + i * u_length) + Vec3::AXES[v] * (v0 + j * v_length);
            self.middle + b.turn * along
        });
        // A turned face fills only a part of the rectangle around it.
        let behind = self.normal * IN_FRONT;
        points.filter(|point| o.holds(*point - behind)).collect()
    }

    fn is_in_plane_of(&self, other: &Self) -> bool {
        self.normal.dot(other.normal) > 0.999_99
            && (self.middle - other.middle).dot(self.normal).abs() < SAME_PLANE
    }
}

/// The boxes of a scene that are drawn.
fn blocks(scene: &SceneDocument) -> Vec<Block> {
    let line = |entity| {
        std::iter::successors(Some(entity), |e: &&EntityData| {
            let parent = e.parent?;
            scene.entities.iter().find(|other| other.id == parent)
        })
    };
    let is_cube = |entity: &&EntityData| {
        let mesh = entity.components.get("Mesh");
        mesh.is_some_and(|mesh| mesh.0["source"]["Primitive"] == "Cube")
    };
    let moves = |entity: &EntityData| {
        let body = entity
            .components
            .get("RigidBody")
            .and_then(|b| b.0.as_str());
        matches!(body, Some("Dynamic" | "KinematicPositionBased"))
    };
    let cubes = scene.entities.iter().filter(is_cube);
    cubes
        .map(|entity| {
            let world = line(entity).fold(Mat4::IDENTITY, |m, e| e.transform.to_matrix() * m);
            let (scale, turn, centre) = world.to_scale_rotation_translation();
            Block {
                name: entity.name.clone(),
                centre,
                turn,
                half: scale.abs() * 0.5,
                moves: line(entity).any(moves),
            }
        })
        .collect()
}

/// Eyes over a rectangle of ground, one each metre: `[x, x, z, z]` and the height.
fn eyes_over([x0, x1, z0, z1]: [f32; 4], ground: f32) -> impl Iterator<Item = Vec3> {
    let steps = |from: f32, to: f32| {
        let count = (to - from).ceil() as u16;
        (0..=count).map(move |i| from + (to - from) * f32::from(i) / f32::from(count))
    };
    steps(x0, x1).flat_map(move |x| steps(z0, z1).map(move |z| Vec3::new(x, ground + EYES, z)))
}

/// Where the player of a level can be.
fn eyes(file: &str) -> Vec<Vec3> {
    let room = eyes_over([-4.6, 4.6, -4.6, 4.6], 0.0);
    match file {
        "Content/Scenes/Courtyard.vscene" => eyes_over([-7.5, 7.5, -15.5, 5.5], 0.0)
            .chain(eyes_over([-7.0, -3.0, -7.5, -4.5], 0.7))
            .chain(eyes_over([-3.7, 3.7, -23.4, -16.0], 0.0))
            .collect(),
        "Content/Scenes/Archive.vscene" => room
            .chain(eyes_over([-4.6, 4.6, -39.5, -4.6], 0.0))
            .collect(),
        "Content/Scenes/Room.vscene" => room.collect(),
        "Content/Scenes/Tower.vscene" => {
            let lift = (0..=12).flat_map(|i| {
                let up = i as f32;
                [-1.3, 0.0, 1.3].map(|x| Vec3::new(x, 2.5 + EYES + up, -10.0 - up / 3.0))
            });
            eyes_over([-5.6, 5.6, -0.6, 5.6], 0.0)
                .chain(eyes_over([-5.6, 5.6, -8.2, -1.2], 2.48))
                .chain(lift)
                .chain(eyes_over([-3.7, 3.7, -21.2, -15.8], 14.48))
                .collect()
        }
        other => panic!("{other}: say where its player can be"),
    }
}

/// The pairs of boxes with faces in one plane that an eye sees, and where.
fn seen_twice(blocks: &[Block], eyes: &[Vec3]) -> Vec<String> {
    let faces: Vec<Face> = blocks.iter().flat_map(Block::faces).collect();
    let is_seen = |point: Vec3, normal: Vec3| {
        let clear = |eye: &Vec3| {
            (*eye - point).dot(normal) > 0.02
                && !blocks.iter().any(|b| !b.moves && b.blocks(point, *eye))
        };
        !blocks.iter().any(|b| !b.moves && b.holds(point)) && eyes.iter().any(clear)
    };
    let mut found = Vec::new();
    for (i, face) in faces.iter().enumerate() {
        let others = faces[i + 1..]
            .iter()
            .filter(|other| !std::ptr::eq(face.block, other.block) && face.is_in_plane_of(other));
        found.extend(others.filter_map(|other| {
            let points = face.shared(other).into_iter();
            let mut points = points.map(|point| point + face.normal * IN_FRONT);
            let at = points.find(|point| is_seen(*point, face.normal))?;
            let (one, two) = (&face.block.name, &other.block.name);
            Some(format!("{one} and {two} at {at:.2}"))
        }));
    }
    found
}

/// The pairs of boxes that touch only along an edge with nothing beside it, so that light
/// passes between them.
fn joined_by_an_edge(blocks: &[Block]) -> Vec<String> {
    let straight: Vec<_> = blocks
        .iter()
        .filter_map(|b| Some((b, b.corners()?)))
        .collect();
    let is_filled = |point: Vec3| blocks.iter().any(|b| !b.moves && b.holds(point));
    let mut found = Vec::new();
    for (i, (a, (a0, a1))) in straight.iter().enumerate() {
        for (b, (b0, b1)) in &straight[i + 1..] {
            let (low, high) = (a0.max(*b0), a1.min(*b1));
            let shared = high - low;
            let touch = |axis: usize| shared[axis].abs() < SAME_PLANE;
            let Some(along) = (0..3).find(|k| (0..3).all(|other| touch(other) == (other != *k)))
            else {
                continue;
            };
            if shared[along] < JOINT {
                continue;
            }
            let [u, v] =
                [Vec3::AXES[(along + 1) % 3], Vec3::AXES[(along + 2) % 3]].map(|a| a * IN_FRONT);
            let is_open = |step: u16| {
                let part = (f32::from(step) + 0.5) / 20.0 - 0.5;
                let at = (low + high) * 0.5 + Vec3::AXES[along] * part * shared[along];
                let sides = [at + u + v, at - u - v, at + u - v, at - u + v].map(is_filled);
                sides == [true, true, false, false] || sides == [false, false, true, true]
            };
            if (0..20).any(is_open) {
                found.push(format!(
                    "{} and {} at {:.2}",
                    a.name,
                    b.name,
                    (low + high) * 0.5
                ));
            }
        }
    }
    found
}

#[test]
fn req_demo_003_no_visible_place_of_a_level_has_two_faces_in_one_plane() {
    let found = LEVELS.map(|file| (file, seen_twice(&blocks(&level(file)), &eyes(file))));
    let count: usize = found.iter().map(|(_, pairs)| pairs.len()).sum();
    assert_eq!(count, 0, "faces that flicker: {found:#?}");
}

#[test]
fn req_demo_003_no_boxes_of_a_level_are_joined_only_by_an_edge() {
    let found = LEVELS.map(|file| (file, joined_by_an_edge(&blocks(&level(file)))));
    let count: usize = found.iter().map(|(_, pairs)| pairs.len()).sum();
    assert_eq!(count, 0, "joints that let light through: {found:#?}");
}

/// Criterion 6: seen from the hall of the Archive, the wall to the first room is one plane
/// with a door in it. A look goes from the hall towards the room every 10 cm; it meets the
/// face of the wall, or goes through the door. The scene of the showcase is a copy of the
/// Archive with the same entry.
#[test]
fn req_demo_003_the_wall_at_the_entry_of_the_archive_is_flat_from_the_hall() {
    for scene in [
        "Content/Scenes/Archive.vscene",
        "Content/Showcase/SunlitArchive.vscene",
    ] {
        expect_a_flat_entry(scene);
    }
}

fn expect_a_flat_entry(scene: &str) {
    let blocks = blocks(&level(scene));
    let wall = blocks.iter().find(|block| block.name == "WallFrontLeft");
    let (low, high) = wall
        .and_then(Block::corners)
        .expect("the wall beside the door");
    let (face, room) = (low.z, high.z);
    let from = face - 0.5;
    // Where a look at this place of the hall's inside first meets a box.
    let first = |x: f32, y: f32| {
        let on_the_way = blocks.iter().filter_map(|block| {
            let (low, high) = block.corners()?;
            let is_in_front = low.x < x && x < high.x && low.y < y && y < high.y && high.z > from;
            (is_in_front && !block.moves).then_some(low.z.max(from))
        });
        on_the_way.fold(f32::INFINITY, f32::min)
    };
    // The inside of the hall is 10 m wide and 5 m high. The looks are 3 cm beside the round
    // numbers, so that none goes along the seam of two boxes.
    let places = (0..100u8).flat_map(|i| (0..50u8).map(move |j| (i, j)));
    let places = places.map(|(i, j)| (-4.97 + 0.1 * f32::from(i), 0.03 + 0.1 * f32::from(j)));
    let met: Vec<(f32, f32, f32)> = places.map(|(x, y)| (x, y, first(x, y))).collect();
    let wrong: Vec<_> = met
        .iter()
        .filter(|(.., z)| *z <= room && (z - face).abs() > 1e-3)
        .map(|(x, y, z)| format!("at x {x:.1}, y {y:.1} the first box is at z {z:.2}"))
        .collect();
    assert!(
        wrong.is_empty(),
        "{scene}: the face is at z {face}: {wrong:#?}"
    );
    let door = met.iter().filter(|(.., z)| *z > room).count();
    assert!(
        (400..700).contains(&door),
        "{scene}: a door of about 2 x 3 m: {door}"
    );
}
