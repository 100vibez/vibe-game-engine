// The light of the probes at each pixel of the G-buffer, for a frame whose scene has volumes
// of probes (ADR-0119). The surface shader reads the result with one load, so that the loop
// over the volumes and the reading of two sets of eight probes stay out of it.
//
// The probes are read at every second pixel in each direction, a sample, and `upsample`
// brings the samples to each pixel with weights for its plane and its normal: the light of
// probes changes slowly over a surface, and reading it at each pixel costs as much as the
// rest of the lighting of a pixel.
//
// Three entry points read the samples one after the other, and each reads at most one set of
// eight probes with a cage that the compiler knows: the first volume of a sample, the second
// one, and the grid for what the volumes leave. In a scene with probes at its surfaces
// (ADR-0191), `surfaces` reads them before the grid. One kernel that could read either needs so
// many registers that it runs a third slower, also for a sample that reads the grid alone.
//
// `probes_volumes.wgsl`, `probes_surfaces.wgsl`, `probe_tables.wgsl`, `probes.wgsl`,
// `probe_common.wgsl` and `octahedral.wgsl` are added to the end.

// The same as `CameraUniform` of `lights.wgsl`.
struct CameraUniform {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    inverse_view_proj: mat4x4<f32>,
    exposure: vec4<f32>,
}

// The light of each pixel so far, in three words: the first and the second light (each the
// sum of the lights read times their shares, `pack_rgb9e5`), and the sum of the shares with
// whether a second volume covers the pixel (`pack2x16float`).
struct VolumeLight {
    // Pixels in a row and in a column.
    width: u32,
    height: u32,
    words: array<u32>,
}

@group(0) @binding(0) var<uniform> camera: CameraUniform;
// Normals with and without the normal map, unfolded, in view space.
@group(0) @binding(1) var gbuffer_normals: texture_2d<f32>;
@group(0) @binding(2) var gbuffer_depth: texture_depth_2d;
@group(0) @binding(3) var<storage, read_write> volume_light: VolumeLight;
// The same for the samples, at every second pixel in each direction.
@group(0) @binding(4) var<storage, read_write> samples: VolumeLight;
@group(1) @binding(0) var<uniform> probe_grids: ProbeGrids;
@group(1) @binding(1) var<storage, read> probe_states: array<ProbeState>;
@group(1) @binding(2) var probe_light: texture_2d_array<f32>;
@group(1) @binding(3) var probe_depth: texture_2d_array<f32>;
@group(1) @binding(4) var probe_sampler: sampler;
@group(1) @binding(5) var<storage, read> probe_tables: ProbeTables;
// The volumes, read once for each workgroup: from a buffer, each pixel would wait for them.
// Those of the probes being measured, then those of the copy (ADR-0140).
var<workgroup> probe_volumes: array<ProbeVolume, 16>;

fn volume_at(v: u32) -> ProbeVolume {
    return probe_volumes[v];
}

// Whether the entry points read the copy that the picture passes from, into the second half
// of the samples, rather than the probes being measured (ADR-0140). `upsample` mixes the two.
override PROBE_SET_OLD: bool = false;

/// The set of probes that the entry points read.
fn reading() -> ProbeSet {
    if PROBE_SET_OLD {
        return probes_old();
    }
    return probes_now();
}

/// What the probes are asked for at a pixel, as the deferred lighting asks for it.
struct Asked {
    position: vec3<f32>,
    flat_normal: vec3<f32>,
    viewer: vec3<f32>,
    first: vec2<f32>,
    second: vec2<f32>,
    both: bool,
}

/// A direction from view space in the world, as `to_world` of `surface/deferred.wgsl`.
fn to_world(direction: vec3<f32>) -> vec3<f32> {
    return normalize((vec4<f32>(direction, 0.0) * camera.view).xyz);
}

/// The direction towards the viewer, as `toward_viewer` of `surface/shared.wgsl`.
fn toward_viewer(position: vec3<f32>) -> vec3<f32> {
    if camera.projection[3].w != 0.0 {
        return normalize(vec3<f32>(camera.view[0].z, camera.view[1].z, camera.view[2].z));
    }
    return normalize(camera.camera_position.xyz - position);
}

