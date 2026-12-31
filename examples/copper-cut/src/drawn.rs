//! The road as models that are made here: what the car stands on, the plain picture of
//! the road, and the straight after 420 m with the pictures of the pavement of the kits.
//!
//! The pavement of the kits has one picture for every 10 m of road: across the road it
//! takes the picture from 0.005 to 0.995, and along the road from 0.005 with 0.0735 for
//! each metre. The asphalt of the straight goes on with that pattern, with the material
//! and the pictures of the last piece of the pavement, so that the road does not change
//! where the kits end. Without kits it is plain, as the rest of the road.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::collections::{BTreeMap, HashMap};

use vibe_engine::assets::road::DrawnMesh;
use vibe_engine::assets::{
    MeshInModel, MeshPart, Model, ModelMaterial, ModelNode, ModelTexture, PictureSettings,
};
use vibe_engine::ecs::{Commands, OptionalRes, Res, ResMut};
use vibe_engine::physics::{ColliderShape, ModelShape, SurfaceKind};
use vibe_engine::prelude::*;

use crate::game::Plain;
use crate::road::{self, Course};
use crate::scenery::Piece;
use crate::world;

/// The colours of the plain road: asphalt, gravel, stone, what rises and falls beside it,
/// the paint of an edge line and the grass of a verge.
const PLAIN: [[f32; 3]; 6] = [
    [0.05, 0.05, 0.055],
    [0.42, 0.38, 0.33],
    [0.5, 0.49, 0.46],
    [0.3, 0.33, 0.27],
    [0.8, 0.8, 0.78],
    [0.1, 0.17, 0.05],
];
/// The metres of road that one repeat of the picture of the pavement covers.
const REPEAT: f32 = 10.0;
/// Where the picture of the pavement begins across the road and where it ends.
const ACROSS: (f32, f32) = (0.005, 0.995);
/// Where the picture of the pavement begins along the road, and its part for a metre.
const ALONG: (f32, f32) = (0.005, 0.0735);

/// The file of the last piece of the pavement of the kits, from the folder of the kits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pavement(pub String);
resource!(Pavement);

/// The kits draw the straight themselves from 420 m to this station of the survey: what is
/// made here is drawn only after it. The wheels ride on what is made here all the way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KitRunoff(pub f64);
resource!(KitRunoff);

impl KitRunoff {
    /// Where the runoff of the kits ends, in metres of the survey.
    pub const END: f64 = 520.0;

    /// The runoff of the kits, if the pieces have one.
    #[must_use]
    pub fn of(pieces: &[Piece]) -> Option<Self> {
        let has = pieces.iter().any(|piece| piece.kit == "runoff");
        has.then_some(Self(Self::END))
    }
}

/// The asphalt of the straight, until the pavement of the kits is read.
#[derive(Debug, Clone, Default)]
pub struct Straight(Option<DrawnMesh>);
resource!(Straight);

/// The file of the piece of the pavement that ends where the kits end.
#[must_use]
pub fn last_pavement(pieces: &[Piece]) -> Option<String> {
    let pavement = pieces.iter().filter(|piece| piece.kit == "pavement");
    pavement.map(|piece| piece.file.clone()).max()
}

/// Adds the making of the road to a game.
pub fn set_up(app: &mut App) {
    app.insert_resource(Straight::default());
    // On the route of a pack the car stands on the solid things of the pack, and the road
    // of the first drive is not made.
    if app.world().contains_resource::<crate::collision::Solids>() {
        app.add_startup_system(crate::collision::stand);
        return;
    }
    app.add_startup_system(make_road);
    app.add_system(lay_pavement);
}

/// A model of one mesh.
fn model(parts: Vec<MeshPart>, materials: Vec<ModelMaterial>) -> Model {
    Model {
        nodes: vec![ModelNode::of_mesh(0, Mat4::IDENTITY.to_cols_array_2d())],
        clips: Vec::new(),
        meshes: vec![MeshInModel { name: None, parts }],
        materials,
        textures: Vec::new(),
        picture_settings: PictureSettings::default(),
        emissive_luminance: 1.0,
        level_sizes: Vec::new(),
    }
}

/// The model of a plain stretch of road.
fn plain(drawn: BTreeMap<u8, DrawnMesh>) -> Model {
    let colour = |colour: &[f32; 3]| ModelMaterial {
        base_color: [colour[0], colour[1], colour[2], 1.0],
        metallic: 0.0,
        roughness: 0.9,
        ..ModelMaterial::default()
    };
    let part = |(material, mesh): (u8, DrawnMesh)| MeshPart {
        positions: mesh.positions,
        normals: Some(mesh.normals),
        uvs: Some(mesh.uvs),
        second_uvs: None,
        indices: Some(mesh.indices),
        material_index: Some(usize::from(material)),
    };
    let parts = drawn.into_iter().map(part).collect();
    model(parts, PLAIN.iter().map(colour).collect())
}

