//! Tests of the form of a model in a pack (REQ-ASSET-018).

use std::cell::Cell;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};

use super::*;
use crate::{build_asset_pack, AssetRoot};

/// A model with every kind of value that the form carries.
fn model(folder: &Path) -> Model {
    let part = MeshPart {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, -0.5]],
        normals: Some(vec![[0.0, 0.0, 1.0]; 3]),
        uvs: Some(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
        second_uvs: Some(vec![[0.5, 0.5], [0.75, 0.5], [0.5, 0.25]]),
        indices: Some(vec![0, 1, 2]),
        material_index: Some(1),
    };
    let bare = MeshPart {
        positions: vec![[2.0, 2.0, 2.0]; 3],
        normals: None,
        uvs: None,
        second_uvs: None,
        indices: None,
        material_index: None,
    };
    let (blended, glass) = materials();
    Model {
        nodes: nodes(),
        clips: vec![clip()],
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
        level_sizes: Vec::new(),
        emissive_luminance: 683.0,
    }
}

/// A node with a mesh, a node without one that hangs on it, and one more with a mesh.
fn nodes() -> Vec<ModelNode> {
    let shifted = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0; 4],
        [3.0; 4],
    ];
    vec![
        ModelNode {
            name: Some("lid".into()),
            ..ModelNode::of_mesh(0, shifted)
        },
        ModelNode {
            name: Some("light".into()),
            parent: Some(0),
            mesh: None,
            transform: [[0.5; 4]; 4],
            shadow: NodeShadow::Only,
        },
        ModelNode::of_mesh(1, [[2.0; 4]; 4]),
    ]
}

