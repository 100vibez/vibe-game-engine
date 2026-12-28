//! Whether the shaders find the cells and their shares where they are put (`probes_surfaces.wgsl`).

use super::*;
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

const ENTRY: &str = "
@group(0) @binding(0) var<storage, read> probe_tables: ProbeTables;
@group(0) @binding(1) var<storage, read> cells: array<vec4<i32>>;
@group(0) @binding(2) var<storage, read_write> answers: array<vec4<u32>>;
@group(0) @binding(3) var<uniform> probe_grids: ProbeGrids;
@group(0) @binding(4) var<storage, read> probe_states: array<ProbeState>;
@group(0) @binding(5) var probe_light: texture_2d_array<f32>;
@group(0) @binding(6) var probe_depth: texture_2d_array<f32>;
@group(0) @binding(7) var probe_sampler: sampler;

// The row of a cell, its share and its last probe, and the level of the place.
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let cell = cells[id.x];
    let row = surface_row(u32(cell.w), cell.xyz);
    let share = u32(round(surface_share(row) * WHOLE_SHARE));
    let level = surface_level(LATTICE_AT + vec3<f32>(cell.xyz) * surface_spacing(u32(cell.w)));
    var slot = 0u;
    if row < SURFACE_ROWS {
        slot = ((probe_tables.rows[row].probes[3] >> 16u) & ~HIDDEN) - VOLUME_PROBES_FROM;
    }
    var ordered = false;
    for (var order = 0u; order < SURFACE_PROBES; order = order + 1u) {
        ordered = ordered || surface_in_order(order) == slot;
    }
    let named = all(surface_place(slot).cell == cell.xyz + 1) && ordered;
    answers[id.x] = vec4<u32>(row, share, level.level, select(0u, 1u, named));
}
";

fn source() -> String {
    let files = [
        shader_file!("probes_surfaces.wgsl"),
        shader_file!("probes_volumes.wgsl"),
        shader_file!("probe_volume_list.wgsl"),
        shader_file!("probe_tables.wgsl"),
        shader_file!("probe_cells.wgsl"),
        shader_file!("probes.wgsl"),
        shader_file!("probe_common.wgsl"),
        shader_file!("octahedral.wgsl"),
    ];
    [ENTRY, &files.concat()].concat()
}

/// What the shader finds for `cells` in the buffer `tables`. `None` without a GPU.
fn answers(tables: &[u8], cells: &[Place]) -> Option<Vec<[u32; 4]>> {
    let context = crate::pass::test_context()?;
    let device = &context.device;
    let module = crate::shader::create_shader_module(device, &source(), "Surface Rows");
    let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    });
    let places: Vec<_> = (cells.iter())
        .map(|cell| [cell.at[0], cell.at[1], cell.at[2], cell.level as i32])
        .collect();
    let out = vec![0_u8; cells.len() * 16];
    let contents = [tables, bytemuck::cast_slice(&places), &out];
    let buffers = contents.map(|contents| {
        device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        })
    });
    let entries: Vec<_> = (0..)
        .zip(&buffers)
        .map(|(binding, buffer)| wgpu::BindGroupEntry {
            binding,
            resource: buffer.as_entire_binding(),
        })
        .collect();
    let group = device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(cells.len() as u32, 1, 1);
    }
    let floats = crate::gi::probes_read_back(device, &context.queue, encoder, &buffers[2]);
    let numbers: Vec<_> = floats.into_iter().map(f32::to_bits).collect();
    Some(numbers.as_chunks().0.to_vec())
}

#[test]
fn the_shaders_find_every_cell_with_its_share_and_probes() {
    let mut probes = SurfaceProbes::new(0);
    look(&mut probes, EYE, 0..9);
    // Half of a share later.
    let clock = 8 * fade::WHOLE_SHARE + fade::WHOLE_SHARE / 2;
    let header = Header {
        eye: EYE.to_array(),
        probes: probes.count(),
        clock,
        _unused: [0; 3],
    };
    let mut tables = vec![0; HEADER_AT as usize];
    tables.extend_from_slice(bytemuck::bytes_of(&header));
    tables.extend_from_slice(&probes.tables());
    assert_eq!(tables.len() as u64, TABLES_SIZE);

    let there: Vec<_> = (probes.cells.iter())
        .filter_map(|(cell, seen)| seen.placed.map(|placed| (*cell, placed.fade)))
        .filter(|(_, fade)| *fade != Fade::Waiting)
        .collect();
    assert!(there.len() > 1000, "{} cells", there.len());
    let shares: BTreeSet<_> = there.iter().map(|(_, fade)| fade.share(clock)).collect();
    assert!(shares.len() > 1, "only {shares:?}");
    let missing = Place {
        level: 3,
        at: [-4000, 77, 12],
    };
    let mut cells: Vec<_> = there.iter().map(|(cell, _)| *cell).collect();
    cells.push(missing);
    let Some(answers) = answers(&tables, &cells) else {
        return;
    };
    let rows = probes.rows();
    for ((cell, fade), [row, share, level, named]) in there.iter().zip(&answers) {
        assert_eq!(rows[*row as usize].at, cell.at, "{cell:?}");
        assert_eq!(*share, fade.share(clock), "{cell:?} {fade:?}");
        assert_eq!(*level, levels_at(EYE.distance(cell.position())).0);
        assert_eq!(*named, 1, "the last probe of {cell:?}");
    }
    let [row, share, ..] = answers[cells.len() - 1];
    assert_eq!((row, share), (rows.len() as u32, 0));
}
