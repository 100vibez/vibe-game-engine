// What glows just beside the picture, for bloom (REQ-RND-106, ADR-0187): the light above white
// of glowing bodies in a small picture that is wider than the one of the camera, and before it the
// depth of the bodies that hide them. It follows texture_mapping.wgsl, curvature.wgsl and fog.wgsl.

// NOTE: This struct must match CameraUniformPbr in uniforms.rs exactly!
struct CameraUniform {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    inverse_view_proj: mat4x4<f32>,
    // The factor of the exposure of the camera (x)
    exposure: vec4<f32>,
}

// NOTE: This struct must match ModelUniformPbr in uniforms.rs exactly!
struct ModelUniform {
    model: mat4x4<f32>,
    normal_matrix: mat4x4<f32>,
    base_color: vec4<f32>,
    metallic_roughness: vec4<f32>,
    emissive_color: vec4<f32>,
    texture_params: vec4<f32>,
    // Model matrix of the frame before.
    previous_model: mat4x4<f32>,
    // How the textures are placed: repeats across and down (xy), 1 for box mapping (z).
    texture_mapping: vec4<f32>,
}

const HAS_BASE_COLOR_TEXTURE: u32 = 1u;
const HAS_EMISSIVE_TEXTURE: u32 = 8u;

// From the world to the picture with what is beside it, without the jitter of the smoothing.
@group(0) @binding(0) var<uniform> wide_view_proj: mat4x4<f32>;
@group(0) @binding(1) var<uniform> camera: CameraUniform;
// NOTE: This struct must match Enlarged in bloom/beside.rs exactly!
struct Enlarged {
    middle: vec3<f32>,
    // How many times wider the body is drawn, square to `narrow`.
    wider: f32,
    // The direction in which it is narrowest, and how many times wider it is drawn there.
    narrow: vec3<f32>,
    wider_narrow: f32,
    // The radius of the ball around it.
    radius: f32,
    // How far before a point of it another of its points may be that is read for the first. 0 if
    // it is not drawn wider, as it is not in the depth that is read.
    ahead: f32,
}

// By the row of a glowing body.
@group(0) @binding(2) var<storage, read> enlarged: array<Enlarged>;
@group(0) @binding(3) var<uniform> fog: FogParams;
// Factor for the light from the automatic exposure (x)
@group(0) @binding(4) var<uniform> exposure: vec4<f32>;
// The nearest of all bodies that are drawn as wide as they are.
@group(0) @binding(5) var hiding: texture_depth_multisampled_2d;
// The nearest of those that are drawn wider, where they are and as wide as they are.
@group(0) @binding(6) var small: texture_depth_multisampled_2d;
@group(1) @binding(0) var<storage, read> objects: array<ModelUniform>;
@group(1) @binding(1) var<storage, read> visible_rows: array<u32>;
@group(2) @binding(0) var base_color_texture: texture_2d<f32>;
@group(2) @binding(3) var base_color_sampler: sampler;
@group(2) @binding(4) var emissive_texture: texture_2d<f32>;
@group(2) @binding(8) var emissive_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
}

struct VertexOutput {
    // The same for a body among those that hide and among those that glow.
    @builtin(position) @invariant clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // The light that the body sends out, as the camera receives it through the fog.
    @location(1) @interpolate(flat) light: vec3<f32>,
    // The part of its light that a point of the enlarged body has.
    @location(2) @interpolate(flat) spread: f32,
    @location(3) @interpolate(flat) row: u32,
    // Where the point is that an enlarged body shows here, in the clip space of the wide picture.
    // Taken inside the triangle, as the smallest ones may stand steep to the camera.
    @location(4) @interpolate(perspective, centroid) own: vec4<f32>,
}

// Only the part of the fog that hides a light counts here, not the light of the fog itself.
fn fog_sky_light() -> vec3<f32> {
    return vec3<f32>(0.0);
}

fn mapped_uv(in: VertexInput, row: u32) -> vec2<f32> {
    let model = objects[row].model;
    let mapping = objects[row].texture_mapping;
    return map_vertex(in.position, in.normal, in.uv, in.tangent, model, mapping).uv;
}

