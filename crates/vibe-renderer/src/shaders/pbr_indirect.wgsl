// PBR Indirect Rendering Shader
// GPU-driven rendering with storage buffer bindings for transforms, materials, and visibility
//
// This shader is used for indirect (GPU-driven) rendering where:
// - Object transforms are stored in a storage buffer
// - Material properties are stored in a storage buffer
// - Visible object indices come from a GPU culling pass
//
// Unlike the forward shader which uses per-object uniform buffers,
// this shader reads all data from storage buffers using instance_index
// to look up the correct object and material data.

// ============================================================================
// Constants
// ============================================================================

const PI: f32 = 3.14159265359;
const MAX_DIRECTIONAL_LIGHTS: u32 = 4u;
const MAX_POINT_LIGHTS: u32 = 64u;
const MAX_SPOT_LIGHTS: u32 = 32u;

// Minimum roughness to prevent divide-by-zero in specular calculations
const MIN_ROUGHNESS: f32 = 0.04;

// ============================================================================
// Uniform Structures
// ============================================================================

// Group 0: Camera data
struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_position: vec3<f32>,
    _padding: f32,
}

// Light structures
struct DirectionalLight {
    direction: vec4<f32>,
    color: vec4<f32>,
}

struct PointLight {
    position: vec4<f32>,
    color: vec4<f32>,
}

struct SpotLight {
    position: vec4<f32>,
    direction: vec4<f32>,
    color: vec4<f32>,
    params: vec4<f32>,
}

// Group 1: Lighting data
struct LightingUniform {
    ambient_color: vec4<f32>,
    directional_lights: array<DirectionalLight, 4>,
    point_lights: array<PointLight, 64>,
    spot_lights: array<SpotLight, 32>,
    num_directional: u32,
    num_point: u32,
    num_spot: u32,
    _padding: u32,
}

// Group 3: Shadow data
struct ShadowData {
    light_view_proj: mat4x4<f32>,
    shadow_map_size: f32,
    shadow_bias: f32,
    _padding0: f32,
    _padding1: f32,
}

// CSM cascade data (matches CsmCascadeUniform in Rust)
struct CsmCascade {
    light_view_proj: mat4x4<f32>,  // Light-space view-projection matrix
    split_depth: f32,              // Split distance in view space
    texel_size: f32,               // Texel size for PCF (1.0 / resolution)
    atlas_offset: vec2<f32>,       // UV offset in atlas (0-1)
    atlas_scale: f32,              // UV scale in atlas
    blend_threshold: f32,          // Blend distance threshold
    _padding: vec2<f32>,           // Padding for 16-byte alignment
}

// Full CSM uniform buffer (matches Rust CsmUniform, 400 bytes)
struct CsmUniform {
    cascades: array<CsmCascade, 4>,  // Per-cascade data
    cascade_count: u32,              // Number of active cascades (1-4)
    shadow_bias: f32,                // Global shadow bias
    pcf_kernel_size: u32,            // PCF kernel size (1, 3, or 5)
    blend_enabled: u32,              // Cascade blending (0 = off, 1 = on)
}

// Contact shadow parameters
struct ContactShadowParams {
    max_distance: f32,
    thickness: f32,
    steps: u32,
    intensity: f32,
    enabled: u32,
    _padding: vec3<f32>,
}

// Group 6: Fog parameters
struct FogParams {
    color_density: vec4<f32>,
    distance_params: vec4<f32>,
    mode_enabled: vec4<f32>,
}

// ============================================================================
// GPU Scene Storage Buffer Structures
// ============================================================================

// Per-object transform data (128 bytes)
// Matches scene::ObjectData
struct ObjectData {
    model: mat4x4<f32>,
    normal_matrix: mat4x4<f32>,
}

// Per-object metadata (48 bytes)
// Matches scene::ObjectMetadata
struct ObjectMetadata {
    bounding_sphere: vec4<f32>,  // xyz = center, w = radius
    mesh_id: u32,
    material_id: u32,
    flags: u32,
    layer_mask: u32,
    _padding: vec4<f32>,
}

