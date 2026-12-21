//! Tests of the form of a model in a pack (REQ-ASSET-018).

use std::path::{Path, PathBuf};

use super::*;

/// A model with every kind of value that the form carries.
fn model(folder: &Path) -> Model {
    let part = MeshPart {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, -0.5]],
        normals: Some(vec![[0.0, 0.0, 1.0]; 3]),
        uvs: Some(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
        indices: Some(vec![0, 1, 2]),
        material_index: Some(1),
    };
    let bare = MeshPart {
        positions: vec![[2.0, 2.0, 2.0]; 3],
        normals: None,
        uvs: None,
        indices: None,
        material_index: None,
    };
    let (blended, glass) = materials();
    Model {
        nodes: vec![
            ModelNode {
                mesh_index: 0,
                transform: [
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0; 4],
                    [3.0; 4],
                ],
            },
            ModelNode {
                mesh_index: 1,
                transform: [[2.0; 4]; 4],
            },
        ],
        meshes: vec![
            MeshInModel {
                name: Some("table".into()),
                parts: vec![part, bare.clone()],
            },
            MeshInModel {
                name: None,
                parts: vec![bare],
            },
        ],
        materials: vec![blended, glass],
        textures: textures(folder),
        picture_settings: PictureSettings::default(),
        emissive_luminance: 683.0,
    }
}

/// A picture inside the model, and a picture in a file of its own in `folder`.
fn textures(folder: &Path) -> Vec<ModelTexture> {
    vec![
        ModelTexture {
            name: Some("inside".into()),
            data: vec![1, 2, 3],
            mime_type: Some("image/png".into()),
            path: None,
            image_index: 0,
        },
        ModelTexture {
            name: None,
            data: Vec::new(),
            mime_type: None,
            path: Some(folder.join("pictures/wood one.png")),
            image_index: 1,
        },
    ]
}

/// A material with every kind of value, and one that is blended.
fn materials() -> (ModelMaterial, ModelMaterial) {
    let glass = ModelMaterial {
        name: Some("glass".into()),
        base_color: [0.5, 0.25, 1.0, 0.75],
        transmission: 0.9,
        transmission_texture_index: Some(1),
        alpha_mode: AlphaMode::Mask { cutoff: 0.3 },
        base_color_texture_index: Some(0),
        double_sided: true,
        emissive: [1.0, 0.5, 0.0],
        emissive_strength: 4.0,
        ..ModelMaterial::default()
    };
    let blended = ModelMaterial {
        alpha_mode: AlphaMode::Blend,
        ..ModelMaterial::default()
    };
    (blended, glass)
}

fn folder() -> PathBuf {
    PathBuf::from("assets/models")
}

#[test]
fn req_asset_018_a_model_goes_through_the_form_unchanged() {
    let model = model(&folder());
    let form = encode(&model, Some(&folder()));
    let read = decode(&form, Some(&folder())).expect("the form is read");
    assert_eq!(read, model);
}

#[test]
fn req_asset_018_the_name_of_a_picture_is_kept_relative_to_the_model() {
    let form = encode(&model(&folder()), Some(&folder()));
    let elsewhere = Path::new("game/models");
    let read = decode(&form, Some(elsewhere)).expect("the form is read");
    let path = read.textures[1].path.as_deref();
    assert_eq!(
        path,
        Some(elsewhere.join("pictures/wood one.png").as_path())
    );
}

#[test]
fn req_asset_018_the_same_model_gives_the_same_bytes() {
    let one = encode(&model(&folder()), Some(&folder()));
    let two = encode(&model(&folder()), Some(&folder()));
    assert_eq!(one, two);
}

#[test]
fn req_asset_018_a_form_of_another_version_is_refused() {
    let mut form = encode(&model(&folder()), Some(&folder()));
    form[4..8].copy_from_slice(&(MODEL_FORM_VERSION + 1).to_le_bytes());
    let error = decode(&form, None).expect_err("another version is refused");
    assert!(matches!(
        error,
        ModelError::OtherForm { found, expected }
            if found == MODEL_FORM_VERSION + 1 && expected == MODEL_FORM_VERSION
    ));
    assert!(
        error.to_string().contains("build the pack again"),
        "{error}"
    );
}

#[test]
fn req_asset_018_bytes_that_are_not_the_form_are_refused() {
    let form = encode(&model(&folder()), Some(&folder()));
    let refused = |bytes: &[u8]| matches!(decode(bytes, None), Err(ModelError::NotTheForm(_)));
    assert!(refused(b"{\"asset\":{\"version\":\"2.0\"}}"));
    assert!(refused(b"glTF\x02\0\0\0"));
    for cut in [3, 8, 40, form.len() / 2, form.len() - 1] {
        assert!(refused(&form[..cut]), "the form cut at {cut} is refused");
    }
    let mut longer = form.clone();
    longer.push(0);
    assert!(refused(&longer));
}

#[test]
fn req_asset_018_a_count_larger_than_the_bytes_is_refused_before_anything_is_made() {
    let mut form = encode(&Model::empty(), None);
    // The count of the nodes follows the magic, the version and the luminance.
    form[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        decode(&form, None),
        Err(ModelError::NotTheForm(_))
    ));
}

impl Model {
    fn empty() -> Self {
        Self {
            nodes: Vec::new(),
            meshes: Vec::new(),
            materials: Vec::new(),
            textures: Vec::new(),
            picture_settings: PictureSettings::default(),
            emissive_luminance: 1.0,
        }
    }
}
