// GBuffer pass shader
//
// Outputs view-space normals, roughness and reflectance for screen-space
// effects (SSAO, SSR), using the same material textures as the opaque pass.
// Runs as part of the depth prepass with MRT (Multiple Render Targets).

// NOTE: This struct must match CameraUniformPbr in uniforms.rs exactly!
struct CameraUniform {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    inverse_view_proj: mat4x4<f32>,
    // The factor of the exposure of the camera (x), and the rows of the looks that the
    // G-buffer leaves out, as bits (z). Not 0 where materials are left out of the reflections
    // of the screen (w).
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
    // How the textures are placed: repeats across and down (xy), 1 for box mapping (z). The
    // clear coat (w, `row_coat`).
    texture_mapping: vec4<f32>,
}

const HAS_BASE_COLOR_TEXTURE: u32 = 1u;
const HAS_METALLIC_ROUGHNESS_TEXTURE: u32 = 2u;
const HAS_NORMAL_TEXTURE: u32 = 4u;
const HAS_EMISSIVE_TEXTURE: u32 = 8u;
const HAS_OCCLUSION_TEXTURE: u32 = 16u;
const SKIP_SCREEN_REFLECTIONS: u32 = 262144u;

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(1) @binding(0) var<storage, read> objects: array<ModelUniform>;
// Rows of the objects that this view sees, by instance.
@group(1) @binding(1) var<storage, read> visible_rows: array<u32>;
@group(2) @binding(0) var base_color_texture: texture_2d<f32>;
@group(2) @binding(1) var metallic_roughness_texture: texture_2d<f32>;
@group(2) @binding(2) var normal_texture: texture_2d<f32>;
@group(2) @binding(3) var base_color_sampler: sampler;
@group(2) @binding(4) var emissive_texture: texture_2d<f32>;
@group(2) @binding(5) var occlusion_texture: texture_2d<f32>;
@group(2) @binding(6) var metallic_roughness_sampler: sampler;
@group(2) @binding(7) var normal_sampler: sampler;
@group(2) @binding(8) var emissive_sampler: sampler;
@group(2) @binding(9) var occlusion_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
    // In a buffer of its own, see `Vertex::with_second_coordinates`.
    @location(4) uv1: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) world_tangent: vec3<f32>,
    @location(2) bitangent_sign: f32,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) row: u32,
    @location(5) uv1: vec2<f32>,
}

struct GBufferOutput {
    // Normals with and without the normal map, unfolded, in view space. The second one carries a
    // mark where the reflections of the screen leave the surface out, see `with_left_out`.
    @location(0) normals: vec4<f32>,
    // Roughness (x), and F0 colour (yzw) or the clear coat (yz), see `reflectance_of`
    @location(1) reflectance: vec4<f32>,
    // Base colour (rgb) and metallic (a). Only for deferred lighting, like the next one.
    @location(2) base_color: vec4<f32>,
    // Light that the surface sends out (rgb), and occlusion of the material with the row of
    // its look (a). For a thin surface the share of the light that it passes (rgb), and the
    // same number with a minus sign (a), which marks it (REQ-RND-154).
    @location(3) emissive: vec4<f32>,
}

/// What a surface shows before it is written, which layers of ground can change (REQ-RND-167).
struct Ground {
    colour: vec3<f32>,
    roughness: f32,
    normal: vec3<f32>,
    occlusion: f32,
}

/// The occlusion of a material with the row of its look (ADR-0218): the whole part of the
/// number is the row, the rest the occlusion. A material without a look keeps its occlusion as
/// it is. So does one whose look is left out: a look without bands whose air does not count
/// says nothing to the pass that lights all pixels at once (REQ-RND-160, `rows_left_out` in
/// look/in_effect.rs). The G-buffer has no room for a picture of the looks: its four pictures
/// fill the 32 bytes a pixel that every device gives.
fn with_look(occlusion: f32, look: u32) -> f32 {
    let left_out = (u32(camera.exposure.z) >> look) & 1u;
    if look == 0u || left_out == 1u {
        return occlusion;
    }
    // The smallest step of a half float below 16 is 1 / 128.
    return f32(look) + clamp(occlusion, 1.0 / 128.0, 1.0);
}

fn to_view(direction: vec3<f32>) -> vec3<f32> {
    return (camera.view * vec4<f32>(direction, 0.0)).xyz;
}

@vertex
fn vs_main(in: VertexInput, @builtin(instance_index) instance: u32) -> VertexOutput {
    var out: VertexOutput;
    let row = visible_rows[instance];
    let world_position = objects[row].model * vec4<f32>(in.position, 1.0);
    out.clip_position = camera.view_proj * world_position;
    out.world_normal = normalize((objects[row].normal_matrix * vec4<f32>(in.normal, 0.0)).xyz);
    let model = objects[row].model;
    let mapped = map_vertex(in.position, in.normal, in.uv, in.tangent, model, objects[row].texture_mapping);
    out.world_tangent = normalize((model * vec4<f32>(mapped.tangent.xyz, 0.0)).xyz);
    out.bitangent_sign = mapped.tangent.w;
    out.uv = mapped.uv;
    out.uv1 = map_second(mapped, in.uv1, objects[row].texture_mapping);
    out.row = row;
    return out;
}

@fragment
fn fs_main(in: VertexOutput, @builtin(front_facing) is_front: bool) -> GBufferOutput {
    return surface_of(in, is_front);
}

/// Level water, which its own pass lights and gives its mirrored picture. Its depth and its normal
/// are those of a solid surface.
@fragment
fn fs_water(in: VertexOutput, @builtin(front_facing) is_front: bool) -> GBufferOutput {
    var out = surface_of(in, is_front);
    // The roughest surface, for whoever reads this picture.
    out.reflectance = vec4<f32>(1.0, 0.0, 0.0, 0.0);
    // A mark that no material can have: a thin surface ends at -16, the last row of the looks.
    out.emissive = vec4<f32>(0.0, 0.0, 0.0, -32.0);
    return out;
}