// The direction in which the camera looks at a point.
fn line_of_sight(point: vec3<f32>) -> vec3<f32> {
    if camera.projection[3].w == 0.0 {
        return normalize(point - camera.camera_position.xyz);
    }
    return -vec3<f32>(camera.view[0].z, camera.view[1].z, camera.view[2].z);
}

fn in_the_world(position: vec3<f32>, row: u32) -> vec3<f32> {
    return (objects[row].model * vec4<f32>(position, 1.0)).xyz;
}

// The depth before which a small body hides a point of a body: what is nearer than the body itself
// can be there. It is a little less, so that the body does not hide itself where the depth has no
// finer steps.
fn front_of(row: u32, own: vec4<f32>) -> f32 {
    let last = camera.projection[3];
    let steep = camera.projection[2].z;
    let deep = select((last.z - own.z) / steep, own.w, last.w == 0.0);
    let ball = -(camera.view * vec4<f32>(enlarged[row].middle, 1.0)).z - enlarged[row].radius;
    let front = max(max(ball, deep - enlarged[row].ahead), 0.0001);
    return (last.z - steep * front) / select(1.0, front, last.w == 0.0) - 0.00000024;
}

@vertex
fn vs_glow(in: VertexInput, @builtin(instance_index) instance: u32) -> VertexOutput {
    let row = visible_rows[instance];
    let middle = enlarged[row].middle;
    let wider = enlarged[row].wider;
    let wider_narrow = enlarged[row].wider_narrow;
    let world = in_the_world(in.position, row);
    let sent = objects[row].emissive_color.xyz * objects[row].metallic_roughness.z;
    let seen = fog_between(middle, camera.camera_position.xyz).through;

    // Across the line of sight, so that it is a larger picture of the same view of the body.
    let ahead = line_of_sight(middle);
    let off = world - middle;
    let narrow = enlarged[row].narrow * dot(off, enlarged[row].narrow);
    let across = off - ahead * dot(off, ahead) - narrow;

    var out: VertexOutput;
    out.own = wide_view_proj * vec4<f32>(world, 1.0);
    out.clip_position = out.own;
    if max(wider, wider_narrow) > 1.0 {
        // Nothing hides it where it is drawn, as `part_seen` finds that where it is.
        let drawn = world + across * (wider - 1.0) + narrow * (wider_narrow - 1.0);
        out.clip_position = wide_view_proj * vec4<f32>(drawn, 1.0);
        out.clip_position.z = 0.0;
    }
    out.uv = mapped_uv(in, row);
    out.light = sent * camera.exposure.x * seen;
    out.spread = 1.0 / (wider * wider_narrow);
    out.row = row;
    return out;
}

@vertex
fn vs_hide(in: VertexInput, @builtin(instance_index) instance: u32) -> VertexOutput {
    let row = visible_rows[instance];
    var out: VertexOutput;
    out.clip_position = wide_view_proj * vec4<f32>(in_the_world(in.position, row), 1.0);
    out.uv = mapped_uv(in, row);
    out.row = row;
    return out;
}

// Whether a place is a hole of a masked material.
fn is_hole(row: u32, sampled: f32) -> bool {
    var alpha = objects[row].base_color.a;
    if (u32(objects[row].texture_params.x) & HAS_BASE_COLOR_TEXTURE) != 0u {
        alpha *= sampled;
    }
    let cutoff = objects[row].texture_params.z;
    return cutoff > 0.0 && alpha < cutoff;
}

// The places of the four samples from the middle of a pixel, the same on every GPU.
const ACROSS = vec4<f32>(-0.125, 0.375, -0.375, 0.125);
const DOWN = vec4<f32>(-0.375, -0.125, 0.125, 0.375);

// The most by which the depth of a wall changes from one pixel to the next. More is a step from one
// body to another. A wall that is slanted by 80 degrees is 6 times as deep as wide.
fn steepest_wall(depth: f32, lines: f32) -> f32 {
    let pixels = camera.projection[1].y * lines / 2.0;
    let deep = -camera.projection[2].z;
    if camera.projection[3].w == 0.0 {
        return 6.0 * max(deep - depth, 0.0) / pixels;
    }
    return 6.0 * deep / pixels;
}

