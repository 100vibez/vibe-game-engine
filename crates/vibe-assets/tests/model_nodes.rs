//! The nodes and the clips of a model file (REQ-ASSET-043).

use std::f32::consts::FRAC_1_SQRT_2;
use std::io::Cursor;
use std::path::Path;

use glam::{Quat, Vec3};
use serde_json::{json, Value};
use vibe_assets::{
    build_asset_pack, read_model, AssetReader, AssetRoot, GltfLoader, Model, ModelClip, ModelError,
    NodeShadow, PlacedMesh,
};

/// A file whose animations read their numbers from one buffer.
#[derive(Default)]
struct File {
    numbers: Vec<f32>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl File {
    /// Adds values of `size` numbers and gives the index of their accessor.
    fn values(&mut self, size: usize, values: &[f32]) -> usize {
        let kind = ["", "SCALAR", "", "VEC3", "VEC4"][size];
        self.views.push(json!({
            "buffer": 0, "byteOffset": self.numbers.len() * 4, "byteLength": values.len() * 4
        }));
        let mut accessor = json!({
            "bufferView": self.views.len() - 1, "componentType": 5126,
            "count": values.len() / size, "type": kind
        });
        if size == 3 {
            accessor["min"] = json!([-9.0, -9.0, -9.0]);
            accessor["max"] = json!([9.0, 9.0, 9.0]);
        }
        self.accessors.push(accessor);
        self.numbers.extend(values);
        self.accessors.len() - 1
    }

    /// An animation with a channel for each node, what of it moves, how, its times and values.
    fn animation(&mut self, name: &str, channels: &[Channel]) -> Value {
        let mut samplers = Vec::new();
        let mut targets = Vec::new();
        for (node, path, how, times, values) in channels {
            let size = match *path {
                "rotation" => 4,
                "weights" => 1,
                _ => 3,
            };
            let input = self.values(1, times);
            let output = self.values(size, values);
            targets.push(json!({
                "sampler": samplers.len(), "target": { "node": node, "path": path }
            }));
            samplers.push(json!({ "input": input, "output": output, "interpolation": how }));
        }
        json!({ "name": name, "samplers": samplers, "channels": targets })
    }

    /// Writes the figure with `animations` into `folder` as `figure.gltf`.
    ///
    /// A body one metre up carries an arm, which carries an empty node for the hand. The last
    /// node is in no scene.
    fn write(mut self, folder: &Path, animations: &[Value]) {
        let corners = self.values(3, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        let mesh = json!({ "primitives": [{ "attributes": { "POSITION": corners } }] });
        let bytes: Vec<u8> = self.numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
        let mut file = json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [2] }],
            "nodes": [
                { "name": "hand", "translation": [0.0, -0.5, 0.0] },
                { "name": "arm", "mesh": 1, "translation": [0.25, 0.5, 0.0],
                  "rotation": [0.0, 0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2], "children": [0] },
                { "name": "body", "mesh": 0, "translation": [0.0, 1.0, 0.0], "children": [1] },
                { "name": "elsewhere", "mesh": 0 }
            ],
            "meshes": [mesh, mesh],
            "buffers": [{ "uri": "figure.bin", "byteLength": bytes.len() }],
            "bufferViews": self.views,
            "accessors": self.accessors
        });
        if !animations.is_empty() {
            file["animations"] = json!(animations);
        }
        std::fs::write(folder.join("figure.bin"), bytes).expect("written");
        std::fs::write(folder.join("figure.gltf"), file.to_string()).expect("written");
    }
}

type Channel<'a> = (usize, &'a str, &'a str, &'a [f32], &'a [f32]);

const HAND: usize = 0;
const ARM: usize = 1;
const BODY: usize = 2;
const ELSEWHERE: usize = 3;

fn read(channels: &[Channel]) -> Result<Model, ModelError> {
    let folder = tempfile::tempdir().expect("a folder");
    let mut file = File::default();
    let animation = file.animation("wave", channels);
    file.write(folder.path(), &[animation]);
    GltfLoader::load_from_file(folder.path().join("figure.gltf"))
}

fn clip(channels: &[Channel]) -> ModelClip {
    let mut model = read(channels).expect("the file is read");
    assert_eq!(model.clips.len(), 1);
    model.clips.remove(0)
}

#[test]
fn req_asset_043_a_model_keeps_its_nodes_with_names_and_parents() {
    let model = read(&[]).expect("the file is read");
    let names: Vec<_> = model.nodes.iter().map(|n| n.name.as_deref()).collect();
    assert_eq!(names, [Some("body"), Some("arm"), Some("hand")]);
    let parents: Vec<_> = model.nodes.iter().map(|n| n.parent).collect();
    assert_eq!(parents, [None, Some(0), Some(1)]);
    let meshes: Vec<_> = model.nodes.iter().map(|n| n.mesh).collect();
    assert_eq!(meshes, [Some(0), Some(1), None]);
    assert_eq!(model.node("hand"), Some(2));
    assert_eq!(model.node("elsewhere"), None);
}

