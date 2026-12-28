//! What stands along the road and what the car is made of: the models of the kits, each at
//! its place.
//!
//! A kit is a folder of model files with a list of its parts (`parts.json`) and, for a kit of
//! the road, its own numbers (`section.json`). Every file has metres, Y up, +Z along the way
//! at the start and +X at the left of the driver, and so has the world here. The survey has
//! +X at the right, so its X changes sign once, and nothing is mirrored.
//!
//! The models are not in the repository. `unpack-kits.py` makes the folder of the unpacked
//! kits, which is `kits` beside this program, or the one that `COPPER_KITS` names.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

mod arms;

use std::collections::BTreeMap;
use std::path::PathBuf;

use glam::Mat3;
use serde_json::Value;
use vibe_engine::assets::AssetRoot;
use vibe_engine::core::Parent;
use vibe_engine::ecs::{Commands, Entity, Inactive, Query, Res, World};
use vibe_engine::prelude::*;

use crate::chase::Chase;
use arms::Arm;

/// The variable of the environment that names the folder of the unpacked kits.
pub const FOLDER: &str = "COPPER_KITS";
/// The folder of the kits when the environment names none.
const OWN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/kits");

/// The kit that a thing of the scenery is from, such as `terrain` or `chestnut`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FromKit(pub String);
component!(FromKit);

/// A model file at its place in the world.
#[derive(Debug, Clone)]
pub struct Piece {
    /// The kit, without its number.
    pub kit: String,
    /// The file, from the folder of the kits.
    pub file: String,
    /// Where it stands.
    pub place: Transform,
}

/// The folder of the unpacked kits and the tier that is drawn.
#[derive(Debug, Clone)]
pub struct Kits {
    folder: PathBuf,
    tier: String,
}

impl Kits {
    /// The folder that the environment names or the one beside the program, with the tier
    /// that `COPPER_TIER` names or `mid`. `None` when there is no such folder.
    #[must_use]
    pub fn find() -> Option<Self> {
        let named = std::env::var_os(FOLDER).map(PathBuf::from);
        let folder = named.unwrap_or_else(|| PathBuf::from(OWN));
        let tier = std::env::var("COPPER_TIER").unwrap_or_else(|_| "mid".to_owned());
        folder.is_dir().then_some(Self { folder, tier })
    }

    /// The root that the names of the model files start from.
    #[must_use]
    pub fn root(&self) -> AssetRoot {
        AssetRoot::new(&self.folder)
    }

    /// The newest version of a kit: of the folders `<name>-<number>`, the highest number.
    fn newest(&self, name: &str) -> Result<String, String> {
        let version = |entry: std::fs::DirEntry| {
            let file = entry.file_name().into_string().ok()?;
            let number = file.strip_prefix(name)?.strip_prefix('-')?;
            Some((number.parse::<u32>().ok()?, file))
        };
        let entries = std::fs::read_dir(&self.folder).map_err(|error| error.to_string())?;
        let newest = entries.flatten().filter_map(version).max();
        newest
            .map(|(_, file)| file)
            .ok_or_else(|| format!("no kit {name}-<number> in {}", self.folder.display()))
    }

    fn json(&self, file: &str) -> Result<Value, String> {
        let file = self.folder.join(file);
        let text = std::fs::read_to_string(&file)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", file.display()))
    }

    /// The parts of a kit in the tier that is drawn.
    fn parts(&self, name: &str) -> Result<BTreeMap<String, Part>, String> {
        let folder = format!("{}/{}", self.newest(name)?, self.tier);
        let list = self.json(&format!("{folder}/parts.json"))?;
        // A newer list has the parts under a key of their own.
        let list = list.get("parts").unwrap_or(&list).as_object();
        let list = list.ok_or("a list of parts is not a list")?;
        let read = |(part, value): (&String, &Value)| {
            let missing = |field| format!("the part {part} of {name} has no {field}");
            let read = Part {
                file: format!(
                    "{folder}/{}",
                    value["file"].as_str().ok_or(missing("file"))?
                ),
                parent: value["parent"].as_str().unwrap_or("root").to_owned(),
                pivot: vector(&value["pivot"]).ok_or(missing("pivot"))?,
                axis: vector(&value["axis"]).ok_or(missing("axis"))?,
                wrist: vector(&value["wrist"]),
            };
            Ok((part.clone(), read))
        };
        list.iter().map(read).collect()
    }
}

/// A part of a kit.
#[derive(Debug, Clone)]
struct Part {
    file: String,
    parent: String,
    /// Where its origin is at rest, from the origin of the kit.
    pivot: Vec3,
    /// The axis that it turns about.
    axis: Vec3,
    /// Where the hand begins, for a forearm.
    wrist: Option<Vec3>,
}

