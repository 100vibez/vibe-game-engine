//! The solid things of a route, as its pack gives them: the folder `collision` beside the
//! kits, with `collision.json` and `collision.bin` (version 1 of their form).
//!
//! The file of numbers holds all points first, three numbers of 32 bits each, and then all
//! corners of triangles, a whole number of 32 bits each, with the low byte first. A range of
//! the list is a piece of both: its corners count from its own first point. Ranges are the
//! road, the ground, rocks, walls, rails and houses, each with the kind of surface that a
//! tyre finds on it; trunks are upright capsules. Everything is in the space of the scene
//! of the pack, in metres, with Y up, and nothing here moves or turns it.

use std::path::{Path, PathBuf};

use serde_json::Value;
use vibe_engine::ecs::{Commands, Entity, Res};
use vibe_engine::physics::{
    Collider, ColliderShape, CollisionGroups, PhysicsWorld, QueryFilter, SurfaceKind,
};
use vibe_engine::prelude::*;

use crate::joints::joined;
use crate::road::surface;

/// The version of the form that is read.
pub const VERSION: u64 = 1;
/// How far under a car the ground is looked for, in metres.
const UNDER: f32 = 60.0;
/// How far over its road contact the look for the ground starts, in metres.
const OVER: f32 = 1.0;

/// A piece of the solid world: a closed shape or a patch of ground.
#[derive(Debug, Clone, PartialEq)]
pub struct Range {
    /// Its name in the pack.
    pub id: String,
    /// What it is: `road`, `ground`, `rock`, `wall`, `bridge`, `rail`, `house`, `stop`, `other`.
    pub kind: String,
    /// The kind of surface for the grip of a tyre, one of [`surface`].
    pub surface: u8,
    /// Whether it is a closed shape without a hollow, which is met as its hull.
    pub is_convex: bool,
    /// Its points.
    pub positions: Vec<Vec3>,
    /// Its triangles, by the number of their corners among its points.
    pub triangles: Vec<[u32; 3]>,
}

/// A closed rock lower than this lies loose at the foot of a rock face, in metres.
const LOOSE: f32 = 1.0;

impl Range {
    /// Whether it is a small stone that lies loose, which a car does not meet.
    ///
    /// The floor of the car is 0.12 m over the road. The stones at the foot of the rock of
    /// Fern Weir are up to 0.36 m high: a car that was held into the rock rode up on them with
    /// the lower edge of its body, at 100 km/h onto its roof. The rock behind them, the ditch
    /// and the bank are solid without them. This is a rule of this game, and not of the form of
    /// a pack: the ranges have the stones as the pack gives them.
    #[must_use]
    pub fn is_loose_stone(&self) -> bool {
        let heights = self.positions.iter().map(|place| place.y);
        let (low, high) = heights.fold((f32::MAX, f32::MIN), |(low, high), y| {
            (low.min(y), high.max(y))
        });
        self.kind == "rock" && self.is_convex && high - low < LOOSE
    }
}

/// A trunk: an upright capsule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trunk {
    /// The middle of its foot, on the ground.
    pub foot: Vec3,
    /// Its radius, in metres.
    pub radius: f32,
    /// Its whole height with its round ends, in metres.
    pub height: f32,
}

/// The solid things of a route.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Solids {
    /// The pieces.
    pub ranges: Vec<Range>,
    /// The trunks.
    pub trunks: Vec<Trunk>,
}
resource!(Solids);

/// The kind of surface of a range: what its pack calls it, or what a thing of its kind is
/// made of when the pack does not say.
#[must_use]
pub fn surface_of(kind: &str, named: Option<&str>) -> u8 {
    match named.unwrap_or(kind) {
        "asphalt" | "road" | "bridge" => surface::ASPHALT,
        "kerb" | "stone" => surface::STONE,
        "gravel" | "grass" | "soil" | "ground" => surface::GRAVEL,
        _ => surface::SLOPE,
    }
}

fn number(value: &Value, what: &str) -> Result<f64, String> {
    value.as_f64().ok_or(format!("{what} is not a number"))
}

fn count(value: &Value, what: &str) -> Result<usize, String> {
    let count = value.as_u64().ok_or(format!("{what} is not a count"))?;
    usize::try_from(count).map_err(|error| format!("{what}: {error}"))
}