#[test]
fn req_asset_043_an_empty_node_has_its_place_in_the_model() {
    let model = read(&[]).expect("the file is read");
    let hand = model.node("hand").expect("a hand");
    let place = model.places_at_rest()[hand].transform_point3(Vec3::ZERO);
    // The arm is turned by a quarter to the left, so what hangs down from it points right.
    assert!(place.distance(Vec3::new(0.75, 1.5, 0.0)) < 1e-6, "{place}");
}

#[test]
fn req_asset_043_the_meshes_stand_where_their_nodes_are() {
    let model = read(&[]).expect("the file is read");
    let places = model.places_at_rest();
    let expected = [0, 1].map(|index| PlacedMesh {
        mesh_index: index,
        transform: places[index].to_cols_array_2d(),
        seen: true,
        cast_shadows: true,
    });
    assert_eq!(model.placed_meshes(), expected);
}

#[test]
fn req_asset_043_a_clip_has_thirty_poses_a_second_from_its_first_to_its_last_key() {
    let times = [0.0, 0.7];
    let clip = clip(&[(
        BODY,
        "translation",
        "LINEAR",
        &times,
        &[0.0, 1.0, 0.0, 0.7, 1.0, 0.0],
    )]);
    assert_eq!(clip.name.as_deref(), Some("wave"));
    assert_eq!((clip.seconds, clip.poses), (0.7, 22));
    let track = &clip.tracks[0];
    assert_eq!(track.node, 0);
    assert!(track.rotations.is_empty() && track.scales.is_empty());
    assert_eq!(track.positions[0], [0.0, 1.0, 0.0]);
    assert_eq!(track.positions[21], [0.7, 1.0, 0.0]);
    for (pose, position) in track.positions.iter().enumerate() {
        let expected = pose as f32 / 30.0;
        assert!(
            (position[0] - expected).abs() < 1e-6,
            "{pose}: {position:?}"
        );
    }
}

#[test]
fn req_asset_043_a_rotation_goes_the_short_way_and_never_jumps_to_its_opposite() {
    let quarter = [0.0, 0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2];
    // The second key is the same quarter turn, written as its opposite and longer than 1.
    let opposite = quarter.map(|v| -2.0 * v);
    let values = [&[0.0, 0.0, 0.0, 1.0][..], &opposite, &quarter].concat();
    let clip = clip(&[(ARM, "rotation", "LINEAR", &[0.0, 1.0, 2.0], &values)]);
    let track = &clip.tracks[0];
    assert_eq!((track.node, clip.poses), (1, 61));
    let rotations: Vec<_> = track
        .rotations
        .iter()
        .map(|r| Quat::from_array(*r))
        .collect();
    assert!(rotations.iter().all(|r| r.is_normalized()));
    assert!(rotations.windows(2).all(|pair| pair[0].dot(pair[1]) > 0.99));
    let half = rotations[15].to_axis_angle();
    assert!((half.1 - 45.0_f32.to_radians()).abs() < 1e-4, "{half:?}");
    assert!(rotations[60].angle_between(Quat::from_array(quarter)) < 1e-3);
}

#[test]
fn req_asset_043_a_step_comes_in_the_pose_of_its_key() {
    let values = [1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 3.0, 3.0, 3.0];
    let clip = clip(&[(HAND, "scale", "STEP", &[0.0, 0.1, 0.2], &values)]);
    let sizes: Vec<_> = clip.tracks[0].scales.iter().map(|s| s[0]).collect();
    assert_eq!(sizes, [1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 3.0]);
}

#[test]
fn req_asset_043_a_curve_follows_the_slopes_of_its_keys() {
    // x = t³ has the slopes 0 at 0 s and 12 at 2 s, and the curve is exact for it.
    let zero = [0.0; 3];
    let values = [zero, zero, zero, [12.0, 0.0, 0.0], [8.0, 0.0, 0.0], zero].concat();
    let clip = clip(&[(BODY, "translation", "CUBICSPLINE", &[0.0, 2.0], &values)]);
    for (pose, position) in clip.tracks[0].positions.iter().enumerate() {
        let expected = (pose as f32 / 30.0).powi(3);
        assert!(
            (position[0] - expected).abs() < 1e-4,
            "{pose}: {position:?}"
        );
    }
}

#[test]
fn req_asset_043_a_shorter_channel_holds_its_last_value_and_nodes_outside_are_left_out() {
    let short = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let clip = clip(&[
        (HAND, "translation", "LINEAR", &[0.1, 0.2], &short),
        (BODY, "translation", "LINEAR", &[0.0, 1.0], &short),
        (ELSEWHERE, "translation", "LINEAR", &[0.0, 9.0], &short),
    ]);
    assert_eq!((clip.seconds, clip.tracks.len()), (1.0, 2));
    let hand = &clip.tracks[1].positions;
    assert_eq!((hand[0], hand[30]), ([0.0; 3], [1.0, 0.0, 0.0]));
}

