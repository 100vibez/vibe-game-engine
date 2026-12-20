// The probes, for the versions of `light_from_probes` that read them (`probes_grid.wgsl`,
// `probes_volumes.wgsl`).

@group(6) @binding(4) var<uniform> probe_grids: ProbeGrids;
@group(6) @binding(5) var<storage, read> probe_states: array<ProbeState>;
@group(6) @binding(6) var probe_light: texture_2d_array<f32>;
@group(6) @binding(7) var probe_depth: texture_2d_array<f32>;
@group(6) @binding(8) var probe_sampler: sampler;
