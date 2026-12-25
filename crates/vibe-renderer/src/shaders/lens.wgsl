// The lens of the camera: things out of focus get soft, and bright lamps become discs
// (REQ-RND-099, ADR-0179).
//
// The blur is gathered at half size, in two layers: what is behind the focus and what is before
// it. Small blur is made at full size. A pixel far brighter than its surroundings is not
// gathered: `lens_discs.wgsl` draws its disc exactly. Lengths are in half pixels unless a name
// says otherwise, and a radius is above 0 behind the focus and below 0 before it.
//
// The steps: `begin` and `measure`, `widen`, `halve`, `gather`, the discs, `combine`.

struct Params {
    size: vec2<f32>,
    half_size: vec2<f32>,
    // The radius infinitely far away, the focus in metres, the largest radius.
    lens: vec3<f32>,
    // How many rings of samples a gather has at most.
    most_rings: f32,
    planes: vec2<f32>,
    unused: vec2<f32>,
    // xy: the direction of a sample of the rings, z: the number of its ring.
    turns: array<vec4<f32>, 48>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var depth_texture: texture_depth_2d;
@group(0) @binding(3) var linear: sampler;
@group(0) @binding(4) var nearest: sampler;
// For each tile: the largest radius before the focus, the largest and the smallest behind it.
@group(0) @binding(5) var tiles: texture_2d<f32>;
// rgb: light, a: radius, 0 where this layer has nothing.
@group(0) @binding(6) var far_layer: texture_2d<f32>;
@group(0) @binding(7) var near_layer: texture_2d<f32>;
@group(0) @binding(8) var out_a: texture_storage_2d<rgba16float, write>;
@group(0) @binding(9) var out_b: texture_storage_2d<rgba16float, write>;
@group(0) @binding(10) var<storage, read_write> lists: Lists;
@group(0) @binding(11) var<storage, read_write> tile_work: array<atomic<u32>, 8>;
@group(0) @binding(12) var<storage, read_write> disc_work: DiscWork;
@group(0) @binding(13) var<storage, read_write> discs: array<Disc>;

/// The tiles to work on: in the first half those that `halve` makes, in the second those that
/// need a gather.
struct Lists {
    counts: array<atomic<u32>, 2>,
    tiles: array<u32>,
}

/// The arguments of the draw of the discs, and what decides how many there are.
struct DiscWork {
    vertices: u32,
    instances: atomic<u32>,
    first_vertex: u32,
    first_instance: u32,
    /// The pixels of this frame that could be discs.
    wanted: atomic<u32>,
    /// The part of the bright pixels that become discs. The gather has the light of the others.
    part: f32,
}

/// A bright pixel that is drawn as an exact disc.
struct Disc {
    place: vec2<f32>,
    radius: f32,
    unused: f32,
    light: vec4<f32>,
}

const TILE: i32 = 8;
/// The width of a row of work groups for a list: a list may be longer than one row can be.
const ROW: u32 = 256u;
/// Things before the focus with less blur than this get the small blur at full size.
const NEAR: f32 = 0.5;
/// Light above this is a lamp, however bright its surroundings are.
const LAMP: f32 = 6.0;
/// The most that a texture holds. Discs that add up can go past it and become infinite.
const BRIGHTEST: vec3<f32> = vec3<f32>(65504.0);
/// The marks in the last value of a tile: a near thing is beside it, or can be read from it.
const NEAR_BESIDE: f32 = 1000.0;
const NEAR_IN_REACH: f32 = 2000.0;

/// The tile that a work group works on, or a negative one at the end of the list.
fn listed(which: u32, group: vec2<u32>) -> vec2<i32> {
    let n = group.y * ROW + group.x;
    if n >= atomicLoad(&lists.counts[which]) { return vec2<i32>(-1); }
    let tile = lists.tiles[which * (arrayLength(&lists.tiles) / 2u) + n];
    return vec2<i32>(i32(tile & 0xffffu), i32(tile >> 16u));
}

/// Puts a tile into a list, and starts another row of work groups when one is full.
fn list(which: u32, tile: vec2<u32>) {
    let n = atomicAdd(&lists.counts[which], 1u);
    lists.tiles[which * (arrayLength(&lists.tiles) / 2u) + n] = tile.x | (tile.y << 16u);
    if n % ROW == 0u { atomicAdd(&tile_work[which * 4u + 1u], 1u); }
}

/// Empties the lists. When more pixels could be discs than there is room for, fewer and fewer of
/// them become one, so that nothing jumps when their number goes past it.
@compute @workgroup_size(1)
fn begin() {
    for (var which = 0u; which < 2u; which++) {
        atomicStore(&lists.counts[which], 0u);
        atomicStore(&tile_work[which * 4u], ROW);
        atomicStore(&tile_work[which * 4u + 1u], 0u);
        atomicStore(&tile_work[which * 4u + 2u], 1u);
    }
    let full = f32(atomicLoad(&disc_work.wanted)) / f32(arrayLength(&discs));
    let part = 1.0 - smoothstep(0.5, 1.0, full);
    disc_work.part = min(part, disc_work.part + 0.0625);
    disc_work.vertices = 6u;
    atomicStore(&disc_work.instances, 0u);
    atomicStore(&disc_work.wanted, 0u);
}

fn radius_at(at: vec2<i32>) -> f32 {
    return radius_of(textureLoad(depth_texture, clamp(at, vec2<i32>(0), vec2<i32>(params.size) - 1), 0));
}

fn radius_of(depth: f32) -> f32 {
    // A text in front of everything has no distance of its own.
    if depth <= 0.0 { return 0.0; }
    let n = params.planes.x;
    let f = params.planes.y;
    let z = n * f / (f - depth * (f - n));
    return clamp(params.lens.x * (z - params.lens.y) / z, -params.lens.z, params.lens.z);
}

fn grey(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
}

var<workgroup> tile_near: atomic<u32>;
var<workgroup> tile_far: atomic<u32>;
var<workgroup> tile_least: atomic<u32>;
var<workgroup> tile_light: atomic<u32>;
var<workgroup> tile_count: atomic<u32>;
/// The darkest half pixel in `tile_light`, as what it lacks to DARKEST: a group begins at 0.
var<workgroup> tile_dark: atomic<u32>;
const DARKEST: u32 = 65535u;

fn four_radii(at: vec2<i32>) -> array<f32, 4> {
    let depths = textureGather(depth_texture, nearest, (vec2<f32>(at) * 2.0 + 1.0) / params.size).wzxy;
    return array<f32, 4>(radius_of(depths.x), radius_of(depths.y), radius_of(depths.z), radius_of(depths.w));
}

/// What each tile needs, from the distance alone.
@compute @workgroup_size(8, 8)
fn measure(@builtin(global_invocation_id) id: vec3<u32>, @builtin(workgroup_id) tile: vec3<u32>, @builtin(local_invocation_index) place: u32) {
    let radii = four_radii(vec2<i32>(id.xy));
    let low = min(min(radii[0], radii[1]), min(radii[2], radii[3]));
    let high = max(max(radii[0], radii[1]), max(radii[2], radii[3]));
    atomicMax(&tile_near, u32(max(-low, 0.0) * 256.0));
    atomicMax(&tile_far, u32(max(max(high, 0.0), min(-low, 0.49)) * 256.0));
    atomicMax(&tile_least, 65535u - u32(max(low, 0.0) * 256.0));
    workgroupBarrier();
    if place == 0u {
        let found = vec3<f32>(f32(atomicLoad(&tile_near)), f32(atomicLoad(&tile_far)), f32(65535u - atomicLoad(&tile_least))) / 256.0;
        textureStore(out_a, vec2<i32>(tile.xy), vec4<f32>(found, 0.0));
    }
}

/// Between the bright pixels with a disc and those without are some whose disc has a part of the
/// light. They are this part of all, so that no disc appears at once.
const SOFT: f32 = 0.05;

/// The part of its light that a half pixel gives to its disc, when `part` of all become discs.
///
/// The turn of a pixel does not change from frame to frame, and pixels side by side have turns far
/// apart (Jimenez 2014, interleaved gradient noise). All discs with a part of their light would be
/// wrong: each adds too little to a 16-bit float that is bright already. Some GPUs cut the rest of
/// such a sum off, others round it, and up to 5 % of the light got lost or 1.5 % too much came out.
fn part_of_disc(at: vec2<i32>, part: f32) -> f32 {
    let turn = fract(52.9829189 * fract(dot(vec2<f32>(at), vec2<f32>(0.06711056, 0.00583715))));
    return saturate((part * (1.0 + SOFT) - turn) / SOFT);
}

/// What of a half pixel is far above its surroundings becomes one exact disc, and leaves the
/// layer that is gathered.
fn with_disc(at: vec2<i32>, behind: vec4<f32>, radii: array<f32, 4>, limit: f32, around: f32) -> vec4<f32> {
    if behind.a <= 1.0 || grey(behind.rgb) <= limit * 0.25 { return behind; }
    var light = vec3<f32>(0.0);
    var place = vec3<f32>(0.0);
    var radius = 0.0;
    var parts = 0.0;
    for (var i = 0; i < 4; i++) {
        if radii[i] >= 0.0 { parts += 0.25; }
        let pixel = at * 2 + vec2<i32>(i & 1, i >> 1);
        let color = textureLoad(picture, min(pixel, vec2<i32>(params.size) - 1), 0).rgb;
        // Well above the limit, only the light around it stays: what is near cuts only the disc.
        let light_here = max(grey(color), 1e-6);
        let left = mix(limit, min(around, limit), smoothstep(1.0, 2.0, light_here / limit));
        let much = 1.0 - left / light_here;
        if much <= 0.0 || radii[i] < 1.0 { continue; }
        let excess = color * much * 0.25;
        light += excess;
        place += vec3<f32>((vec2<f32>(pixel) + 0.5) * 0.5, 1.0) * grey(excess);
        radius += radii[i] * grey(excess);
    }
    if place.z <= 0.0 { return behind; }
    atomicAdd(&disc_work.wanted, 1u);
    let part = part_of_disc(at, disc_work.part);
    if part <= 0.0 { return behind; }
    let n = atomicAdd(&disc_work.instances, 1u);
    if n >= arrayLength(&discs) { return behind; }
    light *= part;
    radius /= place.z;
    discs[n] = Disc(place.xy / place.z, radius, 0.0, vec4<f32>(light / (3.1416 * radius * radius), 0.0));
    // `behind` is the mean of the pixels behind the focus: not all four beside a near thing.
    return vec4<f32>(max(behind.rgb - light / parts, vec3<f32>(0.0)), behind.a);
}

/// Half size, in two layers.
@compute @workgroup_size(8, 8)
fn halve(@builtin(local_invocation_id) id: vec3<u32>, @builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) place: u32) {
    let tile = listed(0u, group.xy);
    // Work groups past the end of the list still have to reach the barrier.
    let empty = tile.x < 0;
    let at = tile * TILE + vec2<i32>(id.xy);
    var colors: array<vec3<f32>, 4>;
    // One read for the four depths. The order of a gather is turned to that of the loop.
    let radii = four_radii(at);
    var far = -1.0;
    var thin = 1e9;
    var near = 0.0;
    for (var i = 0; i < 4; i++) {
        far = max(far, radii[i]);
        if radii[i] >= 0.5 { thin = min(thin, radii[i]); }
        near = max(near, -radii[i]);
    }
    let least = min(min(radii[0], radii[1]), min(radii[2], radii[3]));
    let alike = max(far, -near) - least < 0.1 && (least >= 0.0 || far < 0.0);
    if alike {
        // One surface: one filtered read is the mean of the four.
        let mean = textureSampleLevel(picture, linear, (vec2<f32>(at) * 2.0 + 1.0) / params.size, 0.0).rgb;
        colors = array<vec3<f32>, 4>(mean, mean, mean, mean);
    } else {
        for (var i = 0; i < 4; i++) {
            colors[i] = textureLoad(picture, min(at * 2 + vec2<i32>(i & 1, i >> 1), vec2<i32>(params.size) - 1), 0).rgb;
        }
    }
    // The nearer of two blurred things: a thin one would be lost, a wide one is in the pixels beside.
    if far >= 0.5 { far = thin; }
    var behind = vec4<f32>(0.0);
    var before = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        if radii[i] >= 0.0 {
            let w = select(0.0, saturate(2.0 - abs(far - radii[i]) / max(1.0, 0.3 * far)), radii[i] >= 0.5 || far < 0.5) + 1e-4;
            behind += vec4<f32>(colors[i], 1.0) * w;
        } else {
            let w = saturate(1.0 - (near + radii[i])) + 1e-4;
            before += vec4<f32>(colors[i], 1.0) * w;
        }
    }
    if before.a > 0.0 { before = vec4<f32>(before.rgb / before.a, max(near, 1e-3)); }
    if behind.a > 0.0 {
        behind = vec4<f32>(behind.rgb / behind.a, max(far, 1e-3));
        // The mean of the logarithm: a small lamp does not change it.
        let light = u32((log2(grey(behind.rgb) + 1e-3) + 12.0) * 256.0);
        atomicAdd(&tile_light, light);
        atomicAdd(&tile_count, 1u);
        atomicMax(&tile_dark, DARKEST - light);
    }
    workgroupBarrier();
    if empty { return; }
    let around = exp2(f32(atomicLoad(&tile_light)) / 256.0 / max(f32(atomicLoad(&tile_count)), 1.0) - 12.0);
    // Beside a near thing a lamp can fill most of a tile, and the mean is then its own light.
    let dark = exp2(f32(DARKEST - atomicLoad(&tile_dark)) / 256.0 - 12.0);
    let limit = clamp(4.0 * around, 2.0, LAMP);
    if all(at < vec2<i32>(params.half_size)) { behind = with_disc(at, behind, radii, limit, dark); }
    textureStore(out_a, at, behind);
    if textureLoad(tiles, tile, 0).a >= NEAR_IN_REACH { textureStore(out_b, at, before); }
}