/// Makes the road: what the car stands on, as models that are made here, and its plain
/// picture.
fn make_road(
    course: Res<Course>,
    kits: (
        Res<Plain>,
        OptionalRes<Pavement>,
        OptionalRes<KitRunoff>,
        ResMut<Straight>,
    ),
    mut names: ResMut<AssetNames>,
    mut holds: ResMut<AssetHolds>,
    mut models: ResMut<Assets<Model>>,
    mut commands: Commands,
) {
    let (is_plain, pavement, runoff, mut straight) = kits;
    let mut made = world::made(&course);
    // Where the kits draw the straight, what is made here is not drawn.
    if let Some(runoff) = runoff.get() {
        let from = course.at(runoff.0) - course.at(road::FIRST_DRIVE);
        for mesh in made.after.values_mut() {
            leave_out_before(mesh, from as f32);
        }
    }
    // With the pavement of the kits the asphalt of the straight waits for its pictures.
    if pavement.get().is_some() {
        straight.0 = made.after.remove(&road::surface::ASPHALT);
    }
    let mut draw = |name: &str, drawn: BTreeMap<u8, DrawnMesh>| {
        let handle = holds.hold::<Model>(&mut names, name);
        models.insert_with_id(handle.id(), plain(drawn));
        commands.spawn((
            Name::new("Plain road"),
            Transform::default(),
            Mesh::asset(name),
        ));
    };
    draw("made/road-after", made.after);
    if is_plain.road {
        draw("made/road-first", made.first);
    }
    for (number, piece) in made.ground.into_iter().enumerate() {
        let part = MeshPart {
            positions: piece.positions,
            normals: None,
            uvs: None,
            second_uvs: None,
            indices: Some(piece.indices),
            material_index: None,
        };
        let name = format!("made/ground-{number}");
        let handle = holds.hold::<Model>(&mut names, &name);
        models.insert_with_id(handle.id(), model(vec![part], Vec::new()));
        let shape = ColliderShape::ModelTriMesh(ModelShape::file(name));
        commands.spawn((
            Transform::default(),
            Collider::new(shape),
            SurfaceKind(piece.kind),
        ));
    }
}

/// Takes the triangles out of a swept band that begin before a station of its road, in
/// metres. The band was swept with its picture in metres along the road.
pub fn leave_out_before(mesh: &mut DrawnMesh, station: f32) {
    let is_after = |corners: &[u32; 3]| {
        let along = corners.map(|corner| mesh.uvs[corner as usize][1]);
        along.iter().all(|along| *along >= station - 0.01)
    };
    let kept = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|corners| is_after(corners));
    mesh.indices = kept.flatten().copied().collect();
}

