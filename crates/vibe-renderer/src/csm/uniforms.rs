//! The cascades as shaders read them.

use bytemuck::{Pod, Zeroable};

use super::cascade::CASTER_DISTANCE;
use super::{Cascade, CsmConfig, MAX_CASCADES};

/// The radius of the disc of the sun over its distance: half of 0.533 degrees.
const SUN_RADIUS: f32 = 0.00465;
/// The largest part of half the width of a map that is left to the next one for wide edges.
const WIDEST_BORDER: f32 = 0.25;

/// One cascade.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
pub struct CsmCascadeUniform {
    /// From the world to the shadow map.
    pub light_view_proj: [[f32; 4]; 4],
    /// How far from its middle the map is used, as a part of half its width.
    pub end: f32,
    /// Size of a texel, as a part of the map.
    pub texel_size: f32,
    /// Largest change of the depth per texel.
    pub max_slope: f32,
    /// Depth that a surface is moved towards the light.
    pub depth_bias: f32,
}

/// All cascades.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
pub struct CsmUniform {
    pub cascades: [CsmCascadeUniform; MAX_CASCADES],
    /// Number of cascades in use. 0 means that there are no shadows.
    pub cascade_count: u32,
    /// Width of the filter in texels (1, 3 or 5), where `edge_taps` is 0.
    pub pcf_kernel_size: u32,
    /// Whether neighbouring cascades are mixed.
    pub blend_enabled: u32,
    /// Reads for an edge as wide as the sun makes it, or 0 for the filter above. What a picture
    /// gets from [`CsmConfig::edge_taps`], no more than [`MAX_EDGE_TAPS`](super::MAX_EDGE_TAPS).
    pub edge_taps: u32,
    /// How far the reads for such an edge are turned in this frame, in turns, before each pixel
    /// adds its own. Below 0, every pixel has the same reads.
    pub edge_turn: f32,
    pub _padding: [u32; 3],
}

impl CsmUniform {
    /// No shadows.
    #[must_use]
    pub fn disabled() -> Self {
        Self::default()
    }

    /// The cascades for a picture without smoothing over time.
    #[must_use]
    pub fn new(config: &CsmConfig, cascades: &[Cascade]) -> Self {
        let mut uniform = Self {
            cascade_count: cascades.len().min(MAX_CASCADES) as u32,
            pcf_kernel_size: config.pcf_kernel_size,
            blend_enabled: u32::from(config.blend_enabled),
            edge_taps: config.edge_reads(false),
            edge_turn: -1.0,
            ..Default::default()
        };
        for (i, (target, cascade)) in uniform.cascades.iter_mut().zip(cascades).enumerate() {
            // Depths in the map are parts of its whole range.
            let depth_per_unit = cascade.view_proj.row(2).truncate().length();
            *target = CsmCascadeUniform {
                light_view_proj: cascade.view_proj.to_cols_array_2d(),
                end: end_of_map(config, cascade, i + 1 < cascades.len()),
                texel_size: 1.0 / config.cascade_resolution as f32,
                max_slope: config.max_slope * cascade.texel * depth_per_unit,
                depth_bias: config.depth_bias * depth_per_unit,
            };
        }
        uniform
    }

    /// The same for the frame `frame` of a picture with smoothing over time.
    #[must_use]
    pub(crate) fn smoothed(mut self, config: &CsmConfig, frame: u64) -> Self {
        self.edge_taps = config.edge_reads(true);
        self.edge_turn = edge_turn(frame);
        self
    }
}

/// How far the reads for the edge of a shadow are turned in a frame, in turns. The golden ratio
/// spreads the turns of any number of frames that follow each other evenly. It is taken as a
/// whole number of parts of a turn, which stays exact however many frames went before.
fn edge_turn(frame: u64) -> f32 {
    const GOLDEN: u32 = 0x9E37_79B9;
    const TURN: f32 = 4_294_967_296.0;
    (frame as u32).wrapping_mul(GOLDEN) as f32 / TURN
}

