// What all shaders with probes have in common. They declare
// `var<uniform> probe_grid: ProbeGrid`.

struct ProbeGrid {
    // Cell of the first probe, in units of the spacing.
    first_cell: vec3<i32>,
    // Distance between probes, in world units.
    spacing: f32,
    count: vec3<i32>,
    // 0 if there are no probes.
    enabled: u32,
    // The probes that are measured in this frame.
    first_probe: u32,
    update_count: u32,
    rays: u32,
    // Goes up when the light or the scene changes.
    epoch: u32,
    // Turns the rays by another angle in every frame.
    rotation: mat4x4<f32>,
}

struct ProbeState {
    // Place in its cell, in units of the spacing.
    offset: vec3<f32>,
    // How often it was measured.
    samples: f32,
    // The cell that it was measured for.
    cell: vec3<i32>,
    // Bit 0: it is of use. Bits 1 to 3: how often it was moved. The rest is the epoch.
    flags: u32,
}

// Pixels of a probe, with one on each side that repeats the opposite edge.
const PROBE_LIGHT_SIZE: f32 = 8.0;
const PROBE_DEPTH_SIZE: f32 = 16.0;
const PROBE_COLUMNS: u32 = 64u;

/// Unfolds a sphere to a square from -1 to 1 (octahedral map, Cigolle et al. 2014).
fn oct_encode(direction: vec3<f32>) -> vec2<f32> {
    let v = direction / (abs(direction.x) + abs(direction.y) + abs(direction.z));
    let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
    return select((1.0 - abs(v.yx)) * signs, v.xy, v.z >= 0.0);
}

fn oct_decode(place: vec2<f32>) -> vec3<f32> {
    var v = vec3<f32>(place, 1.0 - abs(place.x) - abs(place.y));
    if v.z < 0.0 {
        let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
        v = vec3<f32>((1.0 - abs(v.yx)) * signs, v.z);
    }
    return normalize(v);
}

/// The cell that a probe stands for, while the grid is where it is. Cells keep their place
/// in the buffers while the grid moves with the camera.
fn cell_of_probe(index: u32) -> vec3<i32> {
    let count = probe_grid.count;
    let i = i32(index);
    let wrapped = vec3<i32>(i % count.x, (i / count.x) % count.y, i / (count.x * count.y));
    let first = probe_grid.first_cell;
    return first + (((wrapped - first) % count) + count) % count;
}

/// Direction of a ray. All directions are equally dense (spherical Fibonacci).
fn ray_direction(ray: u32) -> vec3<f32> {
    let turn = 2.0 * 3.14159265359 * fract(f32(ray) * 0.61803398875);
    let z = 1.0 - (2.0 * f32(ray) + 1.0) / f32(probe_grid.rays);
    let flat = sqrt(clamp(1.0 - z * z, 0.0, 1.0));
    let direction = vec3<f32>(cos(turn) * flat, sin(turn) * flat, z);
    return normalize((probe_grid.rotation * vec4<f32>(direction, 0.0)).xyz);
}
