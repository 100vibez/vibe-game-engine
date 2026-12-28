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
    /// How many levels there are.
    counts: vec4<u32>,
    /// What the light of the sun becomes when it comes back, at a brightness of 1.
    sunlit: vec4<f32>,
}

@group(6) @binding(20) var open_sky_cells: texture_3d<f32>;
@group(6) @binding(21) var open_sky_sampler: sampler;
@group(6) @binding(22) var<uniform> open_sky: OpenSky;
/// The directions of the rays that go up, the rays that are nearest to each direction
/// (`sky_openness/up_table.rs`), and a bit for each ray of each cell.
@group(6) @binding(23) var<storage, read> open_up: array<vec2<u32>>;

// Cells of a window, and of a block.
const OPEN_WINDOW: vec3<f32> = vec3<f32>(64.0, 32.0, 64.0);
const OPEN_BLOCK: f32 = 16.0;
// Rows of a window in the texture: one more at each end, for the filter.
const OPEN_ROWS: f32 = 34.0;
// How far from the surface the cells are read, in cells. Nearer, half of them are behind it.
const OPEN_AWAY: f32 = 0.75;
// The part of the light that surfaces around a place send back: middle grey.
const OPEN_GREY: f32 = 0.18;

// Rays that go up, directions along each side of the table, and numbers before the cells.
const UP_RAYS: u32 = 64u;
const UP_TABLE: f32 = 16.0;
const UP_HEAD: u32 = 320u;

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

/// What the cells of a level say about a place, times how much they count there.
struct OpenCells {
    /// Four times the mean of the open directions, and their part of all.
    open: vec4<f32>,
    /// The same of the light of the sun that comes back, but once the mean direction.
    lit: vec4<f32>,
}

/// The place that a surface which faces `away` reads, in cells of a level.
fn open_place(level: u32, position: vec3<f32>, away: vec3<f32>) -> vec3<f32> {
    return position / open_sky.levels[level].corner.w + away * OPEN_AWAY;
}

fn open_weight_at(level: u32, place: vec3<f32>) -> f32 {
    let corner = open_sky.levels[level].corner;
    return open_weight(level, place - corner.xyz / corner.w);
}

fn open_cells(level: u32, place: vec3<f32>, weight: f32) -> OpenCells {
    let row = place.y - floor(place.y / OPEN_WINDOW.y) * OPEN_WINDOW.y;
    let at = vec3<f32>(
        place.x / OPEN_WINDOW.x,
        (f32(level) * OPEN_ROWS + 1.0 + row) / (2.0 * OPEN_ROWS * f32(open_sky.counts.x)),
        place.z / OPEN_WINDOW.z,
    );
    let above = at + vec3<f32>(0.0, 0.5, 0.0);
    let lit = textureSampleLevel(open_sky_cells, open_sky_sampler, above, 0.0);
    // Stored are the direction and the root of the brightness.
    let bright = lit.w * lit.w;
    return OpenCells(
        weight * textureSampleLevel(open_sky_cells, open_sky_sampler, at, 0.0),
        weight * bright * vec4<f32>(lit.xyz, 1.0),
    );
}