#[test]
fn req_asset_043_an_animation_that_cannot_be_right_is_refused_by_name() {
    let still = [0.0; 6];
    let cases: [(&[f32], &[f32], &str); 4] = [
        (&[0.0, 1.0, 2.0], &still, "has 2 values for 3 times"),
        (&[1.0, 0.5], &still, "do not rise"),
        (&[0.0, 1.0], &[f32::NAN; 6], "not a number"),
        (&[0.0, 1e9], &still, "the longest is"),
    ];
    for (times, values, fault) in cases {
        let error = read(&[(BODY, "translation", "LINEAR", times, values)]);
        let error = error.expect_err("refused").to_string();
        assert!(error.contains("`wave`") && error.contains(fault), "{error}");
    }
}

#[test]
fn req_asset_043_the_pack_holds_the_same_nodes_and_clips() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut file = File::default();
    let values = [0.0, 1.0, 0.0, 0.7, 1.0, 0.0];
    let turn = [0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0];
    let animations = [
        file.animation(
            "walk",
            &[(BODY, "translation", "LINEAR", &[0.0, 1.0], &values)],
        ),
        file.animation("wave", &[(ARM, "rotation", "LINEAR", &[0.0, 0.5], &turn)]),
        file.animation(
            "smile",
            &[(ARM, "weights", "LINEAR", &[0.0, 0.5], &[0.0, 1.0])],
        ),
    ];
    file.write(folder.path(), &animations);
    let source = GltfLoader::load_from_file(folder.path().join("figure.gltf")).expect("read");
    assert_eq!(source.clips.len(), 3);
    assert_eq!(source.clips[2].tracks, []);
    let (packed, left_out) = through_a_pack(folder.path());
    assert_eq!(packed.nodes, source.nodes);
    assert_eq!(packed.clips, source.clips);
    assert_eq!(left_out, ["animation channels of morph targets: 1"]);
}

/// The figure in `folder` as a game reads it from a pack, and what the build left out of it.
fn through_a_pack(folder: &Path) -> (Model, Vec<String>) {
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let root = AssetRoot::new(folder);
    let files = AssetReader::default();
    let report = build_asset_pack(&root, &files, &["figure.gltf"], &mut pack, &mut index);
    let left_out = report.expect("the pack is built").left_out;
    let game = AssetReader::of_pack_bytes(pack.into_inner(), &index, &root).expect("it opens");
    let model = read_model(&game, folder.join("figure.gltf")).expect("the model is read");
    let what = left_out.into_iter().flat_map(|left| left.what).collect();
    (model, what)
}

// REQ-RND-157, criterion 2
#[test]
fn req_rnd_157_a_node_says_what_it_does_about_shadows() {
    let read = |extras: &[(usize, Value)]| {
        let folder = tempfile::tempdir().expect("a folder");
        File::default().write(folder.path(), &[]);
        let path = folder.path().join("figure.gltf");
        let text = std::fs::read_to_string(&path).expect("the file");
        let mut file: Value = serde_json::from_str(&text).expect("the file is JSON");
        for (node, extras) in extras {
            file["nodes"][*node]["extras"] = extras.clone();
        }
        std::fs::write(&path, file.to_string()).expect("written");
        GltfLoader::load_from_file(&path).expect("the file is read")
    };
    let says = |model: &Model| -> Vec<_> { model.nodes.iter().map(|node| node.shadow).collect() };
    let meshes = |model: &Model| -> Vec<_> {
        let placed = model.placed_meshes();
        placed.iter().map(|m| (m.seen, m.cast_shadows)).collect()
    };
    let (casts, none, only) = (NodeShadow::Casts, NodeShadow::None, NodeShadow::Only);
    let (both, unseen, free, neither) =
        ((true, true), (false, true), (true, false), (false, false));
    // The body carries the arm, and the arm the hand. The body and the arm have a mesh.
    let model = read(&[(ARM, json!({ "shadow": "none", "weight": 2 }))]);
    assert_eq!(says(&model), [casts, none, casts]);
    assert_eq!(model.seen_and_casting(), [both, free, free]);
    assert_eq!(meshes(&model), [both, free]);
    let model = read(&[(ARM, json!({ "shadow": "only" }))]);
    assert_eq!(says(&model), [casts, only, casts]);
    assert_eq!(model.seen_and_casting(), [both, unseen, unseen]);
    assert_eq!(meshes(&model), [both, unseen]);
    // What is not to be seen and, below it, not to cast is neither.
    let model = read(&[
        (BODY, json!({ "shadow": "only" })),
        (ARM, json!({ "shadow": "none" })),
    ]);
    assert_eq!(says(&model), [only, none, casts]);
    assert_eq!(model.seen_and_casting(), [unseen, neither, neither]);
    assert_eq!(meshes(&model), [unseen, neither]);
    // Anything else casts and is seen.
    let others = [
        json!({ "shadow": "casts" }),
        json!({ "shadow": "sun" }),
        json!({ "shadow": false }),
        json!({ "weight": 2 }),
        json!("a text"),
    ];
    for other in others {
        let model = read(&[(ARM, other.clone())]);
        assert_eq!(says(&model), [casts; 3], "{other}");
    }
}
