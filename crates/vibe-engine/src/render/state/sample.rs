//! Where the camera samples inside each pixel in a frame, for temporal smoothing (REQ-RND-021).

use vibe_renderer::pass::PassResources;
use vibe_renderer::{apply_jitter_to_projection, get_jitter_offset, sample_place, SAMPLE_PLACES};

/// Moves `projection` to the sample place of the frame, and tells the passes which one it is. What
/// a pixel remembers about the places is wrong if the two are not the same (ADR-0186).
pub(super) fn sample_in_pixels(
    frame: u32,
    projection: &mut glam::Mat4,
    [width, height]: [f32; 2],
    passes: &mut PassResources,
) {
    let place = sample_place(frame);
    let offset = get_jitter_offset(place, SAMPLE_PLACES);
    apply_jitter_to_projection(projection, offset, width, height);
    let in_clip_space = [2.0 * offset[0] / width, 2.0 * offset[1] / height];
    passes.set_taa_jitter(in_clip_space, place);
}

#[cfg(test)]
mod tests {
    use glam::camera::rh::proj::directx::perspective;

    use super::*;

    // REQ-RND-021, criterion 9. Needs no GPU.
    #[test]
    fn req_rnd_021_the_passes_get_the_place_that_the_camera_samples() {
        let size = [1920.0, 1080.0];
        let still = perspective(1.0, size[0] / size[1], 0.1, 100.0);
        for frame in 0..4 * SAMPLE_PLACES {
            let (mut projection, mut passes) = (still, PassResources::default());
            sample_in_pixels(frame, &mut projection, size, &mut passes);
            let moved = [0, 1].map(|axis| {
                let before = still.col(2)[axis];
                (projection.col(2)[axis] - before).abs() * size[axis] / 2.0
            });
            let place = get_jitter_offset(passes.taa_frame_index, SAMPLE_PLACES);
            for axis in [0, 1] {
                let told = passes.jitter_offset[axis] * size[axis] / 2.0;
                assert!((told - place[axis]).abs() < 1e-3, "frame {frame}");
                assert!(
                    (moved[axis] - place[axis].abs()).abs() < 1e-3,
                    "frame {frame}"
                );
            }
        }
    }
}