/// The place in the world of a depth at a place of the picture, which goes from -1 to 1.
///
/// It is counted from the camera and not from the origin of the world. The inverse of the whole
/// matrix loses centimetres in 32 bits where the camera is hundreds of metres from the origin.
fn place_of_depth(ndc: vec2<f32>, depth: f32) -> vec3<f32> {
    // Local only: VIBE_PLACE=old is the way of before.
    if camera.exposure.w > 0.5 {
        let world = camera.inverse_view_proj * vec4<f32>(ndc, depth, 1.0);
        return world.xyz / world.w;
    }
    let lens = camera.projection;
    let z = (lens[3].z - depth * lens[3].w) / (depth * lens[2].w - lens[2].z);
    let clip = ndc * (lens[2].w * z + lens[3].w);
    let across = (clip - lens[2].xy * z - lens[3].xy) / vec2<f32>(lens[0].x, lens[1].y);
    return camera.camera_position.xyz + (vec4<f32>(across, z, 0.0) * camera.view).xyz;
}

/// What the deferred lighting asks the probes at `pixel`, of a depth that is not the sky's.
fn asked_at(pixel: vec2<u32>, depth: f32) -> Asked {
    let size = textureDimensions(gbuffer_depth);
    let uv = (vec2<f32>(pixel) + 0.5) / vec2<f32>(size);
    let position = place_of_depth(vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0), depth);
    let normals = textureLoad(gbuffer_normals, vec2<i32>(pixel), 0);
    let normal = to_world(oct_decode(normals.xy));
    let viewer = toward_viewer(position);
    let reflected = reflect(-viewer, normal);
    let flat_normal = to_world(oct_decode(normals.zw));
    let both = any(normal != reflected);
    return Asked(position, flat_normal, viewer, oct_encode(normal), oct_encode(reflected), both);
}

/// The light of a pixel so far, and whether a second volume covers it.
struct SoFar {
    light: ProbeLight,
    second: bool,
}

fn read_light(taken: u32) -> SoFar {
    let first = unpack_rgb9e5(samples.words[taken * 3u]);
    let second = unpack_rgb9e5(samples.words[taken * 3u + 1u]);
    let rest = unpack2x16float(samples.words[taken * 3u + 2u]);
    return SoFar(ProbeLight(first, second, rest.x), rest.y > 0.0);
}

fn write_light(taken: u32, light: ProbeLight, second: bool) {
    samples.words[taken * 3u] = pack_rgb9e5(light.first);
    samples.words[taken * 3u + 1u] = pack_rgb9e5(light.second);
    let rest = vec2<f32>(light.trust, select(0.0, 1.0, second));
    samples.words[taken * 3u + 2u] = pack2x16float(rest);
}

/// Adds `light` with the share `share` to the light of the pixel so far.
fn add_light(pixel: u32, so_far: SoFar, light: ProbeLight, share: f32) {
    let first = so_far.light.first + share * light.first;
    let second = so_far.light.second + share * light.second;
    let trust = so_far.light.trust + share;
    write_light(pixel, ProbeLight(first, second, trust), so_far.second);
}

/// Reads the volumes of the set being read into the memory of the workgroup, at their places in
/// the buffer. The copy's are read only by the pipelines of the copy, while the picture passes.
fn read_volumes(local: u32) {
    let at = reading().volumes + local;
    if local < MAX_PROBE_VOLUMES {
        probe_volumes[at] = probe_tables.volumes[at];
    }
    workgroupBarrier();
}

fn volumes() -> u32 {
    return min(reading().grid.volume_count, MAX_PROBE_VOLUMES);
}

/// The pixel of a sample, and the index of the sample. `None` outside of the picture.
struct Sample {
    pixel: vec2<u32>,
    index: u32,
    inside: bool,
}

fn sample_of(id: vec3<u32>) -> Sample {
    let pixel = id.xy * 2u;
    let inside = all(pixel < textureDimensions(gbuffer_depth));
    let half = select(0u, samples.width * samples.height, PROBE_SET_OLD);
    return Sample(pixel, half + id.y * samples.width + id.x, inside);
}

/// The first volume that covers each sample. It writes every sample of the picture, and
/// whether a second volume covers it.
@compute @workgroup_size(8, 8)
fn first_volume(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(local_invocation_index) local: u32,
) {
    read_volumes(local);
    let taken = sample_of(id);
    if !taken.inside {
        return;
    }
    let none = ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    let depth = textureLoad(gbuffer_depth, vec2<i32>(taken.pixel), 0);
    if depth >= 1.0 {
        write_light(taken.index, none, false);
        return;
    }
    let asked = asked_at(taken.pixel, depth);
    let which = reading();
    let covering = covering_volumes(asked.position, which);
    if covering.chosen.x >= volumes() {
        write_light(taken.index, none, false);
        return;
    }
    let cage = volume_cage(probe_volumes[which.volumes + covering.chosen.x], which);
    let light = light_in_cage(cage, asked.position, asked.flat_normal, asked.viewer, asked.first, asked.second, asked.both);
    let second = SoFar(none, covering.chosen.y < volumes());
    add_light(taken.index, second, light, covering.weights.x * light.trust);
}