/// Three numbers of a list.
fn vector(value: &Value) -> Option<Vec3> {
    let number = |index: usize| Some(value.get(index)?.as_f64()? as f32);
    Some(Vec3::new(number(0)?, number(1)?, number(2)?))
}

/// The list of everything that stands along the road, with its places.
const MANIFEST: &str = "copper-cut-420.json";

/// How far from the middle of the road the first line of the trees ends, in metres. It
/// stands within 7.5 m, and the trees behind it are at more than 10 m.
const FIRST_LINE: f64 = 9.0;

/// The pieces of the scenery, as the manifest lists them: a file with a place, a turn and a
/// size in the world, with nothing to convert.
///
/// # Errors
///
/// When the manifest is missing or an entry of it cannot be read. The message says which.
pub fn pieces(kits: &Kits) -> Result<Vec<Piece>, String> {
    let manifest = kits.json(MANIFEST)?;
    let parts = manifest["parts"].as_array();
    let parts = parts.ok_or_else(|| format!("{MANIFEST} has no parts"))?;
    parts.iter().map(|part| piece(kits, part)).collect()
}

/// One entry of the manifest.
fn piece(kits: &Kits, part: &Value) -> Result<Piece, String> {
    let id = part["id"].as_str().unwrap_or("an entry without a name");
    let missing = |field: &str| format!("{id} in {MANIFEST} has no {field}");
    let archive = part["archive"].as_str().ok_or_else(|| missing("archive"))?;
    let folder = archive.trim_end_matches(".zip").trim_end_matches("-shared");
    // What stands behind the first line is drawn with its light model.
    let aside = part["surveyRight"].as_f64().unwrap_or(0.0).abs();
    let tier = if aside > FIRST_LINE {
        "low"
    } else {
        &kits.tier
    };
    let file = part["files"][tier].as_str();
    let file = file.ok_or_else(|| missing(tier))?;
    let turn = &part["rotation"];
    let number = |index: usize| turn.get(index).and_then(Value::as_f64).map(|n| n as f32);
    let turn = (|| {
        Some(Quat::from_xyzw(
            number(0)?,
            number(1)?,
            number(2)?,
            number(3)?,
        ))
    })();
    Ok(Piece {
        kit: part["kit"]
            .as_str()
            .ok_or_else(|| missing("kit"))?
            .to_owned(),
        file: format!("{folder}/{file}"),
        place: Transform {
            position: vector(&part["translation"]).ok_or_else(|| missing("translation"))?,
            rotation: turn.ok_or_else(|| missing("rotation"))?.normalize(),
            scale: vector(&part["scale"]).ok_or_else(|| missing("scale"))?,
        },
    })
}

/// A fixed eye to compare pictures from, with a place for the car.
#[derive(Debug, Clone)]
pub struct Eye {
    /// Where the eye is, and how it is turned.
    pub camera: Transform,
    /// The angle of view from top to bottom, in degrees.
    pub view: f32,
    /// Where the car stands: the root of [`place_car`].
    pub car: Transform,
}

/// The fixed eyes of the manifest, by their names `A`, `B` and `C`.
///
/// # Errors
///
/// When the manifest is missing or an eye of it cannot be read.
pub fn eyes(kits: &Kits) -> Result<BTreeMap<String, Eye>, String> {
    let manifest = kits.json(MANIFEST)?;
    let eyes = manifest["cameras"].as_object();
    let eyes = eyes.ok_or_else(|| format!("{MANIFEST} has no cameras"))?;
    let read = |(name, value): (&String, &Value)| {
        let eye = eye(value).ok_or_else(|| format!("the eye {name} cannot be read"))?;
        Ok((name.clone(), eye))
    };
    eyes.iter().map(read).collect()
}

/// One eye of the manifest.
fn eye(value: &Value) -> Option<Eye> {
    let (place, aim) = (vector(&value["eye"])?, vector(&value["aim"])?);
    let back = (place - aim).try_normalize()?;
    let right = Vec3::Y.cross(back).try_normalize()?;
    let level = Quat::from_mat3(&Mat3::from_cols(right, back.cross(right), back));
    let roll = value["rollClockwise"].as_f64().unwrap_or(0.0) as f32;
    let rows = &value["axes"];
    let rows = [vector(&rows[0])?, vector(&rows[1])?, vector(&rows[2])?];
    // The file has the rows of the matrix. Its columns are the left, the top and the nose.
    let axes = Mat3::from_cols(rows[0], rows[1], rows[2]).transpose();
    Some(Eye {
        // The picture turns clockwise when the camera turns the other way.
        camera: Transform::from_position(place)
            .with_rotation(level * Quat::from_rotation_z(roll.to_radians())),
        view: value["fov"].as_f64()? as f32,
        car: Transform::from_position(vector(&value["root"])?)
            .with_rotation(Quat::from_mat3(&axes).normalize()),
    })
}