/// A band that was swept with its picture from 0 to 1 across and in metres along the
/// road, with the pattern of the pavement of the kits: each 10 m of road have the whole
/// picture, so a corner at the end of one repeat is there twice.
#[must_use]
pub fn tiled(mesh: &DrawnMesh) -> MeshPart {
    let mut part = MeshPart {
        positions: Vec::new(),
        normals: Some(Vec::new()),
        uvs: Some(Vec::new()),
        second_uvs: None,
        indices: Some(Vec::new()),
        material_index: Some(0),
    };
    let (mut normals, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    let mut placed = HashMap::new();
    for corners in mesh.indices.as_chunks::<3>().0 {
        let along = corners.map(|corner| mesh.uvs[corner as usize][1]);
        let repeat = ((along[0] + along[1] + along[2]) / 3.0 / REPEAT).floor();
        for corner in corners {
            let old = *corner as usize;
            let new = *placed.entry((old, repeat as i32)).or_insert_with(|| {
                let [across, along] = mesh.uvs[old];
                part.positions.push(mesh.positions[old]);
                normals.push(mesh.normals[old]);
                uvs.push([
                    ACROSS.0 + (ACROSS.1 - ACROSS.0) * across,
                    ALONG.0 + ALONG.1 * (along - repeat * REPEAT),
                ]);
                part.positions.len() as u32 - 1
            });
            indices.push(new);
        }
    }
    part.normals = Some(normals);
    part.uvs = Some(uvs);
    part.indices = Some(indices);
    part
}

/// A texture of a model of the kits for a model that is made here: with the picture
/// itself and not the name of its file, since the engine reads the picture files only of
/// the models that it reads.
fn own_picture(texture: &ModelTexture) -> ModelTexture {
    let Some(path) = &texture.path else {
        return texture.clone();
    };
    let kind = match path.extension().and_then(|kind| kind.to_str()) {
        Some("jpg" | "jpeg") => "image/jpeg",
        _ => "image/png",
    };
    match std::fs::read(path) {
        Ok(data) => ModelTexture {
            data,
            mime_type: Some(kind.to_owned()),
            path: None,
            ..texture.clone()
        },
        Err(error) => {
            log::warn!("{}: {error}: the straight is without it", path.display());
            texture.clone()
        }
    }
}

/// Draws the asphalt of the straight with the material and the pictures of the pavement
/// of the kits, when the last piece of that pavement is read.
fn lay_pavement(
    mut straight: ResMut<Straight>,
    pavement: OptionalRes<Pavement>,
    mut names: ResMut<AssetNames>,
    mut holds: ResMut<AssetHolds>,
    mut models: ResMut<Assets<Model>>,
    mut commands: Commands,
) {
    let (Some(mesh), Some(pavement)) = (&straight.0, pavement.get()) else {
        return;
    };
    let read = names.handle::<Model>(&pavement.0);
    let Some(kit) = models.get(&read) else {
        return;
    };
    let Some(material) = kit.materials.first().cloned() else {
        log::warn!("the pavement of the kits has no material: the straight is not drawn");
        straight.0 = None;
        return;
    };
    let model = Model {
        textures: kit.textures.iter().map(own_picture).collect(),
        picture_settings: kit.picture_settings.clone(),
        emissive_luminance: kit.emissive_luminance,
        ..model(vec![tiled(mesh)], vec![material])
    };
    straight.0 = None;
    let name = "made/road-after-pavement";
    let handle = holds.hold::<Model>(&mut names, name);
    models.insert_with_id(handle.id(), model);
    commands.spawn((
        Name::new("Straight with the pavement of the kits"),
        Transform::default(),
        Mesh::asset(name),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_straight_repeats_the_picture_of_the_pavement_every_10_m() {
        let course = Course::first_drive();
        let made = world::made(&course);
        let asphalt = &made.after[&road::surface::ASPHALT];
        let part = tiled(asphalt);
        let uvs = part.uvs.expect("the part has places on the picture");
        // Across, the picture goes from its left edge to its right edge.
        let across = |pick: fn(f32, f32) -> f32| uvs.iter().map(|uv| uv[0]).reduce(pick);
        assert_eq!(across(f32::min), Some(ACROSS.0));
        assert_eq!(across(f32::max), Some(ACROSS.1));
        // Along, no corner is outside the part of the picture that 10 m of pavement have:
        // from 0.005 to 0.74, with the width of one row of the sweep to spare.
        let end = ALONG.0 + ALONG.1 * (REPEAT + 1.0);
        assert!(uvs
            .iter()
            .all(|uv| uv[1] >= ALONG.0 - ALONG.1 && uv[1] <= end));
        // The 400.83 m have 41 repeats, and a row at the end of a repeat is there twice.
        let rows = asphalt.positions.len();
        assert!(part.positions.len() > rows && part.positions.len() < rows + rows / 5);
        assert_eq!(
            part.indices.map(|indices| indices.len()),
            Some(asphalt.indices.len())
        );
    }

    #[test]
    fn where_the_kits_draw_the_straight_nothing_made_here_is_drawn() {
        let course = Course::first_drive();
        let mut made = world::made(&course);
        let from = (course.at(KitRunoff::END) - course.at(road::FIRST_DRIVE)) as f32;
        // 100 m of the survey on the slope of the straight are 100.21 m of road.
        assert!((from - 100.21).abs() < 0.02, "{from}");
        for mesh in made.after.values_mut() {
            let before = mesh.indices.len();
            leave_out_before(mesh, from);
            // About a quarter of the 400.83 m is left out.
            let part = mesh.indices.len() as f32 / before as f32;
            assert!((part - 0.75).abs() < 0.01, "{part}");
            let first = mesh
                .indices
                .iter()
                .map(|corner| mesh.uvs[*corner as usize][1]);
            assert!(first
                .reduce(f32::min)
                .is_some_and(|first| first >= from - 0.01));
        }
        let runoff = |kit: &str| Piece {
            kit: kit.to_owned(),
            file: String::new(),
            place: Transform::default(),
            tint: None,
        };
        assert_eq!(
            KitRunoff::of(&[runoff("apron"), runoff("runoff")]),
            Some(KitRunoff(520.0))
        );
        assert_eq!(KitRunoff::of(&[runoff("apron")]), None);
    }

    #[test]
    fn the_last_piece_of_the_pavement_is_the_one_that_ends_at_420_m() {
        let piece = |kit: &str, file: &str| Piece {
            kit: kit.to_owned(),
            file: file.to_owned(),
            place: Transform::default(),
            tint: None,
        };
        let pieces = [
            piece("pavement", "swept/mid/pavement-380-400.glb"),
            piece("pavement", "swept/mid/pavement-400-420.glb"),
            piece("terrain", "terrain-2/mid/terrain-9.glb"),
        ];
        let last = last_pavement(&pieces);
        assert_eq!(last.as_deref(), Some("swept/mid/pavement-400-420.glb"));
        assert_eq!(last_pavement(&pieces[2..]), None);
    }
}
