// The entry points that draw objects: solid ones (`fs_solid`) and transparent ones
// (`fs_main`), with the vertex shader and the textures of their materials.

// Group 2: Model/Material data
struct ModelUniform {
    model: mat4x4<f32>,
    normal_matrix: mat4x4<f32>,  // Inverse transpose of model matrix for normals
    base_color: vec4<f32>,
    // metallic (x), roughness (y), emissive_strength (z), normal_scale (w)
    metallic_roughness: vec4<f32>,
    // Using vec4 for better alignment (xyz = emission, w = transmission, negative for a map)
    emissive_color: vec4<f32>,
    // texture_flags (x), ao_strength (y), alpha cutoff or 0 (z), padding (w)
    // Flags: bit 0 = base_color, bit 1 = metallic_roughness, bit 2 = normal,
    //        bit 3 = emissive, bit 4 = occlusion
    texture_params: vec4<f32>,
    // Model matrix of the frame before.
    previous_model: mat4x4<f32>,
    // How the textures are placed: repeats across and down (xy), 1 for box mapping (z), full coverage on glass and the clear coat (w, `row_coat`).
    texture_mapping: vec4<f32>,
}

// Texture flag constants
const HAS_BASE_COLOR_TEXTURE: u32 = 1u;
const HAS_METALLIC_ROUGHNESS_TEXTURE: u32 = 2u;
const HAS_NORMAL_TEXTURE: u32 = 4u;
const HAS_EMISSIVE_TEXTURE: u32 = 8u;
const HAS_OCCLUSION_TEXTURE: u32 = 16u;

@group(2) @binding(0) var<storage, read> objects: array<ModelUniform>;
// Rows of the objects that this view sees, by instance.
@group(2) @binding(1) var<storage, read> visible_rows: array<u32>;

// Group 4: Material textures
// These are always bound (using fallback textures when material has none)
// The texture_flags in ModelUniform indicate which textures have real data
@group(4) @binding(0) var base_color_texture: texture_2d<f32>;
@group(4) @binding(1) var metallic_roughness_texture: texture_2d<f32>;
@group(4) @binding(2) var normal_texture: texture_2d<f32>;
@group(4) @binding(3) var base_color_sampler: sampler;
@group(4) @binding(4) var emissive_texture: texture_2d<f32>;
@group(4) @binding(5) var occlusion_texture: texture_2d<f32>;
@group(4) @binding(6) var metallic_roughness_sampler: sampler;
@group(4) @binding(7) var normal_sampler: sampler;
@group(4) @binding(8) var emissive_sampler: sampler;
@group(4) @binding(9) var occlusion_sampler: sampler;

// Row of the object that the pixel belongs to.
var<private> object_row: u32;

// ============================================================================
// Vertex Shader
// ============================================================================

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // Tangent for normal mapping: xyz = tangent direction, w = handedness (+1 or -1)
    @location(3) tangent: vec4<f32>,
    // In a buffer of its own, see `Vertex::with_second_coordinates`.
    @location(4) uv1: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) @invariant clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) view_direction: vec3<f32>,
    // World-space tangent for TBN matrix construction
    @location(4) world_tangent: vec3<f32>,
    // Bitangent sign (handedness) for TBN matrix
    @location(5) bitangent_sign: f32,
    @location(6) @interpolate(flat) row: u32,
    // The coordinate of the maps that do not lie as the base colour does (REQ-ASSET-044).
    @location(7) uv1: vec2<f32>,
}

