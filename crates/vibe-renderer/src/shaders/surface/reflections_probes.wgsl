// Reflections: probes in boxes. One version of the slot `reflection_probes`. Its function
// `light_from_reflection_probes` is in reflection_probes.wgsl, which is joined with it.

@group(6) @binding(12) var<uniform> reflection_probes: ReflectionProbes;
@group(6) @binding(13) var reflection_maps: texture_cube_array<f32>;
@group(6) @binding(14) var reflection_sampler: sampler;
