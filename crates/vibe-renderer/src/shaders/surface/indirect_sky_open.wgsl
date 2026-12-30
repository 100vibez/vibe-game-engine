// Indirect light: the part of the sky that each place sees (ADR-0227). One version of the slot
// `indirect_light`. Defines `light_around` and `sky_seen_by_coat`. `OPEN_PAIRS`, the pairs of
// numbers that hold the bits of a cell, comes before it (`Detail::words`).

/// Cells of one size. NOTE: must match `LevelUniform` in `sky_openness/uniform.rs`.
struct OpenLevel {
    /// The low corner of the window in the world, and metres of a cell.
    corner: vec4<f32>,
    /// The part of the window in which the level counts, in cells from that corner.
    low: vec3<f32>,
    high: vec3<f32>,
    /// How far each block of the window has faded in, along x, then y, then z.
    shown: array<vec4<f32>, 8>,
}

struct OpenSky {
    /// The narrowest cells first.
    levels: array<OpenLevel, 4>,
    /// How many levels there are.
    count: u32,
    /// A bit for each level of which every block is shown.
    whole: u32,
    /// What the light of the sun becomes when it comes back, at a brightness of 1, and how far the
    /// bit of a ray counts around it.
    sunlit: vec4<f32>,
    /// The directions of the rays that go up, the steepest first.
    rays: array<vec4<f32>, 128>,
}

@group(6) @binding(20) var open_sky_cells: texture_3d<f32>;
@group(6) @binding(21) var open_sky_sampler: sampler;
@group(6) @binding(22) var<uniform> open_sky: OpenSky;
/// The rays that go up nearest to each direction (`sky_openness/up_table.rs`), and a bit for each
/// ray of each cell.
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

// Directions along each side of the table, and numbers before the cells.
const UP_TABLE: f32 = 64.0;
const UP_HEAD: u32 = 4096u;

// The part of a cell in which a smooth surface blends two layers of cells.
const OPEN_BAND: f32 = 0.3;

// How much sooner a closed cell is believed than an open one where wide cells stand in for narrower
// ones. A cell over open ground has 0.5 for its open part, so it counts e^-8 as much as a closed one.
const OPEN_DOUBT: f32 = 16.0;

fn open_block(level: u32, block: vec3<f32>) -> f32 {
    let index = u32(block.x + 4.0 * (block.y + 2.0 * block.z));
    return open_sky.levels[level].shown[index / 4u][index % 4u];
}