/// A clip that turns the lid and moves the light.
fn clip() -> ModelClip {
    let lid = ClipTrack {
        node: 0,
        rotations: vec![[0.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 0.0]],
        ..ClipTrack::default()
    };
    let light = ClipTrack {
        node: 1,
        positions: vec![[0.0; 3], [1.0, 2.0, 3.0]],
        scales: vec![[1.0; 3], [2.0; 3]],
        ..ClipTrack::default()
    };
    ModelClip {
        name: Some("open".into()),
        seconds: 0.04,
        poses: 2,
        tracks: vec![lid, light],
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
    let mut placements = [TexturePlacement::default(); 8];
    placements[TextureSlot::Transmission as usize] = TexturePlacement {
        coordinates: 1,
        offset: [0.25, -0.5],
        rotation: 0.75,
        scale: [30.0, 2.0],
    };
    placements[TextureSlot::ClearCoat as usize].scale = [4.0, 5.0];
    let glass = ModelMaterial {
        placements,
        name: Some("glass".into()),
        base_color: [0.5, 0.25, 1.0, 0.75],
        transmission: 0.9,
        transmission_texture_index: Some(1),
        clearcoat: 0.6,
        clearcoat_roughness: 0.04,
        clearcoat_texture_index: Some(0),
        alpha_mode: AlphaMode::Mask { cutoff: 0.3 },
        base_color_texture_index: Some(0),
        double_sided: true,
        skip_screen_reflections: true,
        emissive: [1.0, 0.5, 0.0],
        emissive_strength: 4.0,
        ..ModelMaterial::default()
    };
    // A thin one, too (REQ-RND-154).
    let mut placements = [TexturePlacement::default(); 8];
    placements[TextureSlot::DiffuseTransmission as usize].scale = [4.0, 0.5];
    let blended = ModelMaterial {
        alpha_mode: AlphaMode::Blend,
        diffuse_transmission: 0.4,
        diffuse_transmission_color: [0.25, 0.75, 0.125],
        diffuse_transmission_texture_index: Some(1),
        diffuse_transmission_color_texture_index: Some(0),
        placements,
        // Layers of ground, too (REQ-RND-167).
        layers: Some(GroundLayers {
            mask: 1,
            channels: [1, 0, 0, 1],
            tone: 0.75,
            set: [2.0, 1.6]
                .map(|metres| GroundLayer {
                    colour: 0,
                    detail: 1,
                    metres,
                })
                .to_vec(),
        }),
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

// REQ-RND-157, criterion 2
#[test]
fn req_rnd_157_a_pack_keeps_what_a_node_says_about_shadows() {
    for said in [NodeShadow::Casts, NodeShadow::None, NodeShadow::Only] {
        let mut model = model(&folder());
        model.nodes[0].shadow = said;
        let form = encode(&model, Some(&folder()));
        let read = decode(&form, Some(&folder())).expect("the form is read");
        let own: Vec<_> = read.nodes.iter().map(|node| node.shadow).collect();
        assert_eq!(own, [said, NodeShadow::Only, NodeShadow::Casts]);
        // The second node hangs on the first.
        let below = (false, said.casts());
        let all = [(said.is_seen(), said.casts()), below, (true, true)];
        assert_eq!(read.seen_and_casting(), all);
    }
    const { assert!(MODEL_FORM_VERSION >= 6) };
}

// REQ-RND-157, criterion 2
#[test]
fn req_rnd_157_a_pack_of_the_form_before_the_shadow_of_a_node_is_refused() {
    // How a model of form 5 starts. Its nodes have no byte for what they do about shadows,
    // so read as the form of today they would be out of step: the pack is built again.
    let mut form = b"VMDL".to_vec();
    form.extend(5_u32.to_le_bytes());
    form.extend(1.0_f32.to_le_bytes());
    form.extend([0; 16]);
    let error = decode(&form, None).expect_err("the form of before is refused");
    assert!(matches!(
        error,
        ModelError::OtherForm { found: 5, expected } if expected == MODEL_FORM_VERSION
    ));
    assert!(error.to_string().contains("build the pack again"));
}

// REQ-RND-175, criterion 5
#[test]
fn req_rnd_175_a_pack_of_the_form_before_the_choice_is_refused() {
    // How a model of form 6 starts. Its materials have no byte for the choice.
    let mut form = b"VMDL".to_vec();
    form.extend(6_u32.to_le_bytes());
    form.extend(1.0_f32.to_le_bytes());
    form.extend([0; 16]);
    let error = decode(&form, None).expect_err("the form of before is refused");
    assert!(matches!(
        error,
        ModelError::OtherForm { found: 6, expected } if expected == MODEL_FORM_VERSION
    ));
    assert!(error.to_string().contains("build the pack again"));
}

// REQ-RND-157, criterion 2
#[test]
fn req_rnd_157_a_pack_with_another_value_for_a_shadow_is_refused() {
    let mut model = model(&folder());
    model.nodes.truncate(1);
    model.nodes[0].shadow = NodeShadow::Only;
    let form = encode(&model, Some(&folder()));
    let with_none = {
        let mut other = model.clone();
        other.nodes[0].shadow = NodeShadow::None;
        encode(&other, Some(&folder()))
    };
    // The two forms differ in the one byte of the value.
    let places: Vec<usize> = (0..form.len())
        .filter(|i| form[*i] != with_none[*i])
        .collect();
    let [place] = places[..] else {
        panic!("one byte: {places:?}");
    };
    assert_eq!((form[place], with_none[place]), (2, 1));
    let mut other = form.clone();
    other[place] = 3;
    let refused = decode(&other, Some(&folder()));
    assert!(
        matches!(refused, Err(ModelError::NotTheForm(_))),
        "{refused:?}"
    );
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

// REQ-RND-154, criterion 1
#[test]
fn req_rnd_154_a_pack_of_the_form_before_light_through_is_refused() {
    // How a model of form 4 starts. Its materials end before the light through them, so
    // read as the form of today they would be out of step: the pack is built again.
    let mut form = b"VMDL".to_vec();
    form.extend(4_u32.to_le_bytes());
    form.extend(1.0_f32.to_le_bytes());
    form.extend([0; 16]);
    let error = decode(&form, None).expect_err("the form of before is refused");
    assert!(matches!(
        error,
        ModelError::OtherForm { found: 4, expected } if expected == MODEL_FORM_VERSION
    ));
    const { assert!(MODEL_FORM_VERSION >= 5) };
    assert!(error.to_string().contains("build the pack again"));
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
            clips: Vec::new(),
            meshes: Vec::new(),
            materials: Vec::new(),
            textures: Vec::new(),
            picture_settings: PictureSettings::default(),
            level_sizes: Vec::new(),
            emissive_luminance: 1.0,
        }
    }
}

/// Criterion 2: a game that is given a pack loads the model without calling the reader of the
/// source format, which counts its calls. The build step calls it once for the model.
#[test]
fn req_asset_018_a_game_with_a_pack_does_not_call_the_gltf_reader() {
    let model = br#"{"asset":{"version":"2.0"},"materials":[{"name":"oak"}]}"#.to_vec();
    let files = AssetReader::new(move |file| {
        let known = file == Path::new("game/models/table.gltf");
        known
            .then(|| model.clone())
            .ok_or(io::ErrorKind::NotFound.into())
    });
    let root = AssetRoot::new("game");
    let names = ["models/table.gltf"];
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let calls = || crate::gltf_loader::CALLS.with(Cell::get);

    build_asset_pack(&root, &files, &names, &mut pack, &mut index).expect("the pack is built");
    assert_eq!(calls(), 1, "the build step reads the model once");
    let game = AssetReader::of_pack_bytes(pack.into_inner(), &index, &root).expect("opens");
    let file = root.file_of(names[0]);
    let from_pack = read_model(&game, &file).expect("the model from the pack");
    assert_eq!(calls(), 1, "the game with a pack does not call the reader");
    let from_file = read_model(&files, &file).expect("the model from its file");
    assert_eq!(calls(), 2, "the game without a pack calls the reader");

    assert_eq!(from_pack, from_file);
}

#[test]
fn req_asset_043_a_clip_or_a_node_that_does_not_fit_the_model_is_refused() {
    let spoiled: [fn(&mut Model); 3] = [
        |model| model.clips[0].tracks[0].node = 3,
        |model| model.clips[0].poses = 3,
        |model| model.nodes[1].parent = Some(1),
    ];
    for spoil in spoiled {
        let mut model = model(&folder());
        spoil(&mut model);
        let error = decode(&encode(&model, None), None).expect_err("refused");
        assert!(matches!(error, ModelError::NotTheForm(_)), "{error}");
    }
}
