// What glows just beside the picture, for bloom (REQ-RND-106, ADR-0187): the light above white
// of glowing bodies in a small picture that is wider than the one of the camera, and before it the
// depth of the bodies that hide them. It follows texture_mapping.wgsl, curvature.wgsl, fog.wgsl,
// glow_beside_seen.wgsl, glow_beside_wide.wgsl and level_change.wgsl.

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

@group(0) @binding(0) var<uniform> wide: Wide;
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
// NOTE: This struct must match LookUniform in look.rs exactly! Only its air is read here.
struct Look {
    bands: array<vec4<f32>, 6>,
    // The optical depth of the air that the surface stands for (rgb), REQ-RND-160
    air: vec4<f32>,
    // The same where it is seen away from the sun (rgb)
    air_away: vec4<f32>,
}
// By the row of a look. All rows are empty in a scene without looks.
@group(0) @binding(7) var<uniform> looks: array<Look, 16>;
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
    // In a buffer of its own, see `Vertex::with_second_coordinates`.
    @location(4) uv1: vec2<f32>,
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
    // Where the same point was in the frame before.
    @location(5) @interpolate(perspective, centroid) before: vec4<f32>,
    // Where the emissive map is read: the second coordinate of the vertex if the map lies
    // there, and the first one otherwise (REQ-ASSET-044).
    @location(6) glow_uv: vec2<f32>,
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