/// The lamp behind the window of the house: its strength, in candela, and how far it goes,
/// in metres. The kit gives the power of a lamp in another renderer, so these are set by eye.
const LAMP: (f32, f32) = (12.0, 9.0);

/// Puts the lamp of the house into the world, from the manifest.
///
/// # Errors
///
/// When the manifest has no lamp or not the house that it belongs to.
pub fn place_lamp(world: &mut World, kits: &Kits) -> Result<(), String> {
    let manifest = kits.json(MANIFEST)?;
    let lamp = &manifest["windowLamp"];
    let parts = manifest["parts"].as_array();
    let house = parts.and_then(|parts| parts.iter().find(|part| part["id"] == lamp["parent"]));
    let house = piece(kits, house.ok_or("the lamp has no house")?)?.place;
    let place = vector(&lamp["local"]).ok_or("the lamp has no place")?;
    let colour = vector(&lamp["colour"]).ok_or("the lamp has no colour")?;
    world.spawn((
        Name::new("Lamp in the window"),
        Transform::from_position(house.position + house.rotation * place),
        PointLight {
            color: colour,
            intensity: LAMP.0,
            range: LAMP.1,
            ..PointLight::default()
        },
        FromKit("house".to_owned()),
    ));
    Ok(())
}

/// Puts the pieces into the world.
pub fn place(world: &mut World, pieces: Vec<Piece>) {
    for piece in pieces {
        world.spawn((
            Name::new(piece.file.clone()),
            piece.place,
            Mesh::asset(piece.file),
            FromKit(piece.kit),
        ));
    }
}

/// How the car stands and turns its parts in this frame.
///
/// It is on the root of the drawn car, whose nose is along +Z and whose origin is on the road
/// below the middle between the axles. The wheels are in the order front left, front right,
/// rear left, rear right.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CarPose {
    /// How far each wheel is up from its place at rest, in metres.
    pub travel: [f32; 4],
    /// The turn of the front wheels, in radians. Positive is to the left.
    pub steer: f32,
    /// How far each wheel has rolled forward, in radians.
    pub rolled: [f32; 4],
    /// The turn of the steering wheel, in radians. Positive is to the left.
    pub steering_wheel: f32,
    /// The turns of the engine in a minute, for the needle of the dial.
    pub rpm: f32,
}
component!(CarPose);

/// A part of the car that moves against its body.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Moves {
    /// The carrier of a wheel, which goes up and down and steers.
    Carrier(usize),
    /// A wheel, which rolls in its carrier.
    Wheel(usize),
    SteeringWheel,
    Needle,
    UpperArm(Arm),
    ForeArm(Arm),
}

/// A part of the car that moves, with its place at rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarPart {
    moves: Moves,
    rest: Vec3,
    axis: Vec3,
}
component!(CarPart);

/// The view that a part of the car is drawn in. A part without one is drawn in both, like
/// the cabin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarView {
    /// From outside: the body and the head of the driver.
    Outside,
    /// From the driver's seat. The body would hide the road, and the head is around the eye.
    Seat,
}
component!(CarView);

/// The wheels as the files name them.
const WHEELS: [&str; 4] = ["FL", "FR", "RL", "RR"];
/// The turns of the engine at the end of the dial.
const DIAL_END: f32 = 8400.0;
/// The turn of the needle at rest, in degrees. At the end of the dial it is the opposite.
const NEEDLE_REST: f32 = 132.0;

/// What a part of the running gear or of the cabin does.
fn moves(part: &str) -> Option<Moves> {
    let wheel = |name: &str| WHEELS.iter().position(|wheel| *wheel == name);
    if let Some(name) = part.strip_prefix("carrier") {
        return wheel(name).map(Moves::Carrier);
    }
    if let Some(name) = part.strip_prefix("spin") {
        return wheel(name).map(Moves::Wheel);
    }
    match part {
        "wheel" => Some(Moves::SteeringWheel),
        "needle" => Some(Moves::Needle),
        _ => None,
    }
}

/// The arm that a part belongs to, and what it does as a part of it.
fn arm(name: &str, parts: &BTreeMap<String, Part>) -> Option<Moves> {
    let (moves, side): (fn(Arm) -> Moves, _) = match name.strip_prefix("upperArm") {
        Some(side) => (Moves::UpperArm, side),
        None => (Moves::ForeArm, name.strip_prefix("foreArm")?),
    };
    let (wheel, fore) = (parts.get("wheel")?, parts.get(&format!("foreArm{side}"))?);
    Some(moves(Arm {
        shoulder: parts.get(&format!("upperArm{side}"))?.pivot,
        elbow: fore.pivot,
        wrist: fore.wrist?,
        hub: wheel.pivot,
        axis: wheel.axis,
    }))
}