// Per-material data (64 bytes)
// Matches scene::MaterialData
struct MaterialData {
    base_color: vec4<f32>,
    // x = metallic, y = roughness, z = emissive_strength, w = normal_scale
    metallic_roughness: vec4<f32>,
    // xyz = emissive color, w = ao_strength
    emissive: vec4<f32>,
    // x = texture_flags (as f32 bits), y = alpha_cutoff, z,w = reserved
    texture_info: vec4<f32>,
}

// ============================================================================
// Bind Groups
// ============================================================================

// Group 0: Camera uniform
@group(0) @binding(0) var<uniform> camera: CameraUniform;

// Group 1: Lighting uniform
@group(1) @binding(0) var<uniform> lighting: LightingUniform;

// Group 2: Not used in indirect mode (was per-object model uniform)
// We keep this slot reserved for compatibility

// Group 3: Shadow data
@group(3) @binding(0) var shadow_texture: texture_depth_2d;
@group(3) @binding(1) var shadow_sampler: sampler_comparison;
@group(3) @binding(2) var<uniform> shadow_data: ShadowData;
@group(3) @binding(3) var<uniform> contact_shadow: ContactShadowParams;
@group(3) @binding(4) var depth_texture: texture_2d<f32>;
@group(3) @binding(5) var depth_sampler: sampler;
@group(3) @binding(6) var csm_atlas: texture_depth_2d;
@group(3) @binding(7) var csm_sampler: sampler_comparison;
@group(3) @binding(8) var<uniform> csm: CsmUniform;

// Group 4: Material textures (bindless textures would be ideal, but for now using default)
// These are fallback textures - in a full implementation, texture arrays or bindless would be used
@group(4) @binding(0) var base_color_texture: texture_2d<f32>;
@group(4) @binding(1) var metallic_roughness_texture: texture_2d<f32>;
@group(4) @binding(2) var normal_texture: texture_2d<f32>;
@group(4) @binding(3) var material_sampler: sampler;

// Group 5: IBL textures
@group(5) @binding(0) var brdf_lut: texture_2d<f32>;
@group(5) @binding(1) var brdf_lut_sampler: sampler;
@group(5) @binding(2) var irradiance_map: texture_cube<f32>;
@group(5) @binding(3) var ibl_sampler: sampler;
@group(5) @binding(4) var prefilter_map: texture_cube<f32>;

// Group 6: Fog uniform
@group(6) @binding(0) var<uniform> fog: FogParams;

// Group 7: GPU Scene storage buffers for indirect rendering
@group(7) @binding(0) var<storage, read> objects: array<ObjectData>;
@group(7) @binding(1) var<storage, read> object_metadata: array<ObjectMetadata>;
@group(7) @binding(2) var<storage, read> materials: array<MaterialData>;
@group(7) @binding(3) var<storage, read> visible_indices: array<u32>;

// Texture flag constants
const HAS_BASE_COLOR_TEXTURE: u32 = 1u;
const HAS_METALLIC_ROUGHNESS_TEXTURE: u32 = 2u;
const HAS_NORMAL_TEXTURE: u32 = 4u;
const HAS_EMISSIVE_TEXTURE: u32 = 8u;
const HAS_OCCLUSION_TEXTURE: u32 = 16u;

// Maximum mip level for pre-filtered environment map
const MAX_PREFILTER_MIP: f32 = 5.0;

// ============================================================================
// Vertex Shader
// ============================================================================

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) view_direction: vec3<f32>,
    @location(4) world_tangent: vec3<f32>,
    @location(5) bitangent_sign: f32,
    // Pass object index to fragment shader for material lookup
    @location(6) @interpolate(flat) object_index: u32,
}

@vertex
fn vs_main(
    in: VertexInput,
    @builtin(instance_index) instance_index: u32,
) -> VertexOutput {
    var out: VertexOutput;

    // Look up the actual object index from the visible indices buffer
    // The instance_index corresponds to the draw call instance, which
    // maps to an entry in the visible_indices buffer from GPU culling
    let obj_idx = visible_indices[instance_index];

    // Get object transform data
    let obj = objects[obj_idx];

    // Store object index for fragment shader material lookup
    out.object_index = obj_idx;

    // Transform position to world space
    let world_pos = obj.model * vec4<f32>(in.position, 1.0);
    out.world_position = world_pos.xyz;

    // Transform to clip space
    out.clip_position = camera.view_proj * world_pos;

    // Transform normal to world space using normal matrix
    out.world_normal = normalize((obj.normal_matrix * vec4<f32>(in.normal, 0.0)).xyz);

    // Transform tangent to world space
    out.world_tangent = normalize((obj.normal_matrix * vec4<f32>(in.tangent.xyz, 0.0)).xyz);

    // Pass through bitangent sign
    out.bitangent_sign = in.tangent.w;

    // Pass through UV coordinates
    out.uv = in.uv;

    // Calculate view direction
    out.view_direction = normalize(camera.camera_position - out.world_position);

    return out;
}