/// What a surface that faces `away` has around it. A place that no cell knows sees the whole sky.
fn open_around(position: vec3<f32>, away: vec3<f32>) -> OpenCells {
    var found = OpenCells(vec4<f32>(0.0), vec4<f32>(0.0));
    var rest = 1.0;
    for (var level = 0u; level < open_sky.counts.x && rest > 0.004; level++) {
        let place = open_place(level, position, away);
        let weight = open_weight_at(level, place);
        if weight > 0.0 {
            let cells = open_cells(level, place, rest * weight);
            found.open += cells.open;
            found.lit += cells.lit;
            rest *= 1.0 - weight;
        }
    }
    found.open.w += rest;
    return found;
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

/// The rays that are nearest to a direction, and how much each counts.
struct UpRays {
    rays: array<u32, 10>,
    weights: array<f32, 10>,
}

fn up_rays(direction: vec3<f32>, roughness: f32) -> UpRays {
    let up = vec3<f32>(direction.x, max(direction.y, 0.0), direction.z);
    let flat = up.xz / (abs(up.x) + up.y + abs(up.z));
    let square = vec2<f32>(flat.x + flat.y, flat.x - flat.y) * 0.5 + 0.5;
    let at = min(vec2<u32>(square * UP_TABLE), vec2<u32>(u32(UP_TABLE) - 1u));
    let near = open_up[UP_RAYS + at.x + u32(UP_TABLE) * at.y];
    let sharp = mix(40.0, 20.0, clamp(roughness * 4.0 - 1.0, 0.0, 1.0));
    var result: UpRays;
    var sum = 0.0;
    for (var i = 0u; i < 10u; i++) {
        let ray = (near[i / 5u] >> (i % 5u * 6u)) & 63u;
        let stored = open_up[ray];
        let to = vec3<f32>(unpack2x16snorm(stored.x), bitcast<f32>(stored.y)).xzy;
        let weight = exp(sharp * (dot(to, direction) - 1.0));
        result.rays[i] = ray;
        result.weights[i] = weight;
        sum += weight;
    }
    for (var i = 0u; i < 10u; i++) {
        result.weights[i] /= sum;
    }
    return result;
}

/// The bits of a cell, which is counted from the origin of the world.
fn up_bits(level: u32, cell: vec3<i32>) -> vec2<u32> {
    let block = vec3<u32>((cell >> vec3<u32>(4u)) & vec3<i32>(3, 1, 3));
    let within = vec3<u32>(cell & vec3<i32>(15));
    let slot = level * 32u + block.x + 4u * (block.y + 2u * block.z);
    return open_up[UP_HEAD + slot * 4096u + within.x + 16u * (within.y + 16u * within.z)];
}

/// The open part of the rays in the eight cells around a place.
fn open_rays(level: u32, place: vec3<f32>, up: ptr<function, UpRays>) -> f32 {
    let low = floor(place - 0.5);
    let part = place - 0.5 - low;
    var open = 0.0;
    var all = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let side = vec3<u32>(i & 1u, (i >> 1u) & 1u, i >> 2u);
        let sides = select(1.0 - part, part, side == vec3<u32>(1u));
        let weight = sides.x * sides.y * sides.z;
        // A cell that hardly counts is not read.
        if weight < 0.02 {
            continue;
        }
        let bits = up_bits(level, vec3<i32>(low) + vec3<i32>(side));
        for (var j = 0u; j < 10u; j++) {
            let ray = (*up).rays[j];
            let is_open = (bits[ray >> 5u] >> (ray & 31u)) & 1u;
            open += weight * (*up).weights[j] * f32(is_open);
        }
        all += weight;
    }
    return open / all;
}

/// The part of the sky in the mirrored direction that is open. A smooth surface looks at single
/// rays, because four numbers do not hold a narrow strip of sky.
fn open_in_mirror(
    position: vec3<f32>,
    open: vec4<f32>,
    reflected: vec3<f32>,
    roughness: f32,
) -> f32 {
    let blurred = open_towards(open, reflected, roughness);
    let sharp = smoothstep(0.7, 0.5, roughness) * smoothstep(-0.1, 0.0, reflected.y);
    if sharp <= 0.0 {
        return blurred;
    }
    var up = up_rays(reflected, roughness);
    var found = 0.0;
    var rest = 1.0;
    for (var level = 0u; level < open_sky.counts.x && rest > 0.05; level++) {
        let place = open_place(level, position, flat_normal);
        let weight = open_weight_at(level, place);
        if weight > 0.0 {
            found += rest * weight * open_rays(level, place, &up);
            rest *= 1.0 - weight;
        }
    }
    return mix(blurred, found + rest, sharp);
}

/// Light from the part of the sky that a place sees. What hides the rest sends back the light of
/// the sun that falls on it, and a little of the light of the sky, as grey things under it would.
fn light_around(
    position: vec3<f32>,
    N: vec3<f32>,
    V: vec3<f32>,
    reflected: vec3<f32>,
    roughness: f32,
) -> Surroundings {
    var result: Surroundings;
    let around = open_around(position, flat_normal);
    let open = around.open;
    let sunlit = open_sky.sunlit.rgb * lighting.directional_lights[0].color.rgb / PI;
    let matt = clamp(open.w + 0.5 * dot(open.xyz, N), 0.0, 1.0);
    let above = sample_irradiance_level(vec3<f32>(0.0, 1.0, 0.0));
    let returned = OPEN_GREY * above * min(2.0 * open.w, 1.0);
    result.matt = mix(returned, sample_irradiance(N), matt)
        + sunlit * max(around.lit.w + 2.0 * dot(around.lit.xyz, N), 0.0);
    // Reflection probes cover the sky with what they saw (ADR-0095). Where they cover all of
    // it, the sky is not read.
    let local = light_from_reflection_probes(position, reflected, roughness);
    var sky = vec3<f32>(0.0);
    if local.a < 1.0 {
        sky_open = open_in_mirror(position, open, reflected, roughness);
        // The light is a mean of all directions, and only the hidden ones send it.
        let bright = max(around.lit.w + 3.0 * dot(around.lit.xyz, reflected), 0.0);
        let hidden = returned + sunlit * bright / max(1.0 - open.w, 0.1);
        sky = mix(hidden, sample_prefiltered(reflected, roughness), sky_open);
    }
    result.mirrored = local.rgb + sky * (1.0 - local.a);
    return result;
}