fn mapped_glow_uv(in: VertexInput, row: u32) -> vec2<f32> {
    let mapping = objects[row].texture_mapping;
    let mapped = map_vertex(in.position, in.normal, in.uv, in.tangent, objects[row].model, mapping);
    let second = map_second(mapped, in.uv1, mapping);
    return coordinate_of(mapped.uv, second, u32(objects[row].texture_params.x), SECOND_EMISSIVE);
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

fn glowing_vertex(in: VertexInput, instance: u32) -> VertexOutput {
    let row = visible_rows[instance];
    let middle = enlarged[row].middle;
    let wider = enlarged[row].wider;
    let wider_narrow = enlarged[row].wider_narrow;
    let world = in_the_world(in.position, row);
    let sent = objects[row].emissive_color.xyz * objects[row].metallic_roughness.z;
    // With the air that the look of the body stands for, as its surface has it in the picture.
    let look = looks[(u32(objects[row].texture_params.x) >> 8u) & 15u];
    let eye = camera.camera_position.xyz;
    let seen = fog_with_more(middle, eye, eye, look.air.xyz, look.air_away.xyz).through;

    // Across the line of sight, so that it is a larger picture of the same view of the body.
    let ahead = line_of_sight(middle);
    let off = world - middle;
    let narrow = enlarged[row].narrow * dot(off, enlarged[row].narrow);
    let across = off - ahead * dot(off, ahead) - narrow;

    var out: VertexOutput;
    out.own = clip_of_place(wide.projection, camera.view, camera.camera_position.xyz, world);
    out.before = wide.before * (objects[row].previous_model * vec4<f32>(in.position, 1.0));
    out.clip_position = out.own;
    if max(wider, wider_narrow) > 1.0 {
        // Nothing hides it where it is drawn, as `part_seen` finds that where it is.
        let drawn = world + across * (wider - 1.0) + narrow * (wider_narrow - 1.0);
        out.clip_position = clip_of_place(wide.projection, camera.view, camera.camera_position.xyz, drawn);
        out.clip_position.z = 0.0;
    }
    out.uv = mapped_uv(in, row);
    out.glow_uv = mapped_glow_uv(in, row);
    out.light = sent * camera.exposure.x * seen;
    out.spread = 1.0 / (wider * wider_narrow);
    out.row = row;
    return out;
}

@vertex
fn vs_glow(in: VertexInput, @builtin(instance_index) instance: u32) -> VertexOutput {
    return glowing_vertex(in, instance);
}

@vertex
fn vs_hide(in: VertexInput, @builtin(instance_index) instance: u32) -> VertexOutput {
    let row = visible_rows[instance];
    var out: VertexOutput;
    out.clip_position = clip_of_place(wide.projection, camera.view, camera.camera_position.xyz, in_the_world(in.position, row));
    out.uv = mapped_uv(in, row);
    out.glow_uv = mapped_glow_uv(in, row);
    out.row = row;
    return out;
}

// Whether a pixel is a hole of a masked material, or belongs to the other level of detail while one
// gives way to another.
fn is_hole(row: u32, sampled: f32, pixel: vec2<f32>) -> bool {
    if is_left_to_other_level(objects[row].texture_mapping.w, pixel) {
        return true;
    }
    var alpha = objects[row].base_color.a;
    if (u32(objects[row].texture_params.x) & HAS_BASE_COLOR_TEXTURE) != 0u {
        alpha *= sampled;
    }
    let cutoff = objects[row].texture_params.z;
    return cutoff > 0.0 && alpha < cutoff;
}

struct Glow {
    @location(0) light: vec4<f32>,
    // See `place_of_light`.
    @location(1) place: vec4<f32>,
}

// The light of a body at a pixel, and how much brighter than white it is there. `small_hide` is
// whether a body that is drawn wider may hide it: those are not in the depth of the pass.
fn glow_of(in: VertexOutput, small_hide: bool) -> Glow {
    // Sampled unconditionally, as derivatives need uniform control flow.
    let sampled = textureSample(base_color_texture, base_color_sampler, in.uv).a;
    let picture = textureSample(emissive_texture, emissive_sampler, in.glow_uv).rgb;
    if is_hole(in.row, sampled, in.clip_position.xy) {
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
    light = as_bloom_reads(light, wide.most.x, exposure.x);
    let most = max(light.r, max(light.g, light.b));
    let above_white = max(most - 1.0 / exposure.x, 0.0);
    let shown = light * (above_white / max(most, 0.000001));
    let place = place_of_light(in.own, wide.fresh.yz, in.before, above_white * in.spread * seen, wide.canvas);
    return Glow(vec4<f32>(shown * in.spread, above_white) * seen, place);
}

// Where a solid body is that glows, for the depth of what is seen through: only what is nearer lies
// over it. It is a pixel wider than it is drawn, so that the pixels at its rim, which it covers in part, are not
// covered by what is behind it.
@vertex
fn vs_front(in: VertexInput, @builtin(instance_index) instance: u32) -> VertexOutput {
    var out = glowing_vertex(in, instance);
    let middle = clip_of_place(wide.projection, camera.view, camera.camera_position.xyz, enlarged[out.row].middle);
    let place = out.clip_position.xy / out.clip_position.w;
    let up = vec3<f32>(wide.projection[0].y, wide.projection[1].y, wide.projection[2].y);
    let radius = length(up) * enlarged[out.row].radius / middle.w;
    // From its middle to its side, in pixels. It is drawn at least 6 wide.
    let pixels = max(radius * f32(textureDimensions(small).y) / 2.0, 3.0);
    let around = (place - middle.xy / middle.w) / pixels;
    out.clip_position.x += around.x * out.clip_position.w;
    out.clip_position.y += around.y * out.clip_position.w;
    out.clip_position.z = out.own.z / out.own.w * out.clip_position.w;
    return out;
}

// What a body that is seen through adds to what is behind it, and how much of that it covers (a).
struct Over {
    @location(0) light: vec4<f32>,
    // How bright the picture shows it (r), also where it is drawn wider.
    @location(1) brightness: vec4<f32>,
    // See `place_of_light`.
    @location(2) place: vec4<f32>,
}

// The light of a transparent body at a pixel, as surface/forward.wgsl blends it. White is taken off
// after all are over each other (glow_beside_over.wgsl).
@fragment
fn fs_over(in: VertexOutput) -> Over {
    let sampled = textureSample(base_color_texture, base_color_sampler, in.uv);
    let picture = textureSample(emissive_texture, emissive_sampler, in.glow_uv);
    if is_hole(in.row, sampled.a, in.clip_position.xy) {
        discard;
    }
    let flags = u32(objects[in.row].texture_params.x);
    var color = objects[in.row].base_color;
    if (flags & HAS_BASE_COLOR_TEXTURE) != 0u {
        color *= sampled;
    }
    color = up_to_white(color);
    var light = in.light * color.a;
    let sent = objects[in.row].emissive_color.w;
    var through_pane = abs(sent) * (1.0 - objects[in.row].metallic_roughness.x);
    if (flags & HAS_EMISSIVE_TEXTURE) != 0u {
        light *= picture.rgb;
        through_pane *= select(1.0, picture.a, sent < 0.0);
    }
    // Thin glass lets a part of each colour through (ADR-0154). Here it is the mean of the three.
    through_pane *= dot(color.rgb, vec3<f32>(1.0 / 3.0));
    var seen = 1.0;
    if in.spread < 1.0 {
        seen = part_seen(hiding, in.own, in.own.z / in.own.w, true);
    }
    light = as_bloom_reads(light, wide.most.x, exposure.x);
    let cover = color.a * (1.0 - through_pane) * in.spread * seen;
    let most = max(light.r, max(light.g, light.b));
    let glows = most * in.spread * seen;
    let place = place_of_light(in.own, wide.fresh.yz, in.before, glows, wide.canvas);
    return Over(
        vec4<f32>(light * in.spread * seen, cover), vec4<f32>(most * seen, 0.0, 0.0, cover), place
    );
}

@fragment
fn fs_glow(in: VertexOutput) -> Glow {
    return glow_of(in, false);
}

// For the bodies that a small one may hide. Apart, as the others take longer to draw with a
// shader that can do both.
@fragment
fn fs_glow_behind(in: VertexOutput) -> Glow {
    return glow_of(in, true);
}

@fragment
fn fs_hide_masked(in: VertexOutput) {
    let sampled = textureSample(base_color_texture, base_color_sampler, in.uv).a;
    if is_hole(in.row, sampled, in.clip_position.xy) {
        discard;
    }
}
