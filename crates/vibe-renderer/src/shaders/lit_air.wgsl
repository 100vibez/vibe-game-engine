// Fills the light in the air (ADR-0174, REQ-RND-094): for each column of the volume of the view
// and of the patches, the light that the fog scatters towards the camera on the way from the eye
// to the end of each cell. lights.wgsl, lamp_maps.wgsl, sun_maps.wgsl, fog.wgsl,
// lit_air_places.wgsl, lit_air_ray.wgsl and the versions of the shadows and of the probes are put with it.
//
// How much the fog hides, the light of the sky in it and the light of a sun that nothing stops
// are in closed form (fog.wgsl) and not here. The volume holds what is missing there: the light
// of lamps, and how much more or less light than that of the open sky the probes found around the
// air (rgb, ADR-0190), and how much of the fog the shadows keep the sun from (a). Whoever reads it
// turns the second into light with the phase function of its own ray: near a low sun that
// changes too fast for the columns.
//
// Nothing is kept from the frame before. The light of a lamp falls with the square of the
// distance, so its samples are spread by equal angles seen from the lamp: with t = d tan(a)
// along a ray that passes it at the distance d, dt / (d^2 + t^2) is da / d. The integral of
// 1 / (distance squared) is then exact in each cell, and two samples of the cone, the shadow
// and the fog are enough for the light to be still when the camera moves.

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(0) @binding(1) var<uniform> lighting: LightingUniform;
@group(0) @binding(2) var<storage, read> lamps: array<Lamp>;
@group(0) @binding(3) var<storage, read> lamp_lists: array<u32>;
@group(0) @binding(4) var<uniform> fog: FogParams;
@group(0) @binding(5) var<uniform> lit_air: LitAir;
@group(0) @binding(6) var lit_air_out: texture_storage_3d<rgba16float, write>;

// Samples of a lamp in a cell.
const SAMPLES: u32 = 2u;
// Each look at the shadows of the sun stands for at most this part of the light that a ray of the
// view can take from fog, up to so many looks in a cell. A ray can cross the corner of a beam
// between two looks. That light is there in one frame and not in the next, so it has to be little
// (#1389). In thin fog, and in fog behind much fog, longer ways hold as little.
const SUN_SHARE: f32 = 0.006;
const SUN_PARTS: u32 = 8u;
// At least so many, also in thin fog: a cell with one looks only at the two ends that it shares
// with its neighbours, and misses beams narrower than itself.
const SUN_PARTS_AT_LEAST: u32 = 2u;
// Between two looks that differ by more than this, the edge is searched for by so many halvings.
const SUN_HALVES: u32 = 2u;
const SUN_EDGE: f32 = 0.2;
// Samples of a lamp in a cell of the volume that is as near to it as its patch reaches: there the
// share of the volume goes from 0 to 1 within the cell. A lamp without a patch has as many, so
// that nothing jumps when it gets one.
const NEAR_SAMPLES: u32 = 6u;
// Part of the radius of a patch in which it holds all the light of its lamp.
const PATCH_CORE: f32 = 0.3;

const IN_PATCH: u32 = 1u;
const OUTSIDE_PATCH: u32 = 2u;

/// The light of the sky is in the closed form of the fog.
fn fog_sky_light() -> vec3<f32> {
    return vec3<f32>(0.0);
}

/// A ray of the view.
struct Column {
    start: vec3<f32>,
    direction: vec3<f32>,
    // The fog at the start (`fog_at`)
    fog: vec2<f32>,
}

fn column_at(uv: vec2<f32>) -> Column {
    let ray = air_ray(uv);
    return Column(ray.start, ray.direction, fog_at(ray.start.y));
}

/// The fog at a height: how thick it is, against its base (x), and how much of it is below, in
/// metres as thick as the base (y). The density of a straight way is the difference of the
/// second at its ends over that of their heights, as `fog_mean_density` has it (fog.wgsl).
fn fog_at(height: f32) -> vec2<f32> {
    let falloff = fog.distance_params.z;
    let above = height - fog.distance_params.w;
    if falloff <= 0.0 || above <= 0.0 {
        return vec2<f32>(1.0, above);
    }
    let thickness = exp(-falloff * above);
    return vec2<f32>(thickness, (1.0 - thickness) / falloff);
}

/// The way through the fog between two heights, `length` metres apart, in metres as thick as the
/// base. For heights that are nearly the same the difference would be rounding.
fn way_between(height: f32, there: vec2<f32>, other_height: f32, other: vec2<f32>, length: f32) -> f32 {
    let climb = other_height - height;
    if abs(climb) * max(fog.distance_params.z, 0.01) < 0.01 {
        return 0.5 * (there.x + other.x) * length;
    }
    return (other.y - there.y) / climb * length;
}