/// The second volume, where two cover a sample and the first leaves room.
@compute @workgroup_size(8, 8)
fn second_volume(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(local_invocation_index) local: u32,
) {
    read_volumes(local);
    let taken = sample_of(id);
    if !taken.inside {
        return;
    }
    let so_far = read_light(taken.index);
    if !so_far.second || so_far.light.trust >= 1.0 {
        return;
    }
    let asked = asked_at(taken.pixel, textureLoad(gbuffer_depth, vec2<i32>(taken.pixel), 0));
    let which = reading();
    let covering = covering_volumes(asked.position, which);
    let cage = volume_cage(probe_volumes[which.volumes + covering.chosen.y], which);
    let light = light_in_cage(cage, asked.position, asked.flat_normal, asked.viewer, asked.first, asked.second, asked.both);
    add_light(taken.index, so_far, light, (1.0 - so_far.light.trust) * covering.weights.y * light.trust);
}

/// The probes at surfaces, for what the volumes leave of a sample.
@compute @workgroup_size(8, 8)
fn surfaces(@builtin(global_invocation_id) id: vec3<u32>) {
    let taken = sample_of(id);
    if !taken.inside {
        return;
    }
    let so_far = read_light(taken.index);
    let depth = textureLoad(gbuffer_depth, vec2<i32>(taken.pixel), 0);
    if so_far.light.trust >= 1.0 || depth >= 1.0 {
        return;
    }
    let asked = asked_at(taken.pixel, depth);
    let light = AskedLight(asked.position, asked.flat_normal, asked.viewer, asked.first, asked.second, asked.both);
    write_light(taken.index, add_surface_light(so_far.light, reading(), light), so_far.second);
}

/// The grid, for what the volumes leave of a sample that no second volume covers.
@compute @workgroup_size(8, 8)
fn grid(@builtin(global_invocation_id) id: vec3<u32>) {
    let taken = sample_of(id);
    if !taken.inside {
        return;
    }
    let so_far = read_light(taken.index);
    if so_far.second || so_far.light.trust >= 1.0 {
        return;
    }
    let depth = textureLoad(gbuffer_depth, vec2<i32>(taken.pixel), 0);
    if depth >= 1.0 {
        return;
    }
    let asked = asked_at(taken.pixel, depth);
    let light = light_in_cage(grid_cage(reading()), asked.position, asked.flat_normal, asked.viewer, asked.first, asked.second, asked.both);
    add_light(taken.index, so_far, light, (1.0 - so_far.light.trust) * light.trust);
}

/// Where a pixel is in the world, and the normal of its surface without the normal map.
struct Surface {
    position: vec3<f32>,
    normal: vec3<f32>,
    // Whether the pixel shows a surface, and not the sky.
    solid: bool,
}

fn surface_at(pixel: vec2<u32>) -> Surface {
    let depth = textureLoad(gbuffer_depth, vec2<i32>(pixel), 0);
    let size = textureDimensions(gbuffer_depth);
    let uv = (vec2<f32>(pixel) + 0.5) / vec2<f32>(size);
    let normal = to_world(oct_decode(textureLoad(gbuffer_normals, vec2<i32>(pixel), 0).zw));
    return Surface(place_of_depth(vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0), depth), normal, depth < 1.0);
}

/// How much a sample counts for a pixel, apart from how close it is: little when it lies off
/// the plane of the pixel's surface, or on a surface that faces another way.
fn likeness(pixel: Surface, taken: Surface) -> f32 {
    if !taken.solid {
        return 0.0;
    }
    let away = distance(camera.camera_position.xyz, pixel.position);
    let off_plane = abs(dot(pixel.normal, taken.position - pixel.position)) / (0.01 * away + 0.01);
    let facing = max(dot(pixel.normal, taken.normal), 0.0);
    let facing2 = facing * facing;
    return facing2 * facing2 * facing2 * facing2 / (1.0 + off_plane * off_plane);
}

/// Samples along each side of those that the pixels of a workgroup read: one for every second
/// pixel, and one more.
const NEAR_SIDE: u32 = 5;

