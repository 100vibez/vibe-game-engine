//! The clips of a model: how its nodes move over time (REQ-ASSET-043).

/// How many poses a clip has for each second. The spacing is changed a little so that the
/// first and the last pose are those of the source file.
pub const POSES_PER_SECOND: f32 = 30.0;

/// A movement of the nodes of a model, as poses that are evenly spread over its length.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelClip {
    /// The name in the source file, if it has one.
    pub name: Option<String>,

    /// The time from the first pose to the last one.
    pub seconds: f32,

    /// The number of poses: at least 1.
    pub poses: usize,

    /// The nodes that move. Every other node stays as it is at rest.
    pub tracks: Vec<ClipTrack>,
}

/// How one node moves in a [`ModelClip`], relative to its parent.
///
/// Each list has a value for every pose, or is empty when the clip leaves that part of the
/// place as it is at rest.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClipTrack {
    /// The node, as an index into [`Model::nodes`](super::Model::nodes).
    pub node: usize,

    /// Positions.
    pub positions: Vec<[f32; 3]>,

    /// Rotations as quaternions of length 1, in the order x, y, z, w. Of the two quaternions of
    /// a rotation, each is the one nearer to that of the pose before.
    pub rotations: Vec<[f32; 4]>,

    /// Scales.
    pub scales: Vec<[f32; 3]>,
}