// ============================================================================
// PBR Helper Functions
// ============================================================================

/// GGX/Trowbridge-Reitz Normal Distribution Function
fn distribution_ggx(N: vec3<f32>, H: vec3<f32>, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let NdotH = max(dot(N, H), 0.0);
    let NdotH2 = NdotH * NdotH;

    let num = a2;
    var denom = (NdotH2 * (a2 - 1.0) + 1.0);
    denom = PI * denom * denom;

    return num / max(denom, 0.0001);
}

/// Schlick-GGX Geometry Function
fn geometry_schlick_ggx(NdotV: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;

    let num = NdotV;
    let denom = NdotV * (1.0 - k) + k;

    return num / max(denom, 0.0001);
}

/// Smith's Geometry Function
fn geometry_smith(N: vec3<f32>, V: vec3<f32>, L: vec3<f32>, roughness: f32) -> f32 {
    let NdotV = max(dot(N, V), 0.0);
    let NdotL = max(dot(N, L), 0.0);

    let ggx_view = geometry_schlick_ggx(NdotV, roughness);
    let ggx_light = geometry_schlick_ggx(NdotL, roughness);

    return ggx_view * ggx_light;
}

/// Fresnel-Schlick Approximation
fn fresnel_schlick(cos_theta: f32, F0: vec3<f32>) -> vec3<f32> {
    let clamped_cos = clamp(cos_theta, 0.0, 1.0);
    return F0 + (1.0 - F0) * pow(1.0 - clamped_cos, 5.0);
}

/// Fresnel-Schlick with roughness for IBL
fn fresnel_schlick_roughness(cos_theta: f32, F0: vec3<f32>, roughness: f32) -> vec3<f32> {
    let clamped_cos = clamp(cos_theta, 0.0, 1.0);
    let one_minus_roughness = vec3<f32>(1.0 - roughness);
    return F0 + (max(one_minus_roughness, F0) - F0) * pow(1.0 - clamped_cos, 5.0);
}

/// Point Light Attenuation
fn point_light_attenuation(distance: f32, range: f32) -> f32 {
    if range <= 0.0 {
        return 0.0;
    }

    let distance_ratio = distance / range;
    let attenuation_factor = clamp(1.0 - distance_ratio * distance_ratio, 0.0, 1.0);
    let inverse_square = 1.0 / (distance * distance + 0.0001);

    return attenuation_factor * attenuation_factor * inverse_square;
}

/// Spot Light Falloff
fn spot_light_falloff(
    light_to_surface: vec3<f32>,
    light_dir: vec3<f32>,
    inner_cone_cos: f32,
    outer_cone_cos: f32
) -> f32 {
    let cos_angle = dot(normalize(light_to_surface), normalize(light_dir));
    let cone_delta = inner_cone_cos - outer_cone_cos;

    if cone_delta <= 0.0 {
        return select(0.0, 1.0, cos_angle >= inner_cone_cos);
    }

    let spot_effect = clamp((cos_angle - outer_cone_cos) / cone_delta, 0.0, 1.0);
    return spot_effect * spot_effect;
}

// ============================================================================
// Shadow Functions
// ============================================================================