/// The way through the fog from the start of a column to a place `distance` metres along it, at
/// `height` with the fog `there`, in metres as thick as the base. The clear distance of the fog
/// holds none (REQ-RND-151).
fn way_along(column: Column, height: f32, there: vec2<f32>, distance: f32) -> f32 {
    let clear = fog_clear_distance();
    if clear <= 0.0 {
        return way_between(column.start.y, column.fog, height, there, distance);
    }
    if distance <= clear {
        return 0.0;
    }
    let foggy_from = column.start.y + column.direction.y * clear;
    return way_between(foggy_from, fog_at(foggy_from), height, there, distance - clear);
}

/// The light of a lamp that the fog sends to the eye from a place `distance` metres along a
/// column, for each part of 1 / (distance to the lamp squared).
fn scattered(lamp: Lamp, lamp_fog: vec2<f32>, column: Column, distance: f32) -> f32 {
    // No fog is there to send it.
    if distance < fog_clear_distance() {
        return 0.0;
    }
    let place = column.start + column.direction * distance;
    let way = place - lamp.position.xyz;
    let from_lamp = max(length(way), 1e-3);
    let ratio = from_lamp / lamp.position.w;
    let left = 1.0 - ratio * ratio;
    if left <= 0.0 {
        return 0.0;
    }
    let cone = spot_light_falloff(way, lamp.direction.xyz, lamp.cone.x, lamp.cone.y);
    if cone <= 0.0 {
        return 0.0;
    }
    let here = fog_at(place.y);
    let way_through = way_along(column, place.y, here, distance)
        + way_between(place.y, here, lamp.position.y, lamp_fog, from_lamp);
    let phase = fog_turned(-dot(column.direction, way) / from_lamp);
    return cone * left * left * lamp_reaches_air(lamp, place) * phase * here.x * exp(-fog.color_density.w * way_through);
}

/// The patch of a lamp: its radius and its share of the light near the lamp, or 0.
fn patch_of(lamp_index: u32) -> vec2<f32> {
    if lamp_index >= 256u {
        return vec2<f32>(0.0);
    }
    let word = lit_air.patch_of_lamp[lamp_index / 16u][(lamp_index / 4u) % 4u];
    let number = (word >> (8u * (lamp_index % 4u))) & 255u;
    if number == 0u {
        return vec2<f32>(0.0);
    }
    let reach = lit_air.patches[number - 1u].reach;
    return vec2<f32>(0.5 * reach.y, reach.z);
}

/// The light of a lamp from one cell of a column, from `begin` to `end` metres away. A patch and
/// the volume share it: what the patch has near the lamp, the volume leaves out.
fn lamp_in_cell(lamp: Lamp, column: Column, begin: f32, end: f32, near: vec2<f32>, part: u32) -> vec3<f32> {
    let to_lamp = lamp.position.xyz - column.start;
    let along = dot(to_lamp, column.direction);
    let beside = to_lamp - along * column.direction;
    let radius = select(lamp.position.w, near.x, part == IN_PATCH);
    let half_square = radius * radius - dot(beside, beside);
    if half_square <= 0.0 {
        return vec3<f32>(0.0);
    }
    let half_way = sqrt(half_square);
    let first = max(begin, along - half_way) - along;
    let last = min(end, along + half_way) - along;
    if last <= first {
        return vec3<f32>(0.0);
    }
    // No light comes from inside the lamp, so its own radius keeps the light of a ray through its
    // middle finite.
    let source = max(lamp.direction.w, 0.01);
    let aside = sqrt(dot(beside, beside) + source * source);
    // The difference of two angles near a right one would be rounding, so it has its own form.
    let low = atan(first / aside);
    let angle = atan2((last - first) * aside, aside * aside + first * last);
    let lamp_fog = fog_at(lamp.position.y);
    let close = LIT_AIR_PATCH_RADIUS * length(to_lamp);
    let is_close = part == OUTSIDE_PATCH && aside < close && first < close && last > -close;
    let samples = select(SAMPLES, NEAR_SAMPLES, is_close);
    var sum = 0.0;
    for (var i = 0u; i < samples; i++) {
        let turn = low + angle * (f32(i) + 0.5) / f32(samples);
        let distance = along + clamp(aside * tan(turn), first, last);
        var share = 1.0;
        if near.x > 0.0 {
            let place = column.start + column.direction * distance;
            let from_lamp = length(place - lamp.position.xyz);
            share = near.y * (1.0 - smoothstep(PATCH_CORE * near.x, near.x, from_lamp));
            share = select(1.0 - share, share, part == IN_PATCH);
        }
        if share > 0.0 {
            sum += share * scattered(lamp, lamp_fog, column, distance);
        }
    }
    let scattering = fog.color_density.xyz * fog.color_density.w;
    return scattering * lamp.color.rgb * (sum / f32(samples) * angle / aside);
}