/// What reaches each tile from the tiles around it, and the lists of the tiles with work.
@compute @workgroup_size(8, 8)
fn widen(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = vec2<i32>(id.xy);
    let last = vec2<i32>(textureDimensions(tiles)) - 1;
    let reach = i32(ceil(params.lens.z / f32(TILE)));
    var near = 0.0;
    var near_beside = false;
    var most = 0.0;
    var least = 1e9;
    for (var i = 0; i < 9; i++) {
        let t = textureLoad(tiles, clamp(at + vec2<i32>(i % 3, i / 3) - 1, vec2<i32>(0), last), 0);
        most = max(most, t.g);
        least = min(least, t.b);
    }
    for (var y = -reach; y <= reach; y++) {
        for (var x = -reach; x <= reach; x++) {
            let r = textureLoad(tiles, clamp(at + vec2<i32>(x, y), vec2<i32>(0), last), 0).r;
            let gap = max(vec2<f32>(abs(vec2<i32>(x, y))) - 1.0, vec2<f32>(0.0)) * f32(TILE);
            if length(gap) <= r + 1.0 { near = max(near, r); }
            if r > NEAR && length(gap) <= r + 9.0 { near_beside = true; }
        }
    }
    // What a tile further out may read here: anything near, and the largest far radius.
    var wide = vec2<f32>(0.0);
    let far_reach = 2 * reach + 1;
    for (var y = -far_reach; y <= far_reach; y++) {
        for (var x = -far_reach; x <= far_reach; x++) {
            wide = max(wide, textureLoad(tiles, clamp(at + vec2<i32>(x, y), vec2<i32>(0), last), 0).rg);
        }
    }
    textureStore(out_a, at, vec4<f32>(near, most, least, wide.g + select(0.0, NEAR_BESIDE, near_beside) + select(0.0, NEAR_IN_REACH, wide.r > NEAR)));
    if any(at > last) { return; }
    if wide.g >= 0.5 || wide.r > NEAR { list(0u, id.xy); }
    if most >= 0.5 || near_beside { list(1u, id.xy); }
}