fn sample_shadow_pcf(world_pos: vec3<f32>) -> f32 {
    if shadow_data.shadow_map_size <= 0.0 {
        return 1.0;
    }

    let light_pos = shadow_data.light_view_proj * vec4<f32>(world_pos, 1.0);
    let proj_coords = light_pos.xyz / light_pos.w;

    let uv = vec2<f32>(
        proj_coords.x * 0.5 + 0.5,
        proj_coords.y * -0.5 + 0.5
    );

    let current_depth = proj_coords.z - shadow_data.shadow_bias;

    if uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 {
        return 1.0;
    }

    let clamped_depth = clamp(current_depth, 0.0, 1.0);

    var shadow = 0.0;
    let texel_size = 1.0 / shadow_data.shadow_map_size;

    for (var x = -2; x <= 2; x++) {
        for (var y = -2; y <= 2; y++) {
            let offset = vec2<f32>(f32(x), f32(y)) * texel_size;
            shadow += textureSampleCompare(
                shadow_texture,
                shadow_sampler,
                uv + offset,
                clamped_depth
            );
        }
    }

    return shadow / 25.0;
}

fn get_cascade_index(view_depth: f32) -> u32 {
    for (var i = 0u; i < csm.cascade_count; i = i + 1u) {
        if view_depth < csm.cascades[i].split_depth {
            return i;
        }
    }

    return csm.cascade_count - 1u;
}

fn get_cascade_blend_factor(view_depth: f32, cascade_idx: u32) -> f32 {
    if csm.blend_enabled == 0u || cascade_idx >= csm.cascade_count - 1u {
        return 0.0;
    }

    let cascade = csm.cascades[cascade_idx];
    let blend_start = cascade.split_depth - cascade.blend_threshold;

    if view_depth < blend_start {
        return 0.0;
    }

    return clamp((view_depth - blend_start) / cascade.blend_threshold, 0.0, 1.0);
}

fn sample_csm_cascade(world_pos: vec3<f32>, cascade_idx: u32) -> f32 {
    let cascade = csm.cascades[cascade_idx];

    let light_pos = cascade.light_view_proj * vec4<f32>(world_pos, 1.0);
    let proj_coords = light_pos.xyz / light_pos.w;

    var uv = vec2<f32>(
        proj_coords.x * 0.5 + 0.5,
        proj_coords.y * -0.5 + 0.5
    );

    uv = uv * cascade.atlas_scale + cascade.atlas_offset;

    let current_depth = proj_coords.z - csm.shadow_bias;

    let min_uv = cascade.atlas_offset;
    let max_uv = cascade.atlas_offset + vec2<f32>(cascade.atlas_scale);
    if uv.x < min_uv.x || uv.x > max_uv.x || uv.y < min_uv.y || uv.y > max_uv.y {
        return 1.0;
    }

    let clamped_depth = clamp(current_depth, 0.0, 1.0);

    var shadow = 0.0;
    let texel_size = cascade.texel_size * cascade.atlas_scale;

    if csm.pcf_kernel_size == 1u {
        shadow = textureSampleCompare(csm_atlas, csm_sampler, uv, clamped_depth);
    } else if csm.pcf_kernel_size == 3u {
        for (var x = -1; x <= 1; x++) {
            for (var y = -1; y <= 1; y++) {
                let offset = vec2<f32>(f32(x), f32(y)) * texel_size;
                shadow += textureSampleCompare(csm_atlas, csm_sampler, uv + offset, clamped_depth);
            }
        }
        shadow = shadow / 9.0;
    } else {
        for (var x = -2; x <= 2; x++) {
            for (var y = -2; y <= 2; y++) {
                let offset = vec2<f32>(f32(x), f32(y)) * texel_size;
                shadow += textureSampleCompare(csm_atlas, csm_sampler, uv + offset, clamped_depth);
            }
        }
        shadow = shadow / 25.0;
    }

    return shadow;
}

fn sample_csm(world_pos: vec3<f32>, view_depth: f32) -> f32 {
    let cascade_idx = get_cascade_index(view_depth);
    let shadow0 = sample_csm_cascade(world_pos, cascade_idx);

    if csm.blend_enabled == 1u && cascade_idx < csm.cascade_count - 1u {
        let blend = get_cascade_blend_factor(view_depth, cascade_idx);
        if blend > 0.0 {
            let shadow1 = sample_csm_cascade(world_pos, cascade_idx + 1u);
            return mix(shadow0, shadow1, blend);
        }
    }

    return shadow0;
}

fn calculate_view_depth(world_pos: vec3<f32>) -> f32 {
    return length(world_pos - camera.camera_position.xyz);
}

