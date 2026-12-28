// Indirect light: the part of the sky that each place sees (ADR-0227). One version of the slot
// `indirect_light`. Defines `light_around`, which the shared part calls.

/// Cells of one size. NOTE: must match `LevelUniform` in `sky_openness/uniform.rs`.
struct OpenLevel {
    /// The low corner of the window in the world, and metres of a cell.
    corner: vec4<f32>,
    /// How far each block of the window has faded in, along x, then y, then z.
    shown: array<vec4<f32>, 8>,
}

struct OpenSky {
    /// The narrowest cells first.
    levels: array<OpenLevel, 4>,
    /// How many levels there are, and how many places along a mirrored ray are looked at.
    counts: vec4<u32>,
}

@group(6) @binding(20) var open_sky_cells: texture_3d<f32>;
@group(6) @binding(21) var open_sky_sampler: sampler;
@group(6) @binding(22) var<uniform> open_sky: OpenSky;

// Cells of a window, and of a block.
const OPEN_WINDOW: vec3<f32> = vec3<f32>(64.0, 32.0, 64.0);
const OPEN_BLOCK: f32 = 16.0;
// Rows of a window in the texture: one more at each end, for the filter.
const OPEN_ROWS: f32 = 34.0;
// How far from the surface the cells are read, in cells. Nearer, half of them are behind it.
const OPEN_AWAY: f32 = 0.75;
// The part of the light that surfaces around a place send back: middle grey.
const OPEN_GREY: f32 = 0.18;

fn open_block(level: u32, block: vec3<f32>) -> f32 {
    let index = u32(block.x + 4.0 * (block.y + 2.0 * block.z));
    return open_sky.levels[level].shown[index / 4u][index % 4u];
}

/// How much the cells of a level count at a place, which is in cells from the window's corner.
fn open_weight(level: u32, place: vec3<f32>) -> f32 {
    let from_edge = min(place, OPEN_WINDOW - place);
    let inside = clamp((min(from_edge.x, min(from_edge.y, from_edge.z)) - 0.5) / 2.0, 0.0, 1.0);
    if inside <= 0.0 {
        return 0.0;
    }
    // The filter reads up to eight cells, which can be in several blocks.
    let low = floor((place - 0.5) / OPEN_BLOCK);
    let high = floor((place + 0.5) / OPEN_BLOCK);
    var shown = min(open_block(level, low), open_block(level, high));
    if any(low != high) {
        for (var i = 1u; i < 7u; i++) {
            let side = vec3<bool>((i & 1u) != 0u, (i & 2u) != 0u, (i & 4u) != 0u);
            shown = min(shown, open_block(level, select(low, high, side)));
        }
    }
    return inside * shown;
}

/// What is open around a place: four times the mean of the open directions, and their part of
/// all. A place that no cell knows sees the whole sky.
fn open_around(position: vec3<f32>, away: vec3<f32>) -> vec4<f32> {
    var found = vec4<f32>(0.0);
    var rest = 1.0;
    let count = open_sky.counts.x;
    for (var level = 0u; level < count && rest > 0.004; level++) {
        let corner = open_sky.levels[level].corner;
        let world = (position + away * corner.w * OPEN_AWAY) / corner.w;
        let weight = open_weight(level, world - corner.xyz / corner.w);
        if weight <= 0.0 {
            continue;
        }
        let row = world.y - floor(world.y / OPEN_WINDOW.y) * OPEN_WINDOW.y;
        let rows = f32(textureDimensions(open_sky_cells).y);
        let at = vec3<f32>(
            world.x / OPEN_WINDOW.x,
            (f32(level) * OPEN_ROWS + 1.0 + row) / rows,
            world.z / OPEN_WINDOW.z,
        );
        found += rest * weight * textureSampleLevel(open_sky_cells, open_sky_sampler, at, 0.0);
        rest *= 1.0 - weight;
    }
    return found + rest * vec4<f32>(0.0, 0.0, 0.0, 1.0);
}

/// The part of the light from a direction, blurred by the roughness, that is not hidden.
///
/// Two readings of the four numbers. As a cap of the sky with a sharp edge they are right on open
/// ground, where a flat view meets the sky down to the ground; the mean is right in a wood. How
/// well the open directions agree tells which one it is.
fn open_towards(open: vec4<f32>, direction: vec3<f32>, roughness: f32) -> f32 {
    let mean = clamp(open.w + mix(0.75, 0.5, roughness) * dot(open.xyz, direction), 0.0, 1.0);
    let size = length(open.xyz);
    if size < 0.01 {
        return clamp(open.w, 0.0, 1.0);
    }
    let edge = 1.0 - 2.0 * open.w;
    let cap = smoothstep(
        edge - mix(0.1, 0.8, roughness),
        edge + 0.4 * roughness,
        dot(open.xyz, direction) / size,
    );
    let agrees = clamp(size / max(1.0 - edge * edge, 0.01), 0.0, 1.0);
    return mix(mean, cap, agrees * agrees);
}

/// The part of the sky in the mirrored direction that is open. A smooth surface also asks a few
/// places along the way, because what hides the sky there is known better near it.
fn open_in_mirror(
    position: vec3<f32>,
    open: vec4<f32>,
    reflected: vec3<f32>,
    roughness: f32,
) -> f32 {
    var least = open_towards(open, reflected, roughness);
    if roughness > 0.5 {
        return least;
    }
    var way = 2.0;
    for (var i = 0u; i < open_sky.counts.y; i++) {
        let there = open_around(position + reflected * way, vec3<f32>(0.0));
        least = min(least, open_towards(there, reflected, roughness));
        way *= 3.0;
    }
    return least;
}

/// Light from the part of the sky that a place sees. What hides the rest sends a little of the
/// same light back, as grey things under it would.
fn light_around(
    position: vec3<f32>,
    N: vec3<f32>,
    V: vec3<f32>,
    reflected: vec3<f32>,
    roughness: f32,
) -> Surroundings {
    var result: Surroundings;
    let open = open_around(position, flat_normal);
    let matt = clamp(open.w + 0.5 * dot(open.xyz, N), 0.0, 1.0);
    let above = sample_irradiance_level(vec3<f32>(0.0, 1.0, 0.0));
    let returned = OPEN_GREY * above * min(2.0 * open.w, 1.0);
    result.matt = mix(returned, sample_irradiance(N), matt);
    // Reflection probes cover the sky with what they saw (ADR-0095). Where they cover all of
    // it, the sky is not read.
    let local = light_from_reflection_probes(position, reflected, roughness);
    var sky = vec3<f32>(0.0);
    if local.a < 1.0 {
        sky_open = open_in_mirror(position, open, reflected, roughness);
        sky = mix(returned, sample_prefiltered(reflected, roughness), sky_open);
    }
    result.mirrored = local.rgb + sky * (1.0 - local.a);
    return result;
}