// Rings of 8, 16, 24 … samples, each for the same area.
fn ring_place(i: i32, rings: f32) -> vec2<f32> {
    return params.turns[i].xy * params.turns[i].z / sqrt(rings * (rings + 1.0));
}

fn rings_for(radius: f32) -> f32 {
    // One sample for each half pixel is enough.
    return clamp(ceil(radius * 0.886 - 0.5), 1.0, params.most_rings);
}

fn count_of(rings: f32) -> f32 {
    return 4.0 * rings * (rings + 1.0);
}

fn gather_far(at: vec2<i32>, own: vec4<f32>) -> vec4<f32> {
    let last = vec2<i32>(params.half_size) - 1;
    let reach = own.a + 0.5;
    let rings = rings_for(reach);
    let ringed = count_of(rings);
    let count = ringed + 1.0;
    // The middle is a sample too.
    let middle = reach * reach / (max(own.a, 0.5) * max(own.a, 0.5)) / count;
    var sum = own.rgb * middle;
    var part = middle;
    for (var i = 0; i < i32(ringed); i++) {
        let offset = ring_place(i, rings) * reach;
        let q = at + vec2<i32>(round(offset));
        if any(q < vec2<i32>(0)) || any(q > last) { continue; }
        let s = textureLoad(far_layer, q, 0);
        let w = saturate(s.a - length(offset) + 0.5) * reach * reach / (max(s.a, 0.5) * max(s.a, 0.5)) / count;
        sum += s.rgb * w;
        part += w;
    }
    let mean = sum / max(part, 1e-4);
    let rest = own.rgb * min(1.0, grey(mean) / max(grey(own.rgb), 1e-6));
    return vec4<f32>(sum / max(part, 1.0) + rest * max(1.0 - part, 0.0), own.a);
}