/// How far from its middle a map is used, as a part of half its width.
///
/// The square filter reads a few texels around a place. A wide edge is read as far to the side
/// as the sun could reach from where the map starts to a place as deep below the camera as the
/// map reaches. A map cannot hold what lies there beyond its border, and the next one can, so it
/// takes over before. A small map would be left with nothing, so the border has a limit. The last
/// map has no next one, and keeps as much as it has with the square.
fn end_of_map(config: &CsmConfig, cascade: &Cascade, has_next: bool) -> f32 {
    let texels = 2.0 / config.cascade_resolution as f32 * config.pcf_kernel_size as f32;
    if config.edge_taps == 0 || !has_next {
        return 1.0 - texels;
    }
    let widest = SUN_RADIUS * (CASTER_DISTANCE + 2.0 * cascade.reach) / cascade.reach;
    1.0 - texels - widest.min(WIDEST_BORDER)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn sizes_match_the_shaders() {
        assert_eq!(std::mem::size_of::<CsmCascadeUniform>(), 80);
        assert_eq!(std::mem::size_of::<CsmUniform>(), 352);
    }

    #[test]
    fn biases_are_in_the_depth_of_each_map() {
        let config = CsmConfig::high();
        let cascade = Cascade::new(Vec3::ZERO, 10.0, Vec3::Y, config.cascade_resolution);
        let uniform = CsmUniform::new(&config, &[cascade]);
        assert_eq!(uniform.cascade_count, 1);
        let depth = |y: f32| cascade.view_proj.project_point3(Vec3::Y * y).z;
        let expected = depth(0.0) - depth(config.depth_bias);
        assert!((uniform.cascades[0].depth_bias - expected).abs() < 1e-6);
    }

    /// Whatever a file or a game says, the work for a pixel has a limit.
    #[test]
    fn req_rnd_173_the_reads_for_an_edge_have_a_limit() {
        for (asked, without, with) in [
            (0, 0, 0),
            (1, 2, 1),
            (12, 24, 12),
            (32, 64, 32),
            (33, 64, 33),
            (65, 64, 64),
            (1_000_000, 64, 64),
            (u32::MAX, 64, 64),
        ] {
            let config = CsmConfig {
                edge_taps: asked,
                ..CsmConfig::high()
            };
            let uniform = CsmUniform::new(&config, &[]);
            let smoothed = uniform.smoothed(&config, 7);
            assert_eq!((uniform.edge_taps, smoothed.edge_taps), (without, with));
            assert!(uniform.edge_turn < 0.0 && smoothed.edge_turn >= 0.0);
        }
    }

    /// Criterion 6: eight frames that follow each other have eight turns with no wide gap between
    /// them, also after hours.
    #[test]
    fn req_rnd_173_the_turns_of_following_frames_are_spread_evenly() {
        for first in [0, 12, 25, 100_000, 20_000_000, u64::from(u32::MAX) - 3] {
            let mut turns: Vec<_> = (first..first + 8).map(edge_turn).collect();
            assert!(turns.iter().all(|turn| (0.0..=1.0).contains(turn)));
            turns.sort_by(f32::total_cmp);
            turns.push(turns[0] + 1.0);
            let gaps = || turns.windows(2).map(|pair| pair[1] - pair[0]);
            let (least, widest) = (gaps().fold(1.0, f32::min), gaps().fold(0.0, f32::max));
            assert!(
                least > 0.01 && widest < 0.25,
                "from frame {first}: gaps of {least} to {widest} of a turn, {turns:?}"
            );
        }
    }

    fn ends(config: &CsmConfig, reaches: &[f32]) -> Vec<f32> {
        let cascade = |&reach| Cascade::new(Vec3::ZERO, reach, Vec3::Y, config.cascade_resolution);
        let cascades: Vec<_> = reaches.iter().map(cascade).collect();
        let uniform = CsmUniform::new(config, &cascades);
        uniform.cascades[..reaches.len()]
            .iter()
            .map(|cascade| cascade.end)
            .collect()
    }

    /// A map leaves the widest edge that it is asked for to the next one.
    #[test]
    fn req_rnd_173_a_map_ends_where_its_widest_edge_still_fits() {
        let wide = CsmConfig::high();
        let square = CsmConfig {
            edge_taps: 0,
            ..wide
        };
        let all = 1.0 - 2.0 / wide.cascade_resolution as f32 * wide.pcf_kernel_size as f32;
        assert_eq!(ends(&square, &[0.4, 4.0, 40.0]), [all; 3]);
        let reaches = [0.4, 4.0, 40.0, 200.0];
        let wide = ends(&wide, &reaches);
        // 108 m above a place the sun is 0.5 m to the side.
        assert!((wide[1] - (all - 0.1256)).abs() < 1e-3, "{wide:?}");
        assert!((wide[2] - (all - 0.0209)).abs() < 1e-3, "{wide:?}");
        assert_eq!((wide[0], wide[3]), (all - WIDEST_BORDER, all));
    }
}