fn point(value: &Value, what: &str) -> Result<Vec3, String> {
    let at = |axis: usize| number(&value[axis], what).map(|number| number as f32);
    let point = Vec3::new(at(0)?, at(1)?, at(2)?);
    if point.is_finite() {
        Ok(point)
    } else {
        Err(format!("{what} is not a place"))
    }
}

/// The numbers of the file: its points, and its corners.
struct Numbers<'a> {
    points: &'a [[u8; 12]],
    corners: &'a [[u8; 4]],
}

impl Numbers<'_> {
    fn range(&self, value: &Value) -> Result<Range, String> {
        let id = value["id"].as_str().unwrap_or("?").to_owned();
        let part = |first: &str, many: &str| -> Result<std::ops::Range<usize>, String> {
            let first = count(&value[first], first)?;
            Ok(first..first + count(&value[many], many)?)
        };
        let points = part("first_vertex", "vertex_count")?;
        let corners = part("first_index", "index_count")?;
        let points = self.points.get(points).ok_or(format!("{id}: its points"))?;
        let corners = self.corners.get(corners);
        let corners = corners.ok_or(format!("{id}: its corners"))?;
        let (triangles, rest) = corners.as_chunks::<3>();
        if !rest.is_empty() {
            return Err(format!("{id}: a triangle without three corners"));
        }
        let positions: Vec<Vec3> = points.iter().map(place).collect();
        if positions.iter().any(|place| !place.is_finite()) {
            return Err(format!("{id}: a point that is not a place"));
        }
        let triangles: Vec<[u32; 3]> = triangles
            .iter()
            .map(|corners| corners.map(u32::from_le_bytes))
            .collect();
        let is_point = |corner: &u32| (*corner as usize) < positions.len();
        if !triangles.iter().flatten().all(is_point) {
            return Err(format!("{id}: a corner that is no point of it"));
        }
        let kind = value["kind"].as_str().unwrap_or("other").to_owned();
        Ok(Range {
            surface: surface_of(&kind, value["surface"].as_str()),
            is_convex: value["convex"].as_bool().unwrap_or(false),
            id,
            kind,
            positions,
            triangles,
        })
    }
}

fn place(bytes: &[u8; 12]) -> Vec3 {
    let (numbers, _) = bytes.as_chunks::<4>();
    Vec3::new(
        f32::from_le_bytes(numbers[0]),
        f32::from_le_bytes(numbers[1]),
        f32::from_le_bytes(numbers[2]),
    )
}

fn trunk(value: &Value) -> Result<Trunk, String> {
    let trunk = Trunk {
        foot: point(&value["foot"], "the foot of a trunk")?,
        radius: number(&value["radius"], "the radius of a trunk")? as f32,
        height: number(&value["height"], "the height of a trunk")? as f32,
    };
    if trunk.radius > 0.0 && trunk.height > 0.0 {
        Ok(trunk)
    } else {
        Err("a trunk without a size".to_owned())
    }
}

/// Reads the list and the numbers of a pack.
///
/// # Errors
///
/// When the list is of another version, when the numbers are not as many as it says, or
/// when a range or a trunk is not what the form says.
pub fn parse(list: &str, numbers: &[u8]) -> Result<Solids, String> {
    let list: Value = serde_json::from_str(list).map_err(|error| error.to_string())?;
    if list["version"].as_u64() != Some(VERSION) {
        return Err(format!("not version {VERSION} of the form"));
    }
    let points = count(&list["vertex_count"], "vertex_count")?;
    let corners = count(&list["index_count"], "index_count")?;
    if numbers.len() != points * 12 + corners * 4 {
        let (has, wants) = (numbers.len(), points * 12 + corners * 4);
        return Err(format!("{has} bytes of numbers, and the list says {wants}"));
    }
    let (points, corners) = numbers.split_at(points * 12);
    let numbers = Numbers {
        points: points.as_chunks::<12>().0,
        corners: corners.as_chunks::<4>().0,
    };
    let all = |name: &str| list[name].as_array().map_or(&[][..], Vec::as_slice);
    let ranges = all("ranges").iter().map(|range| numbers.range(range));
    let trunks = all("capsules").iter().map(trunk);
    Ok(Solids {
        ranges: ranges.collect::<Result<_, _>>()?,
        trunks: trunks.collect::<Result<_, _>>()?,
    })
}

/// The folder of the solid things of a pack of kits.
#[must_use]
pub fn folder_of(kits: &Path) -> PathBuf {
    kits.join("collision")
}