/// A sample with its surface, and its light from the probes being measured and from the copy.
struct NearSample {
    surface: Surface,
    now: ProbeLight,
    old: ProbeLight,
}

// The samples around the pixels of the workgroup, found once: each is read by up to nine pixels.
var<workgroup> near_samples: array<NearSample, 25>;

/// Finds the sample `local` of those that the pixels of the workgroup `group` read.
fn find_near_sample(group: vec2<u32>, local: u32, mixing: bool) {
    if local < NEAR_SIDE * NEAR_SIDE {
        let last = (textureDimensions(gbuffer_depth) - 1u) / 2u;
        let step = vec2<u32>(local % NEAR_SIDE, local / NEAR_SIDE);
        let at = min(group * 4u + step, last);
        let index = at.y * samples.width + at.x;
        near_samples[local].surface = surface_at(at * 2u);
        near_samples[local].now = read_light(index).light;
        if mixing {
            near_samples[local].old = read_light(samples.width * samples.height + index).light;
        }
    }
    workgroupBarrier();
}

/// The light of the probes at each pixel, from the samples around it: one, two or four, for a
/// pixel on a sample, between two and between four.
@compute @workgroup_size(8, 8)
fn upsample(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) inside: vec3<u32>,
    @builtin(local_invocation_index) local: u32,
) {
    let mixing = reads_old_probes();
    find_near_sample(group.xy, local, mixing);
    let size = textureDimensions(gbuffer_depth);
    if any(id.xy >= size) {
        return;
    }
    let pixel = surface_at(id.xy);
    let taken = take_near(pixel, inside.xy, mixing);
    let scale = 1.0 / max(taken.total, 1e-6);
    let now = taken.now;
    var light = ProbeLight(now.first * scale, now.second * scale, now.trust * scale);
    if mixing {
        let old = taken.old;
        let copy = ProbeLight(old.first * scale, old.second * scale, old.trust * scale);
        light = mix_shared_probe_light(copy, light, probe_grids.weight);
    }
    let index = (id.y * volume_light.width + id.x) * 3u;
    volume_light.words[index] = pack_rgb9e5(light.first);
    volume_light.words[index + 1u] = pack_rgb9e5(light.second);
    volume_light.words[index + 2u] = pack2x16float(vec2<f32>(light.trust, 0.0));
}

/// Sums of the samples around a pixel, each times its weight, and the sum of the weights.
struct Taken {
    now: ProbeLight,
    old: ProbeLight,
    total: f32,
}

/// Adds a sample times `weight`.
fn add_taken(sum: Taken, near: u32, weight: f32, mixing: bool) -> Taken {
    var next = sum;
    next.now = add_weighted(sum.now, near_samples[near].now, weight);
    if mixing {
        next.old = add_weighted(sum.old, near_samples[near].old, weight);
    }
    next.total += weight;
    return next;
}

fn add_weighted(sum: ProbeLight, light: ProbeLight, weight: f32) -> ProbeLight {
    return ProbeLight(sum.first + weight * light.first, sum.second + weight * light.second, sum.trust + weight * light.trust);
}

/// The samples around the pixel `inside` of the workgroup, each by its closeness and likeness.
fn take_near(pixel: Surface, inside: vec2<u32>, mixing: bool) -> Taken {
    let nothing = ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    let none = Taken(nothing, nothing, 0.0);
    if !pixel.solid {
        return none;
    }
    let first = (inside.y / 2u) * NEAR_SIDE + inside.x / 2u;
    let odd = inside % 2u;
    let close = 1.0 / f32((1u + odd.x) * (1u + odd.y));
    var sum = none;
    for (var y = 0u; y <= odd.y; y = y + 1u) {
        for (var x = 0u; x <= odd.x; x = x + 1u) {
            let near = first + y * NEAR_SIDE + x;
            let weight = close * likeness(pixel, near_samples[near].surface);
            sum = add_taken(sum, near, weight, mixing);
        }
    }
    if sum.total < 1e-4 {
        return add_taken(none, likest(pixel, first), 1.0, mixing);
    }
    return sum;
}

/// The likest of the four samples around a pixel, for one that none of those it reads is like.
fn likest(pixel: Surface, first: u32) -> u32 {
    var chosen = first;
    var most = 0.0;
    for (var corner = 0u; corner < 4u; corner = corner + 1u) {
        let near = first + (corner >> 1u) * NEAR_SIDE + (corner & 1u);
        let like = likeness(pixel, near_samples[near].surface);
        if like > most {
            chosen = near;
            most = like;
        }
    }
    return chosen;
}