fn project_to_screen(world_pos: vec3<f32>) -> vec3<f32> {
    let clip = camera.view_proj * vec4(world_pos, 1.0);
    let ndc = clip.xyz / clip.w;
    let uv = vec2(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    return vec3(uv, ndc.z * 0.5 + 0.5);
}

fn contact_shadow_ray_march(world_pos: vec3<f32>, light_dir: vec3<f32>) -> f32 {
    if contact_shadow.enabled == 0u {
        return 1.0;
    }

    let step_size = contact_shadow.max_distance / f32(contact_shadow.steps);
    var occlusion = 0.0;

    for (var i = 1u; i <= contact_shadow.steps; i++) {
        let ray_pos = world_pos + light_dir * (f32(i) * step_size);
        let screen = project_to_screen(ray_pos);

        if screen.x < 0.0 || screen.x > 1.0 || screen.y < 0.0 || screen.y > 1.0 {
            continue;
        }

        if screen.z < 0.0 || screen.z > 1.0 {
            continue;
        }

        let dims = textureDimensions(depth_texture);
        let coord = vec2<i32>(
            i32(clamp(screen.x, 0.0, 0.9999) * f32(dims.x)),
            i32(clamp(screen.y, 0.0, 0.9999) * f32(dims.y))
        );
        let sampled_depth = textureLoad(depth_texture, coord, 0).r;
        let depth_diff = screen.z - sampled_depth;

        if depth_diff > 0.0 && depth_diff < contact_shadow.thickness {
            let fade = 1.0 - (f32(i) / f32(contact_shadow.steps));
            occlusion = max(occlusion, fade);
        }
    }

    return 1.0 - (occlusion * contact_shadow.intensity);
}

// ============================================================================
// IBL Functions
// ============================================================================

fn sample_brdf_lut(NdotV: f32, roughness: f32) -> vec2<f32> {
    let uv = vec2<f32>(NdotV, roughness);
    return textureSample(brdf_lut, brdf_lut_sampler, uv).rg;
}

fn sample_prefiltered(R: vec3<f32>, roughness: f32) -> vec3<f32> {
    let mip = roughness * MAX_PREFILTER_MIP;
    return textureSampleLevel(prefilter_map, ibl_sampler, R, mip).rgb;
}

fn sample_irradiance(N: vec3<f32>) -> vec3<f32> {
    return textureSample(irradiance_map, ibl_sampler, N).rgb;
}

fn sample_environment_specular(N: vec3<f32>, V: vec3<f32>, F0: vec3<f32>, roughness: f32) -> vec3<f32> {
    let R = reflect(-V, N);
    let prefiltered = sample_prefiltered(R, roughness);
    let NdotV = max(dot(N, V), 0.0);
    let env_brdf = sample_brdf_lut(NdotV, roughness);
    let F = fresnel_schlick_roughness(NdotV, F0, roughness);
    return prefiltered * (F * env_brdf.x + env_brdf.y);
}

fn sample_environment_diffuse(N: vec3<f32>, albedo: vec3<f32>, metallic: f32) -> vec3<f32> {
    let irradiance = sample_irradiance(N);
    let kD = (1.0 - metallic);
    return kD * albedo * irradiance / PI;
}

// ============================================================================
// Fog Functions
// ============================================================================

fn get_fog_mode() -> u32 {
    return bitcast<u32>(fog.mode_enabled.x);
}

fn is_fog_enabled() -> bool {
    return bitcast<u32>(fog.mode_enabled.y) == 1u;
}

fn calculate_fog_factor(distance: f32) -> f32 {
    let mode = get_fog_mode();
    let density = fog.color_density.w;
    let start = fog.distance_params.x;
    let end = fog.distance_params.y;

    switch mode {
        case 0u: {
            return clamp((end - distance) / (end - start), 0.0, 1.0);
        }
        case 1u: {
            return exp(-density * distance);
        }
        case 2u: {
            let d = density * distance;
            return exp(-d * d);
        }
        default: {
            return 1.0;
        }
    }
}

fn calculate_height_fog(world_pos: vec3<f32>) -> f32 {
    let height_falloff = fog.distance_params.z;
    let base_height = fog.distance_params.w;

    if height_falloff <= 0.0 {
        return 1.0;
    }

    let height_diff = world_pos.y - base_height;
    if height_diff > 0.0 {
        return exp(-height_falloff * height_diff);
    }
    return 1.0;
}

fn apply_fog(color: vec3<f32>, world_pos: vec3<f32>, camera_pos: vec3<f32>) -> vec3<f32> {
    if !is_fog_enabled() {
        return color;
    }

    let distance = length(world_pos - camera_pos);
    let distance_fog = calculate_fog_factor(distance);
    let height_fog = calculate_height_fog(world_pos);
    let fog_factor = 1.0 - (1.0 - distance_fog) * height_fog;
    let fog_color = fog.color_density.xyz;

    return mix(fog_color, color, fog_factor);
}

// ============================================================================
// Lighting Functions
// ============================================================================

fn calculate_brdf(
    N: vec3<f32>,
    V: vec3<f32>,
    L: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    F0: vec3<f32>
) -> vec3<f32> {
    let H = normalize(V + L);

    let NdotL = max(dot(N, L), 0.0);
    let NdotV = max(dot(N, V), 0.0);
    let HdotV = max(dot(H, V), 0.0);

    if NdotL <= 0.0 {
        return vec3<f32>(0.0);
    }

    let D = distribution_ggx(N, H, roughness);
    let G = geometry_smith(N, V, L, roughness);
    let F = fresnel_schlick(HdotV, F0);

    let numerator = D * G * F;
    let denominator = 4.0 * NdotV * NdotL + 0.0001;
    let specular = numerator / denominator;

    let kS = F;
    var kD = (vec3<f32>(1.0) - kS) * (1.0 - metallic);

    let diffuse = kD * albedo / PI;

    return (diffuse + specular) * radiance * NdotL;
}

fn calculate_directional_lights(
    world_pos: vec3<f32>,
    N: vec3<f32>,
    V: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    F0: vec3<f32>,
    shadow_factor: f32
) -> vec3<f32> {
    var result = vec3<f32>(0.0);

    let count = min(lighting.num_directional, MAX_DIRECTIONAL_LIGHTS);
    for (var i = 0u; i < count; i = i + 1u) {
        let light = lighting.directional_lights[i];
        let L = normalize(-light.direction.xyz);
        let radiance = light.color.xyz;

        var contribution = calculate_brdf(N, V, L, radiance, albedo, metallic, roughness, F0);

        if i == 0u {
            let contact = contact_shadow_ray_march(world_pos, L);
            let combined_shadow = min(shadow_factor, contact);
            contribution = contribution * combined_shadow;
        }

        result = result + contribution;
    }

    return result;
}

fn calculate_point_lights(
    world_pos: vec3<f32>,
    N: vec3<f32>,
    V: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    F0: vec3<f32>
) -> vec3<f32> {
    var result = vec3<f32>(0.0);

    let count = min(lighting.num_point, MAX_POINT_LIGHTS);
    for (var i = 0u; i < count; i = i + 1u) {
        let light = lighting.point_lights[i];
        let light_vec = light.position.xyz - world_pos;
        let distance = length(light_vec);
        let L = normalize(light_vec);

        if distance > light.position.w {
            continue;
        }

        let attenuation = point_light_attenuation(distance, light.position.w);
        let radiance = light.color.xyz * attenuation;

        result = result + calculate_brdf(N, V, L, radiance, albedo, metallic, roughness, F0);
    }

    return result;
}

fn calculate_spot_lights(
    world_pos: vec3<f32>,
    N: vec3<f32>,
    V: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    F0: vec3<f32>
) -> vec3<f32> {
    var result = vec3<f32>(0.0);

    let count = min(lighting.num_spot, MAX_SPOT_LIGHTS);
    for (var i = 0u; i < count; i = i + 1u) {
        let light = lighting.spot_lights[i];
        let light_vec = light.position.xyz - world_pos;
        let distance = length(light_vec);
        let L = normalize(light_vec);

        if distance > light.position.w {
            continue;
        }

        let spot_falloff = spot_light_falloff(-L, light.direction.xyz, light.params.x, light.params.y);

        if spot_falloff <= 0.0 {
            continue;
        }

        let distance_attenuation = point_light_attenuation(distance, light.position.w);
        let radiance = light.color.xyz * distance_attenuation * spot_falloff;

        result = result + calculate_brdf(N, V, L, radiance, albedo, metallic, roughness, F0);
    }

    return result;
}

// ============================================================================
// Helper Functions
// ============================================================================

fn has_texture(flags: u32, flag: u32) -> bool {
    return (flags & flag) != 0u;
}

fn apply_normal_mapping(T: vec3<f32>, N: vec3<f32>, bitangent_sign: f32, uv: vec2<f32>, normal_scale: f32) -> vec3<f32> {
    let B = cross(N, T) * bitangent_sign;

    let TBN = mat3x3<f32>(
        normalize(T),
        normalize(B),
        normalize(N)
    );

    let sampled_normal = textureSample(normal_texture, material_sampler, uv).xyz;
    var tangent_normal = sampled_normal * 2.0 - 1.0;
    tangent_normal = vec3<f32>(tangent_normal.xy * normal_scale, tangent_normal.z);
    let world_normal = TBN * tangent_normal;

    return normalize(world_normal);
}

// ============================================================================
// Fragment Shader
// ============================================================================

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Look up material for this object
    let meta = object_metadata[in.object_index];
    let mat = materials[meta.material_id];

    // Get texture flags from material
    let texture_flags = bitcast<u32>(mat.texture_info.x);

    // -------------------------------------------------------------------------
    // Sample Base Color
    // -------------------------------------------------------------------------
    var base_color = mat.base_color;
    if has_texture(texture_flags, HAS_BASE_COLOR_TEXTURE) {
        let sampled_color = textureSample(base_color_texture, material_sampler, in.uv);
        base_color = base_color * sampled_color;
    }
    let albedo = base_color.rgb;
    let alpha = base_color.a;

    // -------------------------------------------------------------------------
    // Sample Metallic-Roughness
    // -------------------------------------------------------------------------
    var metallic = mat.metallic_roughness.x;
    var roughness = mat.metallic_roughness.y;

    if has_texture(texture_flags, HAS_METALLIC_ROUGHNESS_TEXTURE) {
        let mr_sample = textureSample(metallic_roughness_texture, material_sampler, in.uv);
        roughness = roughness * mr_sample.g;
        metallic = metallic * mr_sample.b;
    }

    roughness = clamp(roughness, MIN_ROUGHNESS, 1.0);

    // -------------------------------------------------------------------------
    // Calculate Surface Normal
    // -------------------------------------------------------------------------
    var N: vec3<f32>;
    if has_texture(texture_flags, HAS_NORMAL_TEXTURE) {
        let normal_scale = mat.metallic_roughness.w;
        N = apply_normal_mapping(
            in.world_tangent,
            in.world_normal,
            in.bitangent_sign,
            in.uv,
            normal_scale
        );
    } else {
        N = normalize(in.world_normal);
    }

    let V = normalize(in.view_direction);

    // Calculate F0
    let dielectric_F0 = vec3<f32>(0.04);
    let F0 = mix(dielectric_F0, albedo, metallic);

    // Shadow
    var shadow_factor: f32 = 1.0;
    if csm.cascade_count > 0u {
        let view_depth = calculate_view_depth(in.world_position);
        shadow_factor = sample_csm(in.world_position, view_depth);
    } else if shadow_data.shadow_map_size > 0.0 {
        shadow_factor = sample_shadow_pcf(in.world_position);
    }

    // Accumulate lighting
    var Lo = vec3<f32>(0.0);

    Lo = Lo + calculate_directional_lights(in.world_position, N, V, albedo, metallic, roughness, F0, shadow_factor);
    Lo = Lo + calculate_point_lights(in.world_position, N, V, albedo, metallic, roughness, F0);
    Lo = Lo + calculate_spot_lights(in.world_position, N, V, albedo, metallic, roughness, F0);

    // Ambient
    let ambient = lighting.ambient_color.xyz * albedo;

    // IBL
    let ibl_specular = sample_environment_specular(N, V, F0, roughness);
    let ibl_diffuse = sample_environment_diffuse(N, albedo, metallic);

    // Emissive
    let emissive_strength = mat.metallic_roughness.z;
    let emissive = mat.emissive.xyz * emissive_strength;

    // Final color
    var final_color = ambient + Lo + ibl_specular + ibl_diffuse + emissive;

    // Apply fog
    final_color = apply_fog(final_color, in.world_position, camera.camera_position);

    return vec4<f32>(final_color, alpha);
}
