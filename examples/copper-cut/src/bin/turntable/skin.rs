//! The body of a car, taken apart into what a key changes: its paint and its lamps.
//!
//! The paint can be taken off and a plain bright metal put in its place, which has no
//! picture on it: what it mirrors is bent by the shape of the body alone, so that a bump in
//! it is one of the body. The lamps can be off.

use vibe_engine::assets::{Model, ModelMaterial};

/// A body in the parts that are shown and hidden one by one.
pub struct Parts {
    /// Everything that is neither paint nor a lamp.
    pub rest: Model,
    /// The paint as the file has it.
    pub paint: Model,
    /// The painted parts in plain bright metal.
    pub plain: Model,
    /// The lamps as the file has them, and the same without their glow.
    pub lit: Model,
    pub unlit: Model,
}

/// Takes a body apart.
pub fn parts(body: &Model) -> Parts {
    let paint = only(body, is_paint);
    let mut plain = paint.clone();
    plain.textures.clear();
    for material in &mut plain.materials {
        *material = ModelMaterial {
            name: material.name.clone(),
            base_color: [0.86, 0.86, 0.87, 1.0],
            metallic: 1.0,
            roughness: 0.05,
            double_sided: material.double_sided,
            ..ModelMaterial::default()
        };
    }
    let lit = only(body, |material| !is_paint(material) && glows(material));
    let mut unlit = lit.clone();
    for material in &mut unlit.materials {
        material.emissive_strength = 0.0;
    }
    Parts {
        rest: only(body, |material| !is_paint(material) && !glows(material)),
        paint,
        plain,
        lit,
        unlit,
    }
}

/// Whether a material is the paint of the body: a clear coat over a metal. A body can have
/// more than one, as where a new tail was put on it, and a pipe of bare copper is none.
fn is_paint(material: &ModelMaterial) -> bool {
    material.clearcoat > 0.5 && material.metallic > 0.5
}

fn glows(material: &ModelMaterial) -> bool {
    material.emissive_strength > 0.0 && material.emissive.iter().any(|part| *part > 0.0)
}

/// The parts of a model whose material is one of some, at their places, with only the
/// pictures that they have.
fn only(body: &Model, is_one: impl Fn(&ModelMaterial) -> bool) -> Model {
    let mut model = Model {
        textures: Vec::new(),
        meshes: Vec::new(),
        ..body.clone()
    };
    let taken = |index: Option<usize>| {
        let material = index.and_then(|index| body.materials.get(index));
        // A part without a material has the plain one of the format.
        material.map_or_else(|| is_one(&ModelMaterial::default()), &is_one)
    };
    let mut new_places = vec![None; body.meshes.len()];
    for (mesh, new_place) in body.meshes.iter().zip(&mut new_places) {
        let mut mesh = mesh.clone();
        mesh.parts.retain(|part| taken(part.material_index));
        if !mesh.parts.is_empty() {
            *new_place = Some(model.meshes.len());
            model.meshes.push(mesh);
        }
    }
    for node in &mut model.nodes {
        node.mesh = node.mesh.and_then(|mesh| new_places.get(mesh).copied()?);
    }
    let mut pictures = vec![None; body.textures.len()];
    for material in &mut model.materials {
        let is_taken = is_one(material);
        for index in pictures_of(material) {
            let Some(old) = index.take().filter(|_| is_taken) else {
                continue;
            };
            let (Some(picture), Some(new)) = (body.textures.get(old), pictures.get_mut(old)) else {
                continue;
            };
            *index = Some(*new.get_or_insert_with(|| {
                model.textures.push(picture.clone());
                model.textures.len() - 1
            }));
        }
    }
    model
}

/// Everything in a material that names a picture.
fn pictures_of(material: &mut ModelMaterial) -> [&mut Option<usize>; 9] {
    [
        &mut material.base_color_texture_index,
        &mut material.metallic_roughness_texture_index,
        &mut material.normal_texture_index,
        &mut material.occlusion_texture_index,
        &mut material.emissive_texture_index,
        &mut material.transmission_texture_index,
        &mut material.clearcoat_texture_index,
        &mut material.diffuse_transmission_texture_index,
        &mut material.diffuse_transmission_color_texture_index,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_engine::assets::{MeshInModel, MeshPart, ModelNode, ModelTexture};
    use vibe_engine::prelude::*;

    /// A picture that is told from the others by what is in it.
    fn picture(is: u8) -> ModelTexture {
        ModelTexture {
            name: None,
            data: vec![is],
            mime_type: None,
            path: None,
            image_index: 0,
        }
    }

    /// A body of two meshes: a shell of paint and black, and a lamp.
    fn body() -> Model {
        let named = |name: &str, picture: Option<usize>| ModelMaterial {
            name: Some(name.to_owned()),
            base_color_texture_index: picture,
            ..ModelMaterial::default()
        };
        let lamp = ModelMaterial {
            emissive: [1.0; 3],
            emissive_strength: 8000.0,
            emissive_texture_index: Some(1),
            ..named("lamp_red", None)
        };
        let part = |material: usize, triangles: usize| MeshPart {
            positions: vec![[material as f32, 0.0, 0.0]; 3 * triangles],
            material_index: Some(material),
            ..MeshPart::default()
        };
        let mesh = |parts| MeshInModel { name: None, parts };
        let place = Mat4::IDENTITY.to_cols_array_2d();
        Model {
            nodes: vec![ModelNode::of_mesh(0, place), ModelNode::of_mesh(1, place)],
            meshes: vec![mesh(vec![part(0, 2), part(1, 5)]), mesh(vec![part(2, 1)])],
            materials: vec![
                ModelMaterial {
                    metallic: 0.0,
                    clearcoat: 1.0,
                    ..named("lamp_housing", Some(0))
                },
                ModelMaterial {
                    clearcoat: 1.0,
                    ..named("copper_new", Some(2))
                },
                lamp,
            ],
            textures: [1, 2, 3].map(picture).to_vec(),
            ..Model::default()
        }
    }

    /// The triangles of a model that its nodes show.
    fn shown(model: &Model) -> usize {
        let meshes = model.nodes.iter().filter_map(|node| node.mesh);
        let parts = meshes.flat_map(|mesh| &model.meshes[mesh].parts);
        parts.map(|part| part.positions.len() / 3).sum()
    }

    #[test]
    fn the_parts_together_are_the_whole_body() {
        let parts = parts(&body());
        assert_eq!(shown(&parts.rest), 2);
        assert_eq!(shown(&parts.paint), 5);
        assert_eq!(shown(&parts.plain), 5);
        assert_eq!(shown(&parts.lit), 1);
        assert_eq!(shown(&parts.unlit), 1);
    }

    #[test]
    fn each_part_keeps_its_own_pictures_and_no_other() {
        let parts = parts(&body());
        assert_eq!(parts.paint.textures, vec![body().textures[2].clone()]);
        let paint = &parts.paint.materials[1];
        assert_eq!(paint.base_color_texture_index, Some(0));
        assert_eq!(parts.lit.textures, vec![body().textures[1].clone()]);
        assert_eq!(parts.lit.materials[2].emissive_texture_index, Some(0));
        assert!(parts.plain.textures.is_empty());
    }

    #[test]
    fn the_plain_metal_has_no_picture_and_the_lamps_go_off() {
        let parts = parts(&body());
        let plain = &parts.plain.materials[1];
        assert_eq!(
            (plain.metallic, plain.normal_texture_index),
            (1.0, None),
            "nothing but the shape bends what it mirrors"
        );
        assert!(parts.lit.materials.iter().any(glows));
        assert!(!parts.unlit.materials.iter().any(glows));
    }
}