/// The light around a near thing, for the place that it hides. `plain` is the sum of the samples,
/// `even` a sum in which a sample counts for less the brighter it is, and `logs` the sum of their
/// logarithms. A lamp in the reach of the near thing is not what is behind the whole of it: its own
/// blur says where its light goes. So where the mean is far above what is typical, because of a few
/// bright samples, the even mean takes its place.
fn surroundings(plain: vec4<f32>, even: vec4<f32>, logs: f32) -> vec3<f32> {
    if plain.a == 0.0 { return vec3<f32>(0.0); }
    let mean = plain.rgb / plain.a;
    let typical = exp2(logs / plain.a);
    return mix(mean, even.rgb / even.a, smoothstep(2.0, 6.0, grey(mean) / typical));
}

@compute @workgroup_size(8, 8)
fn gather(@builtin(local_invocation_id) id: vec3<u32>, @builtin(workgroup_id) group: vec3<u32>) {
    let tile_at = listed(1u, group.xy);
    if tile_at.x < 0 { return; }
    let at = tile_at * TILE + vec2<i32>(id.xy);
    let last = vec2<i32>(params.half_size) - 1;
    if any(at > last) { return; }
    let near_about = textureLoad(tiles, tile_at, 0).a % NEAR_IN_REACH >= NEAR_BESIDE;
    let own = textureLoad(far_layer, at, 0);
    var behind = own;
    if own.a >= 0.5 { behind = gather_far(at, own); }
    if !near_about {
        textureStore(out_a, at, behind);
        return;
    }
    let near = textureLoad(near_layer, at, 0);
    let tile = textureSampleLevel(tiles, linear, (vec2<f32>(at) + 0.5) / (f32(TILE) * vec2<f32>(textureDimensions(tiles))), 0.0).r;
    var before = vec4<f32>(0.0);
    if tile >= NEAR {
        let reach = tile + 0.5;
        let rings = rings_for(reach);
        let count = count_of(rings);
        var sum = vec4<f32>(0.0);
        var open = vec4<f32>(0.0);
        var even = vec4<f32>(0.0);
        var logs = 0.0;
        var seen = vec4<f32>(0.0);
        var opaque_part = 0.0;
        var inside = 0.0;
        for (var i = 0; i < i32(count); i++) {
            let offset = ring_place(i, rings) * reach;
            let q = at + vec2<i32>(round(offset));
            if any(q < vec2<i32>(0)) || any(q > last) { continue; }
            inside += 1.0;
            let s = textureLoad(near_layer, q, 0);
            if s.a > 0.0 {
                let w = saturate(s.a - length(offset) + 0.5) * reach * reach / (max(s.a, 0.5) * max(s.a, 0.5));
                sum += vec4<f32>(s.rgb, 1.0) * w;
                opaque_part += w * smoothstep(NEAR, 2.0 * NEAR, s.a);
            }
            if own.a == 0.0 {
                let f = textureLoad(far_layer, q, 0);
                if f.a > 0.0 {
                    let w = saturate(f.a - length(offset) + 0.5) * reach * reach / (max(f.a, 0.5) * max(f.a, 0.5));
                    let light = grey(f.rgb) + 1e-3;
                    open += vec4<f32>(f.rgb, 1.0);
                    even += vec4<f32>(f.rgb, 1.0) / light;
                    logs += log2(light);
                    seen += vec4<f32>(f.rgb, 1.0) * w;
                }
            }
        }
        if sum.a > 0.0 {
            before = vec4<f32>(sum.rgb / sum.a, saturate(opaque_part / max(inside, 1.0)));
        } else if near.a > 0.0 {
            before = vec4<f32>(near.rgb, 0.0);
        }
        // What a near thing hides, from around it.
        if own.a == 0.0 {
            let around = surroundings(open, even, logs);
            let all = max(inside, 1.0);
            // The discs of what is seen go on behind the thing. The rest is like its surroundings,
            // but not brighter than what reaches this place.
            let reached = seen.rgb / max(seen.a, 1e-3);
            let rest = around * min(1.0, grey(reached) / max(grey(around), 1e-6));
            let part = seen.a / all;
            let hidden = mix(around, rest, smoothstep(0.0, 0.25, part)) * max(1.0 - part, 0.0);
            let filled = vec4<f32>(seen.rgb / all / max(part, 1.0) + hidden, 0.0);
            behind = select(vec4<f32>(near.rgb, 0.0), filled, open.a > 0.0);
        }
    }
    textureStore(out_a, at, behind);
    textureStore(out_b, at, before);
}

