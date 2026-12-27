// Finds the light around the air from the probes (ADR-0190), in the cells of the volume. Larger
// ones leave bands along the walls, and deeper ones mix in the light behind them.
// Joined with lit_air_places.wgsl, lit_air_ray.wgsl, lit_air_seen.wgsl or lit_air_all_seen.wgsl,
// lit_air_surfaces.wgsl, probes_volumes.wgsl, probes_surfaces.wgsl, probe_tables.wgsl, probes.wgsl,
// probe_common.wgsl and octahedral.wgsl. lit_air.wgsl reads it (`lit_air_around.wgsl`).

// NOTE: must match CameraUniformPbr in uniforms.rs.
struct CameraUniform {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    inverse_view_proj: mat4x4<f32>,
    exposure: vec4<f32>,
}

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(0) @binding(1) var<uniform> lit_air: LitAir;
@group(0) @binding(2) var around_out: texture_storage_3d<rgba16float, write>;
@group(0) @binding(3) var<uniform> probe_grids: ProbeGrids;
@group(0) @binding(4) var<storage, read> probe_states: array<ProbeState>;
@group(0) @binding(5) var probe_light: texture_2d_array<f32>;
@group(0) @binding(6) var probe_depth: texture_2d_array<f32>;
@group(0) @binding(7) var probe_sampler: sampler;
@group(0) @binding(8) var<storage, read> probe_tables: ProbeTables;
@group(0) @binding(9) var sky_matt: texture_cube<f32>;
// The light from all sides of each probe (`lit_air_probe_means.wgsl`)
@group(0) @binding(10) var probe_means: texture_2d_array<f32>;

// A place asks the probes from so much nearer to the eye, as a share of the distance between two
// probes. Surfaces do the same (`light_in_cage`): right at a wall the depths of the probes are
// least certain, and the light of the other side comes through.
const TO_VIEWER: f32 = 0.18;

/// How far the air takes its light from the grid at a place (`ProbeReach`, gi/reach.rs).
fn grid_reaches(place: vec3<f32>) -> f32 {
    let fade = lit_air.around_fade.xyz;
    let inside = min((place - lit_air.around_low.xyz) / fade, (lit_air.around_high.xyz - place) / fade);
    let share = clamp(inside, vec3<f32>(0.0), vec3<f32>(1.0));
    return share.x * share.y * share.z;
}

/// The light from all sides at a place in a cage. As `light_in_cage` (probes.wgsl), but with the
/// mean of each probe.
fn light_from_all_sides(cage: ProbeCage, place_in_air: vec3<f32>, to_eye: vec3<f32>) -> ProbeLight {
    let none = vec3<f32>(0.0);
    if probe_grids.dark == 2u {
        return ProbeLight(none, none, 1.0);
    }
    let way = length(to_eye);
    let position = place_in_air + to_eye * min(TO_VIEWER * cage.spacing / max(way, 1e-3), 1.0);
    var place = (position - cage.origin) / cage.spacing;
    if !cage.wraps {
        let first = vec3<f32>(cage.first_cell);
        place = clamp(place, first, first + vec3<f32>(cage.count - 1) - vec3<f32>(1e-3));
    }
    let around = cell_around(cage, place);
    if cage.wraps && around.border <= 0.0 {
        return ProbeLight(none, none, 0.0);
    }
    let depth_size = vec2<f32>(textureDimensions(probe_depth));
    var sum = none;
    var weights = 0.0;
    for (var i = 0; i < 8; i++) {
        let near = probe_of_corner(cage, around, position, position, none, i, depth_size);
        let tile = vec2<u32>(near.index % PROBE_COLUMNS, near.index / PROBE_COLUMNS);
        sum += near.weight * textureLoad(probe_means, tile, cage.layer, 0).rgb;
        weights += near.weight;
    }
    if weights <= 0.0 {
        return ProbeLight(none, none, select(0.0, 1.0, probe_grids.dark != 0u));
    }
    let light = sum * (1.0 / weights * PROBE_LIGHT_UNIT * probe_grids.exposure);
    let trust = select(1.0, clamp(around.border * 2.0, 0.0, 1.0), cage.wraps);
    return ProbeLight(light, light, trust);
}