@vertex
fn vs_main(in: VertexInput, @builtin(instance_index) instance: u32) -> VertexOutput {
    var out: VertexOutput;
    let row = visible_rows[instance];

    // Transform position to world space
    let world_pos = objects[row].model * vec4<f32>(in.position, 1.0);
    out.world_position = world_pos.xyz;

    // Transform to clip space
    out.clip_position = clip_of_place(camera.projection, camera.view, camera.camera_position.xyz, world_pos.xyz);

    // Transform normal to world space using normal matrix
    // Normal matrix is the inverse transpose of the model matrix
    out.world_normal = normalize((objects[row].normal_matrix * vec4<f32>(in.normal, 0.0)).xyz);

    // The material places its textures (REQ-RND-046).
    let model = objects[row].model;
    let mapped = map_vertex(in.position, in.normal, in.uv, in.tangent, model, objects[row].texture_mapping);

    // Tangents lie in the surface, so they follow the model matrix itself.
    out.world_tangent = normalize((model * vec4<f32>(mapped.tangent.xyz, 0.0)).xyz);

    // Bitangent sign (handedness) for TBN matrix construction
    out.bitangent_sign = mapped.tangent.w;

    out.uv = mapped.uv;
    out.uv1 = map_second(mapped, in.uv1, objects[row].texture_mapping);

    // Calculate view direction (from surface to camera)
    out.view_direction = toward_viewer(out.world_position);

    out.row = row;
    return out;
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Check if a texture flag is set
fn has_texture(flags: u32, flag: u32) -> bool {
    return (flags & flag) != 0u;
}

/// Get texture flags from the uniform
fn get_texture_flags() -> u32 {
    return u32(objects[object_row].texture_params.x);
}

// ============================================================================
// Normal Mapping Helper Functions
// ============================================================================

/// Construct TBN matrix and apply normal mapping
/// Returns the world-space normal after applying the normal map
///
/// T: World-space tangent
/// N: World-space vertex normal
/// bitangent_sign: Handedness for bitangent calculation (+1 or -1)
/// uv: Texture coordinates for sampling the normal map
/// normal_scale: Strength of the normal map effect (0.0 = flat, 1.0 = full)
fn apply_normal_mapping(T: vec3<f32>, N: vec3<f32>, bitangent_sign: f32, uv: vec2<f32>, normal_scale: f32) -> vec3<f32> {
    // Calculate bitangent from cross product of normal and tangent
    // The sign accounts for mirrored UVs / handedness
    let B = cross(N, T) * bitangent_sign;

    // Construct TBN matrix (tangent-space to world-space transformation)
    // Each column is a basis vector: tangent, bitangent, normal
    let TBN = mat3x3<f32>(
        normalize(T),
        normalize(B),
        normalize(N)
    );

    let mapped = read_normal(normal_texture, normal_sampler, uv, get_texture_flags());
    let z = sqrt(max(1.0 - dot(mapped, mapped), 0.0));

    // Apply normal scale (strength)
    let tangent_normal = vec3<f32>(mapped * normal_scale, z);

    // Transform from tangent space to world space
    let world_normal = TBN * tangent_normal;

    return normalize(world_normal);
}

/// For solid objects. Alpha is the brightness of the mirrored surroundings.
@fragment
fn fs_solid(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let color = shade(in, is_front);
    return vec4<f32>(color.rgb, mirrored_light);
}

/// The second camera looks up from below the water, through its level in world space.
@fragment
fn fs_above_water(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    if in.world_position.y < camera.exposure.y { discard; }
    return shade(in, front);
}

/// For transparent objects. Alpha is how much they cover.
@fragment
fn fs_main(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    return shade(in, is_front);
}

/// Light of the object at a pixel (rgb), and how much it covers (a).
fn shade(in: VertexOutput, is_front: bool) -> vec4<f32> {
    object_row = in.row;
    let model = objects[in.row];
    let flags = get_texture_flags();
    // The back of a double-sided surface has the normal turned around.
    let side = select(-1.0, 1.0, is_front);
    let curvature = curvature_spread(normalize(in.world_normal), model.texture_params.w);

    place_reads(in.uv);
    let weight = ground_weight(in.uv);
    var base_color = ground_colour(model.base_color, in.uv, model.texture_mapping.z, weight);
    if has_texture(flags, HAS_BASE_COLOR_TEXTURE) {
        base_color *= read_map(base_color_texture, base_color_sampler, in.uv);
    }
    // Holes are cut, and not blended.
    let cutoff = model.texture_params.z;
    if cutoff > 0.0 && base_color.a < cutoff {
        discard;
    }
    if is_left_to_other_level(model.texture_mapping.w, in.clip_position.xy) {
        discard;
    }

    var surface: Surface;
    surface.position = in.world_position;
    surface.viewer = normalize(in.view_direction);
    surface.flat_normal = normalize(in.world_normal) * side;
    surface.normal = surface.flat_normal;
    if has_texture(flags, HAS_NORMAL_TEXTURE) {
        surface.normal = side * apply_normal_mapping(
            in.world_tangent,
            in.world_normal,
            in.bitangent_sign,
            coordinate_of(in.uv, in.uv1, flags, SECOND_NORMAL),
            model.metallic_roughness.w
        );
    }
    surface.albedo = base_color.rgb;
    surface.metallic = model.metallic_roughness.x;
    surface.roughness = model.metallic_roughness.y;
    if has_texture(flags, HAS_METALLIC_ROUGHNESS_TEXTURE) {
        // Red is roughness and green is metalness.
        let at = coordinate_of(in.uv, in.uv1, flags, SECOND_METALLIC_ROUGHNESS);
        let sampled = read_map(metallic_roughness_texture, metallic_roughness_sampler, at);
        surface.roughness *= sampled.r;
        surface.metallic *= sampled.g;
    }
    surface.roughness = widened_roughness(surface.roughness, curvature);
    transmission = abs(model.emissive_color.w);
    surface.emissive = model.emissive_color.xyz * model.metallic_roughness.z * camera.exposure.x;
    if has_texture(flags, HAS_EMISSIVE_TEXTURE) {
        let at = coordinate_of(in.uv, in.uv1, flags, SECOND_EMISSIVE);
        let glow = read_map(emissive_texture, emissive_sampler, at);
        surface.emissive *= glow.rgb;
        if model.emissive_color.w < 0.0 {
            transmission *= glow.a;
        }
    }
    if has_texture(flags, IS_THIN) {
        // The share of the light that passes takes the place of the glow (REQ-RND-154).
        let at = coordinate_of(in.uv, in.uv1, flags, SECOND_EMISSIVE);
        let picture = read_map(emissive_texture, emissive_sampler, at);
        surface.through = light_through(model.emissive_color.xyz, picture, flags);
    }
    surface.occlusion = 1.0;
    var coat = row_coat(model.texture_mapping.w);
    if has_texture(flags, HAS_OCCLUSION_TEXTURE | HAS_CLEAR_COAT_TEXTURE) {
        let at = coordinate_of(in.uv, in.uv1, flags, SECOND_OCCLUSION);
        let sampled = read_map(occlusion_texture, occlusion_sampler, at).rgb;
        if has_texture(flags, HAS_OCCLUSION_TEXTURE) {
            surface.occlusion = mix(1.0, sampled.r, model.texture_params.y);
        }
        coat = coat_with_picture(coat, sampled, flags);
    }
    surface.pixel = vec2<i32>(in.clip_position.xy);
    surface.coat = widened_coat(coat, curvature);
    // The row of the look is in the flags above those of the textures (ADR-0218).
    surface.look = (flags >> 8u) & 15u;
    surface.turn_across = dpdx(surface.normal);
    surface.turn_down = dpdy(surface.normal);
    let light = light_of(surface);
    return vec4<f32>(light, select(base_color.a, 1.0, row_is_pane(model.texture_mapping.w)));
}

// ADR-0154. Each draw writes just one channel. Source alpha controls
// the destination multiplier without attenuating emission a second time.
fn pane(in: VertexOutput, front: bool, channel: u32) -> vec4<f32> {
    let light = shade(in, front);
    return vec4<f32>(light.rgb * light.a, light.a * (1.0 - through_pane[channel]));
}

@fragment
fn fs_red(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return pane(in, front, 0u);
}

@fragment
fn fs_green(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return pane(in, front, 1u);
}

@fragment
fn fs_blue(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return pane(in, front, 2u);
}