/// Reads the solid things of a folder.
///
/// # Errors
///
/// When a file is not there, or is not what [`parse`] reads.
pub fn read(folder: &Path) -> Result<Solids, String> {
    let named = |name: &str| folder.join(name);
    let said = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    let list = named("collision.json");
    let list = std::fs::read_to_string(&list).map_err(|error| said(&list, error))?;
    let numbers = named("collision.bin");
    let numbers = std::fs::read(&numbers).map_err(|error| said(&numbers, error))?;
    parse(&list, &numbers)
}

/// How high a trunk is for the camera, in metres: 8, and 40 times its radius where that is
/// less. On Fern Weir only trees that stand more than 25 m from the road are thin enough for
/// that, and one tree is drawn lower than this, by 0.9 m.
fn tall(radius: f32) -> f32 {
    (40.0 * radius).min(8.0)
}

impl Solids {
    /// What stands in the world: a collider for each range and each trunk, where it is, with
    /// its kind of surface. None of them moves. The pieces of a wall are [`joined`] to one, and
    /// a [loose stone](Range::is_loose_stone) has none.
    #[must_use]
    pub fn colliders(&self) -> Vec<(Transform, Collider, SurfaceKind)> {
        let solid = |range: &Range| !range.is_loose_stone();
        let ranges = joined(&self.ranges).into_iter().filter(solid);
        let ranges = ranges.map(|range| {
            let shape = if range.is_convex {
                ColliderShape::ConvexHull {
                    points: range.positions,
                }
            } else {
                ColliderShape::TriMesh {
                    vertices: range.positions,
                    indices: range.triangles,
                }
            };
            let kind = SurfaceKind(range.surface);
            (Transform::default(), Collider::new(shape), kind)
        });
        let trunks = self.trunks.iter().map(|trunk| {
            // The straight part of a capsule is what its round ends leave of its height.
            let straight = (trunk.height / 2.0 - trunk.radius).max(0.01);
            let middle = trunk.foot + Vec3::Y * (straight + trunk.radius);
            let shape = Collider::capsule(straight, trunk.radius);
            (
                Transform::from_position(middle),
                shape,
                SurfaceKind(surface::SLOPE),
            )
        });
        ranges.chain(trunks).collect()
    }

    /// What only the camera meets: the drawn trunks over their colliders. A pack has its
    /// trunks 3 m high, enough for a car, and a camera can be higher.
    ///
    /// This is a stopgap until a pack gives its trunks as high as they are drawn.
    #[must_use]
    pub fn for_the_camera(&self) -> Vec<(Transform, Collider, CollisionGroups)> {
        let over = self.trunks.iter().filter_map(|trunk| {
            let (from, to) = (trunk.height - trunk.radius, tall(trunk.radius));
            let half = (to - from) / 2.0;
            if half <= 0.0 {
                return None;
            }
            let middle = trunk.foot + Vec3::Y * (from + half);
            let shape = Collider::capsule((half - trunk.radius).max(0.01), trunk.radius);
            // It is in the last group and touches none.
            let groups = CollisionGroups::new(1 << 31, 0);
            Some((Transform::from_position(middle), shape, groups))
        });
        over.collect()
    }
}

/// Puts the solid things of the pack into the world, at the start.
pub fn stand(solids: Res<Solids>, mut commands: Commands) {
    for solid in solids.colliders() {
        commands.spawn(solid);
    }
    for trunk in solids.for_the_camera() {
        commands.spawn(trunk);
    }
}