/// The part of a cell on which shadows keep the sun away, from looks at even distances and
/// a search for the edge between two looks that differ. `share` of the light of the fog comes from
/// the cell.
fn sun_missing(column: Column, begin: f32, end: f32, share: f32) -> f32 {
    let way = sun_way(column.start + column.direction * begin, column.start + column.direction * end);
    let parts = clamp(u32(ceil(share / SUN_SHARE)), SUN_PARTS_AT_LEAST, SUN_PARTS);
    var before = sun_reaches(way, 0.0);
    var reached = 0.0;
    for (var i = 0u; i < parts; i++) {
        let after = sun_reaches(way, f32(i + 1u) / f32(parts));
        var low = 0.0;
        var high = 1.0;
        // Light at one end and shadow at the other: halve the way to the edge between them.
        if abs(after - before) > SUN_EDGE {
            for (var halving = 0u; halving < SUN_HALVES; halving++) {
                let middle = 0.5 * (low + high);
                let there = sun_reaches(way, (f32(i) + middle) / f32(parts));
                if abs(there - before) < abs(there - after) {
                    low = middle;
                } else {
                    high = middle;
                }
            }
        }
        reached += mix(after, before, 0.5 * (low + high));
        before = after;
    }
    return 1.0 - reached / f32(parts);
}

/// The light of the lamps near a cell.
fn lamps_in_cell(column: Column, begin: f32, end: f32) -> vec3<f32> {
    var light = vec3<f32>(0.0);
    let list = lamps_near(column.start + column.direction * (0.5 * (begin + end)));
    for (var i = 0u; i < list.y; i++) {
        let index = lamp_lists[list.x + i];
        light += lamp_in_cell(lamps[index], column, begin, end, patch_of(index), OUTSIDE_PATCH);
    }
    return light;
}

/// The part of its light that comes through the fog from a place `distance` metres along a column.
fn seen_from(column: Column, distance: f32) -> f32 {
    if distance < fog_clear_distance() {
        return 1.0;
    }
    let height = column.start.y + column.direction.y * distance;
    let way = way_along(column, height, fog_at(height), distance);
    return exp(-fog.color_density.w * way);
}

@compute @workgroup_size(8, 8, 1)
fn fill_volume(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(vec2<f32>(id.xy) >= LIT_AIR_CELLS.xy) {
        return;
    }
    let across = (vec2<f32>(id.xy) + 0.5) / LIT_AIR_CELLS.xy;
    let column = column_at(across);
    let has_sun = any(fog.sun_light.xyz > vec3<f32>(0.0));
    let first = u32(lit_air.sky_air.x);
    let end_of_seen = seen_until(id.xy);
    var light = vec3<f32>(0.0);
    var missing = 0.0;
    var begin = 0.0;
    var seen = 1.0;
    for (var slice = 0u; slice < u32(LIT_AIR_CELLS.z); slice++) {
        // Behind the farthest surface nothing reads the air. The cells keep the light before them,
        // so that they never hold that of another frame.
        if begin > end_of_seen {
            textureStore(lit_air_out, vec3<u32>(first + id.x, id.y, slice), vec4<f32>(light, missing));
            continue;
        }
        let part = f32(slice + 1u) / LIT_AIR_CELLS.z;
        let end = lit_air.state.y * part * part;
        light += lamps_in_cell(column, begin, end);
        // The part of the picture that the fog of a cell takes is exact, as in the closed form:
        // so a dark room takes away all of the light that the open sky gave its air.
        let seen_after = seen_from(column, end);
        light += fog.color_density.xyz * (seen - seen_after) * around_air(vec3<u32>(id.xy, slice));
        if has_sun {
            // Metres as thick as the base, seen through the fog before them: exact for a cell that
            // is dark from end to end.
            let foggy_from = clamp(fog_clear_distance(), begin, end);
            missing += sun_missing(column, foggy_from, end, seen - seen_after) * (seen - seen_after) / max(fog.color_density.w, 1e-6);
        }
        seen = seen_after;
        textureStore(lit_air_out, vec3<u32>(first + id.x, id.y, slice), vec4<f32>(light, missing));
        begin = end;
    }
}

@compute @workgroup_size(8, 8, 1)
fn fill_patches(@builtin(global_invocation_id) id: vec3<u32>) {
    let near = lit_air.patches[id.z];
    let across = (vec2<f32>(id.xy) + 0.5) / LIT_AIR_PATCH_CELLS.xy;
    let column = column_at(mix(near.place.xy, near.place.zw, across));
    let lamp = lamps[u32(near.reach.w)];
    let origin = vec3<u32>(lit_air_patch_origin(id.z));
    let length = near.reach.y / LIT_AIR_PATCH_CELLS.z;
    var light = vec3<f32>(0.0);
    for (var slice = 0u; slice < u32(LIT_AIR_PATCH_CELLS.z); slice++) {
        let begin = near.reach.x + f32(slice) * length;
        light += lamp_in_cell(lamp, column, begin, begin + length, vec2<f32>(0.5 * near.reach.y, near.reach.z), IN_PATCH);
        textureStore(lit_air_out, origin + vec3<u32>(id.xy, slice), vec4<f32>(light, 0.0));
    }
}