/// The light around a place from one set of probes, the mean of all directions. As `light_of_set`
/// (probes_volumes.wgsl), but the grid counts only as far as the air reaches.
fn around_from(which: ProbeSet, place: vec3<f32>, to_eye: vec3<f32>, grid_share: f32) -> ProbeLight {
    let count = min(which.grid.volume_count, MAX_PROBE_VOLUMES);
    let covering = covering_volumes(place, which);
    let none = vec3<f32>(0.0);
    var light = none;
    var trust = 0.0;
    for (var i = 0u; i < 2u; i++) {
        let is_grid = covering.chosen[i] == count;
        if is_grid && surface_probes() > 0u {
            let near = surfaces_around_air(which, place, to_eye);
            let share = (1.0 - trust) * near.trust;
            light += share * near.first;
            trust += share;
        }
        let covers = select(covering.weights[i], grid_share, is_grid);
        if covers > 0.0 {
            // The air has no side, so no probe is behind it.
            let cage = cage_of(covering.chosen[i], which);
            let near = light_from_all_sides(cage, place, to_eye);
            let share = (1.0 - trust) * covers * near.trust;
            light += share * near.first;
            trust += share;
        }
        if is_grid || trust >= 1.0 {
            break;
        }
    }
    light = light / max(trust, 1e-6);
    return ProbeLight(light, light, trust);
}

/// What the light around a place in the air has more than that of the open sky, which the closed
/// form of the fog gives it everywhere. Below 0 in a room.
fn around_air(place: vec3<f32>, to_eye: vec3<f32>, sky: vec3<f32>) -> vec3<f32> {
    let grid_share = grid_reaches(place);
    var around = around_from(probes_now(), place, to_eye, grid_share);
    if reads_old_probes() {
        let old = around_from(probes_old(), place, to_eye, grid_share);
        around = mix_probe_light(old, around, probe_grids.weight);
    }
    return around.trust * (around.first - sky);
}

/// The light of the open sky in the fog, as its readers have it.
fn sky_around_air() -> vec3<f32> {
    let up = textureSampleLevel(sky_matt, probe_sampler, vec3<f32>(0.0, 1.0, 0.0), 0.0).rgb;
    let down = textureSampleLevel(sky_matt, probe_sampler, vec3<f32>(0.0, -1.0, 0.0), 0.0).rgb;
    return 0.5 * (up + down);
}

@compute @workgroup_size(8, 8, 1)
fn fill_around(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(vec2<f32>(id.xy) >= LIT_AIR_CELLS.xy) {
        return;
    }
    let ray = air_ray((vec2<f32>(id.xy) + 0.5) / LIT_AIR_CELLS.xy);
    let sky = sky_around_air();
    let seen = seen_until(id.xy);
    for (var slice = 0u; slice < u32(LIT_AIR_CELLS.z); slice++) {
        // The slices grow with the square of their number, as those of the volume.
        let part = f32(slice) / LIT_AIR_CELLS.z;
        let begin = lit_air.state.y * part * part;
        // `fill_volume` reads none of the cells after this one.
        if begin > seen {
            break;
        }
        // The begin of a cell is never behind the surface that a reader of the cell is on. Its
        // middle can be, and brings the light behind a wall to the front of it. A column does not
        // stop at its own surface: readers mix the columns side by side, and beside the outline of
        // a door the dark of the room would come into the bright air behind it, all at once.
        let way = ray.direction * begin;
        let place = ray.start + way;
        textureStore(around_out, vec3<u32>(id.xy, slice), vec4<f32>(around_air(place, -way, sky), 0.0));
    }
}
