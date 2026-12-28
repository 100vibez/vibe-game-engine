//! What the layers of changed light become when they are added to others, on the GPU.

use super::super::mix_tests::read_back;
use super::*;
use crate::gi::transition::ProbeGrids;
use crate::pass::KeptBindGroups;
use crate::timing::TimedEncoder;

const PROBES: u32 = 64;
/// Numbers of a pixel in the memory of the light at rest, and in that of the layers.
const AT_REST: usize = 4;
const IN_LAYER: usize = 5;
const PIXELS: usize = 64 * PROBES as usize;
const ROUNDS: f32 = 140.0;

/// The memories after a frame that takes `steps`: the light at rest of every probe was 1, layer 1
/// has the light `one`, and layer 2 has `two`.
struct After {
    rest: Vec<f32>,
    layers: Vec<f32>,
    states: Vec<f32>,
}

impl After {
    fn rest(&self, pixel: usize) -> f32 {
        self.rest[pixel * AT_REST]
    }

    fn layer(&self, layer: usize, pixel: usize) -> f32 {
        self.layers[(layer * PIXELS + pixel) * IN_LAYER]
    }

    /// How often a probe was measured, and what it keeps about it.
    fn samples(&self, probe: usize) -> (f32, u32) {
        let known = (3 * PROBES as usize + probe) * 8 + 7;
        (self.states[probe * 8 + 3], self.states[known].to_bits())
    }
}

/// `None` without a GPU.
fn after(steps: &[[u32; 4]], [one, two]: [f32; 2]) -> Option<After> {
    let context = crate::pass::test_context()?;
    let (device, queue) = (&context.device, &context.queue);
    let resources = ProbeResources::new(device, PROBES);
    let rest = vec![[1.0_f32, 1.0, 1.0, 0.0]; PIXELS];
    queue.upload_buffer(&resources.light_memory, 0, bytemuck::cast_slice(&rest));
    let mut layers = vec![[0.0_f32; IN_LAYER]; PIXELS * crate::gi::layers::LAYERS];
    layers[PIXELS..2 * PIXELS].fill([one, one, one, 0.0, 0.0]);
    layers[2 * PIXELS..3 * PIXELS].fill([two, two, two, 0.0, 0.0]);
    queue.upload_buffer(&resources.layer_memory, 0, bytemuck::cast_slice(&layers));
    let states = vec![[0.0, 0.0, 0.0, ROUNDS, 0.0, 0.0, 0.0, 0.0]; PROBES as usize];
    queue.upload_buffer(&resources.states, 0, bytemuck::cast_slice(&states));
    let mut grids = ProbeGrids::none();
    (grids.old_states, grids.rounds, grids.arrived) = (PROBES, ROUNDS, 64.0);
    grids.steps[..steps.len()].copy_from_slice(steps);
    queue.upload_buffer(&resources.grid, 0, bytemuck::bytes_of(&grids));
    let changes = Changes::new(device);
    let mut groups = KeptBindGroups::new(device);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor::default());
    changes.merge(&mut groups, &mut pass, &resources);
    drop(pass);
    let next = || device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    Some(After {
        rest: read_back(device, queue, encoder, &resources.light_memory),
        layers: read_back(device, queue, next(), &resources.layer_memory),
        states: read_back(device, queue, next(), &resources.states),
    })
}

// REQ-RND-143, criterion 3: the picture shows the light at rest and all layers together, so what
// is added to another may lose nothing.
#[test]
fn req_rnd_143_layers_that_are_added_to_others_leave_the_sum_as_it_was() {
    let steps = [[1, 1, 0, 0], [1, 2, 3, 0], [2, 0, 0, 0]];
    let Some(after) = after(&steps, [0.25, -0.5]) else {
        return;
    };
    for pixel in 0..PIXELS {
        assert_eq!(after.rest(pixel), 1.25, "pixel {pixel}");
        assert_eq!(after.layer(3, pixel), -0.5, "pixel {pixel}");
        let empty = [0, 1, 2, 4].map(|layer| after.layer(layer, pixel));
        assert_eq!(empty, [0.0; 4], "pixel {pixel}");
    }
}

// The probes that changed noticeably measure their light once more when all layers are in it, and
// those that lost nearly all of it at once.
#[test]
fn only_probes_whose_light_changed_noticeably_measure_it_again() {
    let due = 1 << 31;
    let fold = [2, 1, 0, 0];
    let cases = [
        (0.05, vec![fold], (ROUNDS, 0)),
        (0.5, vec![fold], (ROUNDS, due)),
        (0.5, vec![fold, [4, 0, 0, 0]], (64.0, 64)),
        (-0.99, vec![fold], (4.0, 4)),
    ];
    for (change, steps, expected) in cases {
        let Some(after) = after(&steps, [change, 0.0]) else {
            return;
        };
        for probe in 0..PROBES as usize {
            assert_eq!(after.samples(probe), expected, "{change} at probe {probe}");
        }
    }
}