// How much of the samples of a pixel lets a point be seen, and how much they count: the more, the
// nearer they are to the point, up to one pixel.
//
// A wall is flat, so its depth at the point follows from the samples together. A sample alone would
// be a slanted wall at another depth, and a lamp on it would be partly behind it.
fn seen_past(
    hiders: texture_depth_multisampled_2d, pixel: vec2<f32>, place: vec2<f32>, depth: f32, lines: f32
) -> vec2<f32> {
    let samples = vec4<f32>(
        textureLoad(hiders, vec2<i32>(pixel), 0),
        textureLoad(hiders, vec2<i32>(pixel), 1),
        textureLoad(hiders, vec2<i32>(pixel), 2),
        textureLoad(hiders, vec2<i32>(pixel), 3)
    );
    let right = place.x - pixel.x - 0.5 - ACROSS;
    let below = place.y - pixel.y - 0.5 - DOWN;
    var slope = vec2<f32>(dot(samples, ACROSS), dot(samples, DOWN)) / dot(ACROSS, ACROSS);
    if length(slope) > steepest_wall(dot(samples, vec4<f32>(0.25)), lines) {
        slope = vec2<f32>(0.0);
    }
    let there = samples + slope.x * right + slope.y * below;
    let near = max(1.0 - abs(right), vec4<f32>(0.0)) * max(1.0 - abs(below), vec4<f32>(0.0));
    let seen = select(vec4<f32>(0.0), near, vec4<f32>(depth) <= there);
    return vec2<f32>(dot(seen, vec4<f32>(1.0)), dot(near, vec4<f32>(1.0)));
}

// How much of a point at a depth is seen past the bodies of a picture. At the edge of a wall it is a
// part, so that a lamp comes out from behind it over a distance. `flat_walls` is whether the bodies
// may be walls; those of a few pixels are not.
fn part_seen(
    hiders: texture_depth_multisampled_2d, point: vec4<f32>, depth: f32, flat_walls: bool
) -> f32 {
    let size = vec2<f32>(textureDimensions(hiders));
    // With so many lines every slope is a step. It costs less than to ask at each sample.
    let lines = select(1e20, size.y, flat_walls);
    let place = (point.xy / point.w * vec2<f32>(0.5, -0.5) + 0.5) * size;
    var seen = vec2<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let pixel = floor(place) + vec2<f32>(f32(i % 3), f32(i / 3)) - 1.0;
        let inside = clamp(pixel, vec2<f32>(0.0), size - 1.0);
        seen += seen_past(hiders, inside, place, depth, lines);
    }
    return seen.x / max(seen.y, 0.0001);
}

// The light of a body at a pixel, and how much brighter than white it is there. `small_hide` is
// whether a body that is drawn wider may hide it: those are not in the depth of the pass.
fn glow_of(in: VertexOutput, small_hide: bool) -> vec4<f32> {
    // Sampled unconditionally, as derivatives need uniform control flow.
    let sampled = textureSample(base_color_texture, base_color_sampler, in.uv).a;
    let picture = textureSample(emissive_texture, emissive_sampler, in.uv).rgb;
    if is_hole(in.row, sampled) {
        discard;
    }
    var seen = 1.0;
    if in.spread < 1.0 {
        seen = part_seen(hiding, in.own, in.own.z / in.own.w, true);
    }
    if small_hide {
        seen = min(seen, part_seen(small, in.own, front_of(in.row, in.own), false));
    }
    var light = in.light;
    if (u32(objects[in.row].texture_params.x) & HAS_EMISSIVE_TEXTURE) != 0u {
        light *= picture;
    }
    let most = max(light.r, max(light.g, light.b));
    let above_white = max(most - 1.0 / exposure.x, 0.0);
    let shown = light * (above_white / max(most, 0.000001));
    return vec4<f32>(shown * in.spread, above_white) * seen;
}

@fragment
fn fs_glow(in: VertexOutput) -> @location(0) vec4<f32> {
    return glow_of(in, false);
}

// For the bodies that a small one may hide. Apart, as the others take longer to draw with a
// shader that can do both.
@fragment
fn fs_glow_behind(in: VertexOutput) -> @location(0) vec4<f32> {
    return glow_of(in, true);
}

@fragment
fn fs_hide_masked(in: VertexOutput) {
    let sampled = textureSample(base_color_texture, base_color_sampler, in.uv).a;
    if is_hole(in.row, sampled) {
        discard;
    }
}