/// Whether something solid is under a car that stands at `at`, its road contact: a car
/// without it has left the ground and falls, and is put back on the road.
#[must_use]
pub fn is_over_ground(world: &PhysicsWorld, car: Entity, at: Vec3) -> bool {
    let filter = QueryFilter::new().excluding(car).without_sensors();
    let from = at + Vec3::Y * OVER;
    let down = world.ray_cast_filtered(from, Vec3::NEG_Y, UNDER + OVER, true, &filter);
    down.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list and its numbers: a square of ground of 4 m and a trunk on it.
    fn pack() -> (String, Vec<u8>) {
        let points: [[f32; 3]; 4] = [[-2., 0., -2.], [2., 0., -2.], [2., 0., 2.], [-2., 0., 2.]];
        let corners: [u32; 6] = [0, 2, 1, 0, 3, 2];
        let mut numbers = Vec::new();
        numbers.extend(points.iter().flatten().flat_map(|n| n.to_le_bytes()));
        numbers.extend(corners.iter().flat_map(|n| n.to_le_bytes()));
        let list = serde_json::json!({
            "version": 1, "unit": "metre", "vertex_count": 4, "index_count": 6,
            "ranges": [{"id": "ground-0", "kind": "ground", "surface": "grass",
                "first_vertex": 0, "vertex_count": 4, "first_index": 0, "index_count": 6,
                "convex": false}],
            "capsules": [{"id": "trunk-0", "foot": [1.0, 0.0, 1.0], "radius": 0.2, "height": 3}]
        });
        (list.to_string(), numbers)
    }

    #[test]
    fn a_pack_is_read_as_its_ranges_and_trunks() {
        let (list, numbers) = pack();
        let solids = parse(&list, &numbers).expect("the pack");
        assert_eq!(solids.ranges.len(), 1);
        let ground = &solids.ranges[0];
        assert_eq!(
            (ground.id.as_str(), ground.kind.as_str()),
            ("ground-0", "ground")
        );
        assert_eq!(ground.surface, surface::GRAVEL);
        assert_eq!(ground.positions[2], Vec3::new(2.0, 0.0, 2.0));
        assert_eq!(ground.triangles, vec![[0, 2, 1], [0, 3, 2]]);
        let trunk = solids.trunks[0];
        assert_eq!(trunk.foot, Vec3::new(1.0, 0.0, 1.0));
        assert_eq!((trunk.radius, trunk.height), (0.2, 3.0));
        // The capsule stands on its foot: its middle is half its height over it.
        let colliders = solids.colliders();
        assert_eq!(colliders.len(), 2);
        assert!((colliders[1].0.position.y - 1.5).abs() < 1e-6);
    }

    #[test]
    fn a_pack_that_is_not_what_its_list_says_is_refused() {
        let (list, numbers) = pack();
        let short = parse(&list, &numbers[..numbers.len() - 4]);
        assert!(short.expect_err("short").contains("bytes of numbers"));
        let other = list.replace("\"version\":1", "\"version\":2");
        assert!(parse(&other, &numbers)
            .expect_err("version")
            .contains("version"));
        // A corner that counts from the start of the file, and not from its range.
        let mut beyond = numbers.clone();
        let at = 4 * 12;
        beyond[at..at + 4].copy_from_slice(&9_u32.to_le_bytes());
        assert!(parse(&list, &beyond)
            .expect_err("corner")
            .contains("no point"));
        // A range that has more points than the file.
        let far = list.replace("\"vertex_count\":4}]", "\"vertex_count\":5}]");
        assert_ne!(far, list);
        assert!(parse(&far, &numbers)
            .expect_err("range")
            .contains("its points"));
    }

    #[test]
    fn a_small_stone_has_no_collider_and_a_boulder_has_one() {
        let block = |kind: &str, high: f32, is_convex| Range {
            id: format!("{kind}-{high}"),
            kind: kind.to_owned(),
            surface: surface::SLOPE,
            is_convex,
            positions: vec![Vec3::ZERO, Vec3::X, Vec3::Z, Vec3::new(0.3, high, 0.3)],
            triangles: vec![[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]],
        };
        let met = |range: Range| {
            let ranges = vec![range];
            let trunks = Vec::new();
            !Solids { ranges, trunks }.colliders().is_empty()
        };
        assert!(!met(block("rock", 0.67, true)), "a stone at the foot");
        assert!(met(block("rock", 1.2, true)), "a boulder");
        assert!(met(block("rock", 0.67, false)), "a piece of a rock face");
        assert!(met(block("other", 0.67, true)), "a log");
    }

    #[test]
    fn a_surface_has_the_grip_of_what_it_is() {
        assert_eq!(surface_of("road", Some("asphalt")), surface::ASPHALT);
        assert_eq!(surface_of("road", Some("kerb")), surface::STONE);
        assert_eq!(surface_of("ground", Some("grass")), surface::GRAVEL);
        assert_eq!(surface_of("ground", None), surface::GRAVEL);
        assert_eq!(surface_of("road", None), surface::ASPHALT);
        assert_eq!(surface_of("rock", None), surface::SLOPE);
        assert_eq!(surface_of("wall", Some("rock")), surface::SLOPE);
    }
}