fn surface_of(in: VertexOutput, is_front: bool) -> GBufferOutput {
    let model = objects[in.row];
    let flags = u32(model.texture_params.x);

    // Sampled unconditionally, as derivatives need uniform control flow.
    // Unset textures are 1x1 fallbacks.
    place_reads(in.uv);
    let color_sample = read_map(base_color_texture, base_color_sampler, in.uv);
    let surface_uv = coordinate_of(in.uv, in.uv1, flags, SECOND_METALLIC_ROUGHNESS);
    let normal_uv = coordinate_of(in.uv, in.uv1, flags, SECOND_NORMAL);
    let emissive_uv = coordinate_of(in.uv, in.uv1, flags, SECOND_EMISSIVE);
    let occlusion_uv = coordinate_of(in.uv, in.uv1, flags, SECOND_OCCLUSION);
    let surface_sample = read_map(metallic_roughness_texture, metallic_roughness_sampler, surface_uv);
    let mapped = read_normal(normal_texture, normal_sampler, normal_uv, flags);
    let emissive_sample = read_map(emissive_texture, emissive_sampler, emissive_uv);
    let occlusion_sample = read_map(occlusion_texture, occlusion_sampler, occlusion_uv).rgb;
    let curvature = curvature_spread(normalize(in.world_normal), model.texture_params.w);

    let weight = ground_weight(in.uv);
    var base_color = ground_colour(model.base_color, in.uv, model.texture_mapping.z, weight);
    if (flags & HAS_BASE_COLOR_TEXTURE) != 0u {
        base_color = base_color * color_sample;
    }
    base_color = up_to_white(base_color);
    let alpha_cutoff = model.texture_params.z;
    if alpha_cutoff > 0.0 && base_color.a < alpha_cutoff {
        discard;
    }
    if is_left_to_other_level(model.texture_mapping.w, in.clip_position.xy) {
        discard;
    }

    var metallic = model.metallic_roughness.x;
    var roughness = model.metallic_roughness.y;
    if (flags & HAS_METALLIC_ROUGHNESS_TEXTURE) != 0u {
        roughness = roughness * surface_sample.r;
        metallic = metallic * surface_sample.g;
    }

    let flat_normal = normalize(in.world_normal);
    var normal = flat_normal;
    if (flags & HAS_NORMAL_TEXTURE) != 0u {
        let tangent = normalize(in.world_tangent);
        let bitangent = cross(normal, tangent) * in.bitangent_sign;
        let z = sqrt(max(1.0 - dot(mapped, mapped), 0.0));
        let scaled = vec3<f32>(mapped * model.metallic_roughness.w, z);
        normal = normalize(mat3x3<f32>(tangent, bitangent, normal) * scaled);
    }
    // The back of a double-sided surface has the normals turned around.
    let side = select(-1.0, 1.0, is_front);

    // A luminance, stored with the exposure of the camera so that bright glows fit.
    var emissive = model.emissive_color.xyz * model.metallic_roughness.z * camera.exposure.x;
    if (flags & HAS_EMISSIVE_TEXTURE) != 0u {
        emissive *= emissive_sample.rgb;
    }
    var occlusion = 1.0;
    if (flags & HAS_OCCLUSION_TEXTURE) != 0u {
        occlusion = mix(1.0, occlusion_sample.r, model.texture_params.y);
    }

    let baked = Ground(base_color.rgb, roughness, normal, occlusion);
    let ground = on_ground(baked, in, flat_normal, model.base_color.rgb);
    base_color = vec4<f32>(ground.colour, base_color.a);
    roughness = widened_roughness(ground.roughness, curvature);
    normal = ground.normal;
    occlusion = ground.occlusion;

    var out: GBufferOutput;
    out.normals = vec4<f32>(
        oct_encode(to_view(normal * side)),
        oct_encode(to_view(flat_normal * side)),
    );
    if (flags & SKIP_SCREEN_REFLECTIONS) != 0u && camera.exposure.w != 0.0 {
        out.normals = vec4<f32>(out.normals.xy, with_left_out(out.normals.zw));
    }
    var coat = coat_with_picture(row_coat(model.texture_mapping.w), occlusion_sample, flags);
    coat = widened_coat(coat, curvature);
    let viewer = viewer_of(in) * side;
    let cosines = saturate(vec2<f32>(dot(normal, viewer), dot(flat_normal, viewer)));
    out.reflectance = reflectance_of(roughness, base_color.rgb, metallic, coat, cosines);
    // Stagger the three rounding boundaries in the eight-bit sRGB buffer. Otherwise
    // a tiny change of grey can step all three channels at once (ADR-0155).
    var colour = base_color.rgb;
    if model.texture_mapping.z > 1.5 {
        let stagger = 0.003 * weight;
        colour += colour * vec3<f32>(stagger, 0.0, -stagger);
    }
    out.base_color = vec4<f32>(colour, metallic);
    // A minus sign marks a thin surface, so no other has one, whatever its occlusion.
    let packed = max(with_look(occlusion, (flags >> 8u) & 15u), 0.0);
    out.emissive = vec4<f32>(emissive, packed);
    if (flags & IS_THIN) != 0u {
        // Never zero, so that the sign is kept, and never the mark of the water.
        let through = light_through(model.emissive_color.xyz, emissive_sample, flags);
        out.emissive = vec4<f32>(through, -clamp(packed, 1.0 / 128.0, 16.0));
    }
    return out;
}