/// Puts the car into the world, with its parts under one entity, and gives that entity.
///
/// # Errors
///
/// When a kit of the car is missing or its list cannot be read.
pub fn place_car(world: &mut World, kits: &Kits) -> Result<Entity, String> {
    let gear = kits.parts("gear")?;
    let cabin = kits.parts("cabin")?;
    let root = world.spawn((Name::new("Car"), Transform::default(), CarPose::default()));
    let tier = &kits.tier;
    let shell = format!("copper-shell-second/{tier}/copper-shell-{tier}.glb");
    world.spawn((
        Name::new("Car body"),
        Parent(root),
        Transform::default(),
        Mesh::asset(shell),
        FromKit("shell".to_owned()),
        CarView::Outside,
    ));
    place_parts(world, root, "gear", &gear);
    place_parts(world, root, "cabin", &cabin);
    Ok(root)
}

/// Puts the parts of a kit under the entity `root`, each under its parent.
fn place_parts(world: &mut World, root: Entity, kit: &str, parts: &BTreeMap<String, Part>) {
    let mut entities: BTreeMap<&str, Entity> = BTreeMap::new();
    // Parents come first. No list here is deeper than two.
    let (first, second): (Vec<_>, Vec<_>) = parts
        .iter()
        .partition(|(_, part)| !parts.contains_key(&part.parent));
    for (name, part) in first.into_iter().chain(second) {
        let parent = parts.get(&part.parent).map_or(Vec3::ZERO, |up| up.pivot);
        let rest = part.pivot - parent;
        let under = entities.get(part.parent.as_str()).copied().unwrap_or(root);
        let entity = world.spawn((
            Name::new(name.clone()),
            Parent(under),
            Transform::from_position(rest),
            Mesh::asset(part.file.clone()),
            FromKit(kit.to_owned()),
        ));
        if let Some(moves) = moves(name).or_else(|| arm(name, parts)) {
            let axis = part.axis;
            world.insert(entity, CarPart { moves, rest, axis });
        }
        if name == "head" {
            world.insert(entity, CarView::Outside);
        }
        entities.insert(name, entity);
    }
}

/// Moves the parts of the car as its [`CarPose`] says.
pub fn pose_car(cars: Query<&CarPose>, mut parts: Query<(&CarPart, &mut Transform)>) {
    if let Some(car) = cars.iter().next() {
        for (part, mut place) in &mut parts {
            *place = posed(part, car);
        }
    }
}

/// Where a part of the car is, from its parent.
fn posed(part: &CarPart, car: &CarPose) -> Transform {
    let axis = part.axis.normalize_or(Vec3::Y);
    let rest = Transform::from_position(part.rest);
    match part.moves {
        Moves::Carrier(wheel) => {
            let steer = if wheel < 2 { car.steer } else { 0.0 };
            Transform::from_position(part.rest + Vec3::Y * car.travel[wheel])
                .with_rotation(Quat::from_rotation_y(steer))
        }
        Moves::Wheel(wheel) => rest.with_rotation(Quat::from_axis_angle(axis, car.rolled[wheel])),
        // Its axis points at the driver, so that a turn about it is one to the left.
        Moves::SteeringWheel => rest.with_rotation(Quat::from_axis_angle(axis, car.steering_wheel)),
        Moves::Needle => {
            let share = (car.rpm / DIAL_END).clamp(0.0, 1.0);
            let turn = NEEDLE_REST * (1.0 - 2.0 * share);
            rest.with_rotation(Quat::from_axis_angle(axis, turn.to_radians()))
        }
        Moves::UpperArm(arm) => arm.turned(car.steering_wheel)[0],
        Moves::ForeArm(arm) => arm.turned(car.steering_wheel)[1],
    }
}

/// Draws the parts of the car that belong to a view, and not those of the other view.
pub fn show_view(world: &mut World, view: CarView) {
    let parts: Vec<(Entity, CarView)> = {
        let mut parts = world.query::<(Entity, &CarView)>();
        parts
            .iter(world)
            .map(|(entity, of)| (entity, *of))
            .collect()
    };
    for (entity, of) in parts {
        world.set_active(entity, of == view);
    }
}

/// Follows the choice of the camera: the body and the head are only drawn from outside.
pub fn choose_view(
    chase: Res<Chase>,
    parts: Query<(Entity, &CarView, Option<&Inactive>)>,
    mut commands: Commands,
) {
    let view = if chase.from_the_seat {
        CarView::Seat
    } else {
        CarView::Outside
    };
    for (entity, of, hidden) in &parts {
        if hidden.is_some() == (*of == view) {
            commands.set_active(entity, *of == view);
        }
    }
}

#[cfg(test)]
mod tests;