/// Where the samples of the small blur are.
const TURNS = array<vec2<f32>, 8>(vec2<f32>(0.92, 0.38), vec2<f32>(-0.38, 0.92), vec2<f32>(-0.92, -0.38), vec2<f32>(0.38, -0.92),
    vec2<f32>(0.38, 0.92), vec2<f32>(-0.92, 0.38), vec2<f32>(-0.38, -0.92), vec2<f32>(0.92, -0.38));

/// Together at full size.
@compute @workgroup_size(8, 8)
fn combine(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = vec2<i32>(id.xy);
    let tile = textureLoad(tiles, at / (2 * TILE), 0);
    let near_here = tile.r > NEAR;
    let alike_here = tile.g - tile.b < max(0.5, 0.25 * tile.b);
    if !near_here {
        if tile.g < 0.125 {
            textureStore(out_a, at, textureLoad(picture, at, 0));
            return;
        }
        if tile.b > 1.25 {
            let blurred = textureSampleLevel(far_layer, linear, (vec2<f32>(at) + 0.5) * 0.5 / params.half_size, 0.0).rgb;
            textureStore(out_a, at, vec4<f32>(min(blurred, BRIGHTEST), 1.0));
            return;
        }
    }
    let sharp = textureLoad(picture, at, 0);
    let r = radius_at(at);
    let full = abs(r) * 2.0;
    if !near_here && full < 0.25 {
        textureStore(out_a, at, sharp);
        return;
    }
    let last = vec2<i32>(params.half_size) - 1;
    let place = (vec2<f32>(at) + 0.5) * 0.5 - 0.5;
    let corner = vec2<i32>(floor(place));
    let f = place - floor(place);
    let ws = vec4<f32>((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
    var behind = vec4<f32>(0.0);
    if full > 1.0 || near_here {
        for (var i = 0; i < 4; i++) {
            let q = clamp(corner + vec2<i32>(i & 1, i >> 1), vec2<i32>(0), last);
            let far = textureLoad(far_layer, q, 0);
            let alike = select(1.0, saturate(1.25 - abs(far.a - r) / max(0.5, 0.3 * r)) + 1e-3, r >= 0.0);
            behind += vec4<f32>(min(far.rgb, BRIGHTEST), 1.0) * ws[i] * alike;
        }
    }
    let far_blur = behind.rgb / max(behind.a, 1e-6);

    var color = sharp.rgb;
    if full >= 0.25 {
        let trust = select(0.0, smoothstep(1.0, 2.5, full) * saturate(behind.a * 3.0), r > 0.0);
        if trust < 1.0 {
            var small = vec4<f32>(sharp.rgb, 1.0);
            let reach = min(full, 2.5) * 0.8;
            // Four samples between the pixels do for a radius of one pixel and a half.
            let count = select(8, 4, full < 1.5);
            for (var i = 0; i < count; i++) {
                let q = vec2<f32>(at) + TURNS[i] * reach;
                var w = 1.0;
                if !alike_here { w = saturate(abs(radius_at(vec2<i32>(round(q)))) * 2.0 - reach + 1.0); }
                small += vec4<f32>(textureSampleLevel(picture, linear, (q + 0.5) / params.size, 0.0).rgb, 1.0) * w;
            }
            color = mix(sharp.rgb, small.rgb / small.a, smoothstep(0.0, 1.0, full));
        }
        color = mix(color, far_blur, trust);
    }
    if near_here {
        var cover = 0.0;
        var light = vec4<f32>(0.0);
        for (var i = 0; i < 4; i++) {
            let q = clamp(corner + vec2<i32>(i & 1, i >> 1), vec2<i32>(0), last);
            let near = textureLoad(near_layer, q, 0);
            cover += near.a * ws[i];
            light += vec4<f32>(near.rgb, 1.0) * ws[i] * (near.a + 1e-3) * f32(any(near.rgb > vec3<f32>(0.0)));
        }
        let own = select(0.0, smoothstep(NEAR, 2.0 * NEAR, -r), r < 0.0);
        let there = max(own, cover);
        if there > 0.0 {
            let under = select(color, far_blur, r < 0.0 && own > 0.0);
            color = mix(color, mix(under, light.rgb / max(light.a, 1e-6), saturate(cover / there)), there);
        }
    }
    textureStore(out_a, at, vec4<f32>(color, sharp.a));
}
