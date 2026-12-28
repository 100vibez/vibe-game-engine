//! Which probes the GPU lists for a frame.

use super::super::mix_tests::read_back;
use super::super::storage;
use super::*;
use crate::gi::transition::ProbeGrids;
use crate::gi::ProbeGridUniform;
use crate::timing::TimedEncoder;
use crate::work::CountedQueue;

const ROUNDS: u32 = 140;
const PROBES: u32 = 16 * 16 * 16;

/// The bytes of a probe of the grid that was measured `samples` times in scene 1.
fn state(index: u32, samples: u32) -> [u32; 8] {
    let cell = [index % 16, index / 16 % 16, index / 256];
    let samples = (samples as f32).to_bits();
    [0, 0, 0, samples, cell[0], cell[1], cell[2], 1 << 9 | 1]
}

/// What the passes list in frames one after another, whose probes were measured so often before,
/// and that begin the scene or not. `None` without a GPU.
fn chosen(samples: &dyn Fn(u32) -> u32, begins: &[bool]) -> Option<Vec<Vec<u32>>> {
    let context = crate::pass::test_context()?;
    let (device, queue) = (&context.device, &context.queue);
    let resources = ProbeResources::new(device, MAX_PROBES);
    let rays = storage(device, "Test Rays", RAYS_AT, 16);
    let choose = Choose::new(device, &resources, &rays);
    let states: Vec<_> = (0..PROBES).map(|i| state(i, samples(i))).collect();
    queue.upload_buffer(&resources.states, 0, bytemuck::cast_slice(&states));
    let list = |begins: &bool| {
        let mut grids = ProbeGrids::none();
        grids.now = ProbeGridUniform {
            count: [16; 3],
            spacing: 1.0,
            scene: 1,
            update_count: PROBES_PER_FRAME,
            measured: u32::from(!begins),
            ..grids.now
        };
        (grids.old_states, grids.rounds) = (MAX_PROBES, ROUNDS as f32);
        queue.upload_buffer(&resources.grid, 0, bytemuck::bytes_of(&grids));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor::default());
        choose.run(&mut pass, PROBES);
        drop(pass);
        let rows = read_back(device, queue, encoder, &rays);
        let listed = rows[4..].iter().step_by(4).take(rows[0] as usize);
        listed.map(|probe| *probe as u32).collect()
    };
    Some(begins.iter().map(list).collect())
}

// A scene larger than what a frame measures: each probe has its turn before one comes again.
#[test]
fn probes_that_all_are_due_take_turns() {
    let begins = [true, false, false, false, false];
    let Some(frames) = chosen(&|_| 0, &begins) else {
        return;
    };
    for (frame, listed) in (0..).zip(&frames) {
        let first = frame % 4 * PROBES_PER_FRAME;
        let expected: Vec<_> = (first..first + PROBES_PER_FRAME).collect();
        assert_eq!(*listed, expected, "frame {frame}");
    }
}

// REQ-RND-143, criterion 1: the cells that come into the grid with the camera do not wait for
// the probes that know their light.
#[test]
fn req_rnd_143_probes_that_know_their_light_do_not_take_the_turn_of_new_ones() {
    let new = [5, 700, 701, 3999];
    let samples = |probe| ROUNDS * u32::from(!new.contains(&probe));
    let Some(frames) = chosen(&samples, &[true, false]) else {
        return;
    };
    assert_eq!(frames, [new, new]);
    let rested = chosen(&|_| ROUNDS, &[true]).expect("a GPU, as before");
    assert_eq!(rested, [[0; 0]]);
}
