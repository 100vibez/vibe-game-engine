//! Reading the animations of a glTF file as clips with evenly spread poses (REQ-ASSET-043).

mod keys;

use std::collections::BTreeMap;

use glam::Quat;
use gltf::animation::util::ReadOutputs;

use super::nodes::Nodes;
use crate::model::{ClipTrack, ModelClip, ModelError, POSES_PER_SECOND};
use keys::Keys;

/// The longest clip that is read, in seconds. A longer one is taken for a fault of the file.
const LONGEST: f32 = 3600.0;

/// The clips of `document` for the nodes that were read.
pub(super) fn of(
    document: &gltf::Document,
    buffers: &[gltf::buffer::Data],
    nodes: &Nodes,
) -> Result<Vec<ModelClip>, ModelError> {
    let read = |animation: gltf::Animation| {
        clip(&animation, buffers, nodes).map_err(|fault| {
            let name = animation.name().map_or_else(
                || format!("number {}", animation.index()),
                |name| format!("`{name}`"),
            );
            ModelError::ParseError(format!("the animation {name} {fault}"))
        })
    };
    document.animations().map(read).collect()
}

/// The movement of one node as the file has it.
#[derive(Default)]
struct Moved {
    positions: Option<Keys<3>>,
    rotations: Option<Keys<4>>,
    scales: Option<Keys<3>>,
}

fn clip(
    animation: &gltf::Animation,
    buffers: &[gltf::buffer::Data],
    nodes: &Nodes,
) -> Result<ModelClip, String> {
    let mut moved: BTreeMap<usize, Moved> = BTreeMap::new();
    let mut seconds = 0.0_f32;
    for channel in animation.channels() {
        let Some(&node) = nodes.place_of.get(&channel.target().node().index()) else {
            continue;
        };
        let how = channel.sampler().interpolation();
        let reader = channel.reader(|buffer| buffers.get(buffer.index()).map(|d| &d.0[..]));
        let times: Vec<f32> = reader.read_inputs().ok_or("has no times")?.collect();
        let last = times.last().copied().unwrap_or(0.0);
        let moved = moved.entry(node).or_default();
        match reader.read_outputs().ok_or("has no values")? {
            ReadOutputs::Translations(values) => {
                moved.positions = Some(Keys::new(times, values.collect(), how)?);
            }
            ReadOutputs::Rotations(values) => {
                moved.rotations = Some(Keys::new(times, values.into_f32().collect(), how)?);
            }
            ReadOutputs::Scales(values) => {
                moved.scales = Some(Keys::new(times, values.collect(), how)?);
            }
            ReadOutputs::MorphTargetWeights(_) => continue,
        }
        seconds = seconds.max(last);
    }
    if seconds > LONGEST {
        return Err(format!("takes {seconds} s, and the longest is {LONGEST} s"));
    }
    let times = pose_times(seconds);
    let tracks = moved.into_iter().map(|(node, moved)| ClipTrack {
        node,
        positions: moved.positions.map_or_else(Vec::new, |k| k.at_all(&times)),
        rotations: moved
            .rotations
            .map_or_else(Vec::new, |k| rotations(&k, &times)),
        scales: moved.scales.map_or_else(Vec::new, |k| k.at_all(&times)),
    });
    Ok(ModelClip {
        name: animation.name().map(String::from),
        seconds,
        poses: times.len(),
        // A node whose shape changes and which does not move has no track.
        tracks: tracks.filter(|track| !is_still(track)).collect(),
    })
}

fn is_still(track: &ClipTrack) -> bool {
    track.positions.is_empty() && track.rotations.is_empty() && track.scales.is_empty()
}

/// The times of the poses of a clip that takes `seconds`: its start and its end are among them.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn pose_times(seconds: f32) -> Vec<f32> {
    if seconds <= 0.0 {
        return vec![0.0];
    }
    let steps = (seconds * POSES_PER_SECOND).round().max(1.0) as usize;
    (0..=steps)
        .map(|step| seconds * (step as f32 / steps as f32))
        .collect()
}

/// The rotations at `times`, of length 1, each on the side of the one before.
fn rotations(keys: &Keys<4>, times: &[f32]) -> Vec<[f32; 4]> {
    let mut before = None;
    let mut side = |rotation: Quat| {
        let near = before.is_none_or(|before: Quat| before.dot(rotation) >= 0.0);
        let rotation = if near { rotation } else { -rotation };
        before = Some(rotation);
        rotation.to_array()
    };
    let shortest = |a: [f32; 4], b: [f32; 4], part: f32| {
        let (a, b) = (normal(a), normal(b));
        a.slerp(b, part).to_array()
    };
    times
        .iter()
        .map(|&time| side(normal(keys.at(time, shortest))))
        .collect()
}

/// The rotation of a quaternion of any length. One without a length turns nothing.
fn normal(value: [f32; 4]) -> Quat {
    let length = glam::Vec4::from_array(value).normalize_or(glam::Vec4::W);
    Quat::from_vec4(length)
}
