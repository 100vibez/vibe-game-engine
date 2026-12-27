//! The light at the foot of the pillar, path traced.

/// The light of the shaded side of the pillar as a part of that at [`super::MIDDLE`], for each
/// height of [`super::FOOT`] and each place along the side.
///
/// Made by `path_traced.py` in this folder with Blender 5 (Cycles), under an even sky of
/// 5,000 cd/m² and the sun of the test, with 8,192 samples. A run with 2,048 differs by up to 0.006.
pub const SHARES: [[f32; 13]; 5] = [
    [
        0.757, 0.748, 0.743, 0.733, 0.721, 0.702, 0.688, 0.666, 0.649, 0.626, 0.600, 0.582, 0.572,
    ],
    [
        0.770, 0.761, 0.760, 0.750, 0.733, 0.719, 0.708, 0.687, 0.673, 0.650, 0.630, 0.616, 0.618,
    ],
    [
        0.792, 0.784, 0.779, 0.768, 0.758, 0.745, 0.735, 0.721, 0.701, 0.690, 0.673, 0.669, 0.683,
    ],
    [
        0.813, 0.810, 0.806, 0.795, 0.785, 0.776, 0.765, 0.755, 0.737, 0.730, 0.717, 0.729, 0.753,
    ],
    [
        0.840, 0.830, 0.826, 0.822, 0.811, 0.804, 0.796, 0.787, 0.775, 0.771, 0.764, 0.781, 0.808,
    ],
];