/// How much the cells of a level count at a place, which is in cells from the window's corner: how
/// far the place is inside the level, and how far the blocks around it are shown.
fn open_weight(level: u32, place: vec3<f32>) -> vec2<f32> {
    let from_edge = min(place - open_sky.levels[level].low, open_sky.levels[level].high - place);
    let inside = clamp((min(from_edge.x, min(from_edge.y, from_edge.z)) - 0.5) / 2.0, 0.0, 1.0);
    if inside <= 0.0 {
        return vec2<f32>(0.0);
    }
    if ((open_sky.whole >> level) & 1u) != 0u {
        return vec2<f32>(inside, 1.0);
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
    return vec2<f32>(inside, shown);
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

fn open_weight_at(level: u32, place: vec3<f32>) -> vec2<f32> {
    let corner = open_sky.levels[level].corner;
    return open_weight(level, place - corner.xyz / corner.w);
}

/// The numbers of one cell, which is counted from the origin of the world.
fn open_cell(level: u32, cell: vec3<i32>, part: u32) -> vec4<f32> {
    let window = vec3<i32>(OPEN_WINDOW);
    let within = cell & (window - 1);
    let start = i32(level + part * open_sky.count) * i32(OPEN_ROWS) + 1;
    return textureLoad(open_sky_cells, within + vec3<i32>(0, start, 0), 0);
}

/// How much a cell counts beside its neighbours where a level stands in for a narrower one.
fn open_belief(open: f32, doubt: f32) -> f32 {
    return mix(1.0, exp(-OPEN_DOUBT * max(open, 0.0)), doubt);
}

/// [`open_cells`] where a narrower level is not there yet, by the part `doubt`.
///
/// A wide cell can lie behind the wall or the roof that closes the place, and the filter would mix
/// its sky into a closed room. Of the eight cells around the place the closed ones are believed
/// first. Where all of them see as much, this is the filter.
fn open_cells_in_doubt(level: u32, place: vec3<f32>, weight: f32, doubt: f32) -> OpenCells {
    let low = floor(place - 0.5);
    let part = place - 0.5 - low;
    var open = vec4<f32>(0.0);
    var lit = vec4<f32>(0.0);
    var all = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let side = vec3<bool>((i & 1u) != 0u, (i & 2u) != 0u, (i & 4u) != 0u);
        let share = select(1.0 - part, part, side);
        let cell = vec3<i32>(low) + select(vec3<i32>(0), vec3<i32>(1), side);
        let seen = open_cell(level, cell, 0u);
        let counts = share.x * share.y * share.z * open_belief(seen.w, doubt);
        open += counts * seen;
        lit += counts * open_cell(level, cell, 1u);
        all += counts;
    }
    lit /= all;
    return OpenCells(weight / all * open, weight * lit.w * lit.w * vec4<f32>(lit.xyz, 1.0));
}

fn open_cells(level: u32, place: vec3<f32>, weight: f32) -> OpenCells {
    let row = place.y - floor(place.y / OPEN_WINDOW.y) * OPEN_WINDOW.y;
    let at = vec3<f32>(
        place.x / OPEN_WINDOW.x,
        (f32(level) * OPEN_ROWS + 1.0 + row) / (2.0 * OPEN_ROWS * f32(open_sky.count)),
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

/// The bits of a cell, which is counted from the origin of the world.
fn up_bits(level: u32, cell: vec3<i32>) -> vec4<u32> {
    let block = vec3<u32>((cell >> vec3<u32>(4u)) & vec3<i32>(3, 1, 3));
    let within = vec3<u32>(cell & vec3<i32>(15));
    let slot = level * 32u + block.x + 4u * (block.y + 2u * block.z);
    let number = slot * 4096u + within.x + 16u * (within.y + 16u * within.z);
    let at = UP_HEAD + OPEN_PAIRS * number;
    var bits = vec4<u32>(open_up[at], 0u, 0u);
    if OPEN_PAIRS > 1u {
        bits = vec4<u32>(bits.xy, open_up[at + 1u]);
    }
    return bits;
}

/// The five rays that go up nearest to a direction, the nearest first: four with seven bits each, and the last in the second number.
fn up_near(direction: vec3<f32>) -> vec2<u32> {
    let up = vec3<f32>(direction.x, max(direction.y, 0.0), direction.z);
    let flat = up.xz / (abs(up.x) + up.y + abs(up.z));
    let square = vec2<f32>(flat.x + flat.y, flat.x - flat.y) * 0.5 + 0.5;
    let at = min(vec2<u32>(square * UP_TABLE), vec2<u32>(u32(UP_TABLE) - 1u));
    return open_up[at.x + u32(UP_TABLE) * at.y];
}

/// The bits of four cells beside one another, along x and z.
struct OpenLayer {
    a: vec4<u32>,
    b: vec4<u32>,
    c: vec4<u32>,
    d: vec4<u32>,
}

fn open_layer(level: u32, cell: vec3<i32>) -> OpenLayer {
    let a = up_bits(level, cell);
    let b = up_bits(level, cell + vec3<i32>(1, 0, 0));
    let c = up_bits(level, cell + vec3<i32>(0, 0, 1));
    let d = up_bits(level, cell + vec3<i32>(1, 0, 1));
    return OpenLayer(
        vec4<u32>(a.x, b.x, c.x, d.x),
        vec4<u32>(a.y, b.y, c.y, d.y),
        vec4<u32>(a.z, b.z, c.z, d.z),
        vec4<u32>(a.w, b.w, c.w, d.w),
    );
}

/// Which of the four cells a ray reaches the sky from.
fn open_ray(layer: OpenLayer, ray: u32) -> vec4<f32> {
    var bits = select(layer.b, layer.a, ray < 32u);
    if OPEN_PAIRS > 1u {
        bits = select(select(layer.d, layer.c, ray < 96u), bits, ray < 64u);
    }
    return vec4<f32>((bits >> vec4<u32>(ray & 31u)) & vec4<u32>(1u));
}

/// How much four cells beside one another count ([`open_belief`]).
fn open_beliefs(level: u32, cell: vec3<i32>, doubt: f32) -> vec4<f32> {
    if doubt <= 0.0 {
        return vec4<f32>(1.0);
    }
    return vec4<f32>(
        open_belief(open_cell(level, cell, 0u).w, doubt),
        open_belief(open_cell(level, cell + vec3<i32>(1, 0, 0), 0u).w, doubt),
        open_belief(open_cell(level, cell + vec3<i32>(0, 0, 1), 0u).w, doubt),
        open_belief(open_cell(level, cell + vec3<i32>(1, 0, 1), 0u).w, doubt),
    );
}

/// The open part of the rays around a direction, from the cells around a place. `doubt` is that of
/// [`open_cells_in_doubt`].
fn open_rays(
    level: u32,
    place: vec3<f32>,
    direction: vec3<f32>,
    roughness: f32,
    doubt: f32,
) -> f32 {
    let low = floor(place - 0.5);
    let part = place - 0.5 - low;
    let rest = 1.0 - part;
    let sides = vec4<f32>(rest.x * rest.z, part.x * rest.z, rest.x * part.z, part.x * part.z);
    // One layer of cells passes into the next in a narrow band, and elsewhere one is enough.
    let above = clamp((part.y - 0.5) / OPEN_BAND + 0.5, 0.0, 1.0);
    let cell = vec3<i32>(low);
    let first = cell + vec3<i32>(0, select(0, 1, above >= 1.0), 0);
    let one = open_layer(level, first);
    var other = one;
    var from_one = sides * open_beliefs(level, first, doubt);
    var from_other = vec4<f32>(0.0);
    if above > 0.0 && above < 1.0 {
        let second = cell + vec3<i32>(0, 1, 0);
        other = open_layer(level, second);
        from_other = above * sides * open_beliefs(level, second, doubt);
        from_one *= 1.0 - above;
    }
    let from_all = dot(from_one + from_other, vec4<f32>(1.0));
    let numbers = up_near(direction);
    // A bit stands for some 5 degrees around its ray, and the surface blurs by its roughness.
    let blur = 2.0 * roughness * roughness;
    let sharp = 1.0 / (open_sky.sunlit.w + blur * blur);
    var open = 0.0;
    var all = 0.0;
    for (var i = 0u; i < 5u; i++) {
        let ray = select(numbers.y, (numbers.x >> (i * 7u)) & 127u, i < 4u);
        let weight = exp(sharp * (dot(open_sky.rays[ray].xyz, direction) - 1.0));
        let seen = dot(from_one, open_ray(one, ray)) + dot(from_other, open_ray(other, ray));
        open += weight * seen;
        all += weight * from_all;
    }
    return open / all;
}

/// What a surface has around it, and the open part of the sky in its mirrored direction.
struct OpenAround {
    cells: OpenCells,
    mirrored: f32,
}

/// Reads the cells in front of a surface. A place that no cell knows sees the whole sky.
///
/// One size of cells is enough for most places. Where it ends or still fades in, the next wider one
/// takes the rest, so that neither is seen to begin. What it takes for blocks that are not there yet
/// is read with doubt, because its cells can be too wide for the place. A smooth surface also looks
/// at single rays, because four numbers do not hold a narrow strip of sky. `away` is the side of the
/// surface that is asked for.
fn open_around(
    position: vec3<f32>,
    away: vec3<f32>,
    reflected: vec3<f32>,
    roughness: f32,
) -> OpenAround {
    let sharp = smoothstep(0.5, 0.35, roughness) * smoothstep(-0.1, 0.0, reflected.y);
    var found = OpenCells(vec4<f32>(0.0), vec4<f32>(0.0));
    var rays = 0.0;
    var rest = 1.0;
    // The part of the rest that a narrower level would have, were its blocks shown.
    var late = 0.0;
    for (var level = 0u; level < open_sky.count && rest > 0.004; level++) {
        let place = open_place(level, position, away);
        let counts = open_weight_at(level, place);
        let weight = rest * counts.x * counts.y;
        let doubt = late / rest;
        late = late * (1.0 - counts.x * counts.y) + (rest - late) * counts.x * (1.0 - counts.y);
        if weight <= 0.0 {
            continue;
        }
        var cells: OpenCells;
        if doubt > 0.0 {
            cells = open_cells_in_doubt(level, place, weight, doubt);
        } else {
            cells = open_cells(level, place, weight);
        }
        found.open += cells.open;
        found.lit += cells.lit;
        if sharp > 0.0 {
            rays += weight * open_rays(level, place, reflected, roughness, doubt);
        }
        rest -= weight;
    }
    found.open.w += rest;
    let blurred = open_towards(found.open, reflected, roughness);
    return OpenAround(found, mix(blurred, rays + rest, sharp));
}

/// What hides the sky sends back a little of its light, as grey things under it would.
fn open_returned(open: vec4<f32>) -> vec3<f32> {
    let above = sample_irradiance_level(vec3<f32>(0.0, 1.0, 0.0));
    return OPEN_GREY * above * min(2.0 * open.w, 1.0);
}

/// The light that comes back from what the sun lights, at a brightness of 1.
fn open_sunlit() -> vec3<f32> {
    return open_sky.sunlit.rgb * lighting.directional_lights[0].color.rgb / PI;
}

/// The matt light of a side with the normal `N`, to which the whole sky would send `sky`.
fn open_matt(around: OpenCells, N: vec3<f32>, sky: vec3<f32>) -> vec3<f32> {
    let seen = clamp(around.open.w + 0.5 * dot(around.open.xyz, N), 0.0, 1.0);
    return mix(open_returned(around.open), sky, seen)
        + open_sunlit() * max(around.lit.w + 2.0 * dot(around.lit.xyz, N), 0.0);
}

/// The light on the far side of a thin surface (REQ-RND-154), which has cells of its own: the
/// surface itself hides the sky behind it from those in front.
fn open_behind(position: vec3<f32>, N: vec3<f32>) -> vec3<f32> {
    if all(light_passing <= vec3<f32>(0.0)) {
        return vec3<f32>(0.0);
    }
    // A rough surface reads no single rays.
    let around = open_around(position, -flat_normal, -N, 1.0).cells;
    return open_matt(around, -N, sky_behind(N));
}

/// Light from the part of the sky that a place sees. What hides the rest sends back the light of
/// the sun that falls on it, and a little of the light of the sky.
fn light_around(
    position: vec3<f32>,
    N: vec3<f32>,
    V: vec3<f32>,
    reflected: vec3<f32>,
    roughness: f32,
) -> Surroundings {
    var result: Surroundings;
    let seen = open_around(position, flat_normal, reflected, roughness);
    let around = seen.cells;
    result.matt = open_matt(around, N, sample_irradiance(N));
    result.behind = open_behind(position, N);
    // Reflection probes cover the sky with what they saw (ADR-0095). Where they cover all of
    // it, the sky is not read.
    let local = light_from_reflection_probes(position, reflected, roughness);
    var sky = vec3<f32>(0.0);
    if local.a < 1.0 {
        // The light is a mean of all directions, and only the hidden ones send it.
        let bright = max(around.lit.w + 3.0 * dot(around.lit.xyz, reflected), 0.0);
        let sunlit = open_sunlit() * bright / max(1.0 - around.open.w, 0.1);
        let hidden = open_returned(around.open) + sunlit;
        sky = mix(hidden, sample_prefiltered(reflected, roughness), seen.mirrored);
    }
    result.mirrored = local.rgb + sky * (1.0 - local.a);
    return result;
}

/// How open the sky is to a clear coat, which mirrors another direction than the surface below it,
/// and more sharply.
fn sky_seen_by_coat(position: vec3<f32>, reflected: vec3<f32>, roughness: f32) -> f32 {
    return open_around(position, flat_normal, reflected, roughness).mirrored;
}
