// PBR Forward Lighting Shader
// Implements Cook-Torrance BRDF with support for directional, point, and spot lights

// ============================================================================
// Constants
// ============================================================================

const PI: f32 = 3.14159265359;
const MAX_DIRECTIONAL_LIGHTS: u32 = 4u;
const MAX_POINT_LIGHTS: u32 = 64u;
const MAX_SPOT_LIGHTS: u32 = 32u;
const MAX_CASCADES: u32 = 4u;

// Minimum roughness to prevent divide-by-zero in specular calculations
const MIN_ROUGHNESS: f32 = 0.04;

// ============================================================================
// Uniform Structures
// ============================================================================

// Group 0: Camera data
// NOTE: This struct must match CameraUniformPbr in uniforms.rs exactly!
struct CameraUniform {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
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

// Group 2: Model/Material data
struct ModelUniform {
    model: mat4x4<f32>,
    normal_matrix: mat4x4<f32>,  // Inverse transpose of model matrix for normals
    base_color: vec4<f32>,
    // metallic (x), roughness (y), emissive_strength (z), normal_scale (w)
    metallic_roughness: vec4<f32>,
    // Using vec4 for better alignment (xyz = emissive color, w = unused padding)
    emissive_color: vec4<f32>,
    // texture_flags (x), ao_strength (y), alpha cutoff or 0 (z), padding (w)
    // Flags: bit 0 = base_color, bit 1 = metallic_roughness, bit 2 = normal,
    //        bit 3 = emissive, bit 4 = occlusion
    texture_params: vec4<f32>,
}

// Texture flag constants
const HAS_BASE_COLOR_TEXTURE: u32 = 1u;
const HAS_METALLIC_ROUGHNESS_TEXTURE: u32 = 2u;
const HAS_NORMAL_TEXTURE: u32 = 4u;
const HAS_EMISSIVE_TEXTURE: u32 = 8u;
const HAS_OCCLUSION_TEXTURE: u32 = 16u;

// ============================================================================
// Bind Groups
// ============================================================================

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(1) @binding(0) var<uniform> lighting: LightingUniform;
@group(2) @binding(0) var<uniform> model: ModelUniform;

// Group 3: Shadow data (legacy single shadow map)
struct ShadowData {
    light_view_proj: mat4x4<f32>,
    shadow_map_size: f32,
    shadow_bias: f32,
    _padding0: f32,
    _padding1: f32,
}

// Cascaded Shadow Maps (CSM) data structures
// Per-cascade data (matches Rust CsmCascadeUniform, 96 bytes)
struct CsmCascade {
    light_view_proj: mat4x4<f32>,  // Light-space view-projection matrix
    split_depth: f32,              // Far plane of this cascade (view space)
    texel_size: f32,               // Texel size for PCF (1.0 / resolution)
    atlas_offset: vec2<f32>,       // UV offset in atlas (0-1)
    atlas_scale: f32,              // UV scale in atlas
    blend_threshold: f32,          // Blend distance threshold
    normal_offset: f32,            // Offset along the normal, in world units
    _padding: f32,
}

// Full CSM uniform buffer (matches Rust CsmUniform, 400 bytes)
struct CsmUniform {
    cascades: array<CsmCascade, 4>,  // Per-cascade data
    cascade_count: u32,              // Number of active cascades (1-4)
    shadow_bias: f32,                // Global shadow bias
    pcf_kernel_size: u32,            // PCF kernel size (1, 3, or 5)
    blend_enabled: u32,              // Cascade blending (0 = off, 1 = on)
}

// Contact shadow parameters for fine shadow detail
struct ContactShadowParams {
    max_distance: f32,      // Max ray distance in world units (default: 0.5m)
    thickness: f32,         // Object thickness assumption (default: 0.1m)
    steps: u32,             // Ray march steps (8-16)
    intensity: f32,         // Shadow intensity (0.0-1.0)
    enabled: u32,           // 1 = enabled, 0 = disabled
    _padding: vec3<f32>,    // Padding for vec4 alignment
}

@group(3) @binding(0) var shadow_texture: texture_depth_2d;
@group(3) @binding(1) var shadow_sampler: sampler_comparison;
@group(3) @binding(2) var<uniform> shadow_data: ShadowData;
@group(3) @binding(3) var<uniform> contact_shadow: ContactShadowParams;
@group(3) @binding(4) var depth_texture: texture_2d<f32>;
@group(3) @binding(5) var depth_sampler: sampler;
// CSM bindings (bindings 6-8)
@group(3) @binding(6) var csm_atlas: texture_depth_2d;
@group(3) @binding(7) var csm_sampler: sampler_comparison;
@group(3) @binding(8) var<uniform> csm: CsmUniform;

// Group 4: Material textures
// These are always bound (using fallback textures when material has none)
// The texture_flags in ModelUniform indicate which textures have real data
@group(4) @binding(0) var base_color_texture: texture_2d<f32>;
@group(4) @binding(1) var metallic_roughness_texture: texture_2d<f32>;
@group(4) @binding(2) var normal_texture: texture_2d<f32>;
@group(4) @binding(3) var material_sampler: sampler;
@group(4) @binding(4) var emissive_texture: texture_2d<f32>;
@group(4) @binding(5) var occlusion_texture: texture_2d<f32>;

// Group 5: Full IBL textures for physically-accurate environment lighting
// - BRDF LUT: Pre-computed specular BRDF integration (split-sum approximation)
// - Irradiance map: Pre-convolved diffuse environment lighting
// - Prefilter map: Pre-filtered specular environment with roughness mip levels
@group(5) @binding(0) var brdf_lut: texture_2d<f32>;
@group(5) @binding(1) var brdf_lut_sampler: sampler;
@group(5) @binding(2) var irradiance_map: texture_cube<f32>;
@group(5) @binding(3) var ibl_sampler: sampler;
@group(5) @binding(4) var prefilter_map: texture_cube<f32>;

// Group 6: Fog parameters
struct FogParams {
    // color (xyz), density (w)
    color_density: vec4<f32>,
    // start_distance (x), end_distance (y), height_falloff (z), base_height (w)
    distance_params: vec4<f32>,
    // mode (x as u32), enabled (y as u32), padding (z, w)
    mode_enabled: vec4<f32>,
}

@group(6) @binding(0) var<uniform> fog: FogParams;
// Screen-space ambient occlusion, or a 1x1 white texture when it is off
@group(6) @binding(1) var screen_occlusion: texture_2d<f32>;

// Shadow maps of point and spot lights (matches Rust LocalShadowUniform)
struct LocalShadows {
    matrices: array<mat4x4<f32>, 24>,
    texel_size: vec4<f32>,
}
@group(6) @binding(2) var local_shadow_maps: texture_depth_2d_array;
@group(6) @binding(3) var<uniform> local_shadows: LocalShadows;

// ============================================================================
// Vertex Shader
// ============================================================================

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // Tangent for normal mapping: xyz = tangent direction, w = handedness (+1 or -1)
    @location(3) tangent: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) view_direction: vec3<f32>,
    // World-space tangent for TBN matrix construction
    @location(4) world_tangent: vec3<f32>,
    // Bitangent sign (handedness) for TBN matrix
    @location(5) bitangent_sign: f32,
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;

    // Transform position to world space
    let world_pos = model.model * vec4<f32>(in.position, 1.0);
    out.world_position = world_pos.xyz;

    // Transform to clip space
    out.clip_position = camera.view_proj * world_pos;

    // Transform normal to world space using normal matrix
    // Normal matrix is the inverse transpose of the model matrix
    out.world_normal = normalize((model.normal_matrix * vec4<f32>(in.normal, 0.0)).xyz);

    // Tangents lie in the surface, so they follow the model matrix itself.
    out.world_tangent = normalize((model.model * vec4<f32>(in.tangent.xyz, 0.0)).xyz);

    // Pass through bitangent sign (handedness) for TBN matrix construction
    out.bitangent_sign = in.tangent.w;

    // Pass through UV coordinates
    out.uv = in.uv;

    // Calculate view direction (from surface to camera)
    out.view_direction = normalize(camera.camera_position.xyz - out.world_position);

    return out;
}

// ============================================================================
// PBR Helper Functions
// ============================================================================

/// GGX/Trowbridge-Reitz Normal Distribution Function
/// Describes the statistical distribution of microfacet normals
///
/// N: Surface normal
/// H: Half-vector between view and light direction
/// roughness: Material roughness (0 = smooth, 1 = rough)
fn distribution_ggx(N: vec3<f32>, H: vec3<f32>, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let NdotH = max(dot(N, H), 0.0);
    let NdotH2 = NdotH * NdotH;

    let num = a2;
    var denom = (NdotH2 * (a2 - 1.0) + 1.0);
    denom = PI * denom * denom;

    // Never zero, because the roughness is at least MIN_ROUGHNESS. A lower limit
    // here would cut off the highlights of smooth surfaces.
    return num / denom;
}

/// Schlick-GGX Geometry Function (single direction)
/// Approximates geometry occlusion for a single direction
///
/// NdotV: Dot product of normal and view/light direction
/// roughness: Material roughness
fn geometry_schlick_ggx(NdotV: f32, roughness: f32) -> f32 {
    // Remapping for direct lighting (different from IBL)
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;

    let num = NdotV;
    let denom = NdotV * (1.0 - k) + k;

    return num / max(denom, 0.0001);
}

/// Smith's Geometry Function
/// Combines geometry occlusion from both view and light directions
///
/// N: Surface normal
/// V: View direction
/// L: Light direction
/// roughness: Material roughness
fn geometry_smith(N: vec3<f32>, V: vec3<f32>, L: vec3<f32>, roughness: f32) -> f32 {
    let NdotV = max(dot(N, V), 0.0);
    let NdotL = max(dot(N, L), 0.0);

    let ggx_view = geometry_schlick_ggx(NdotV, roughness);
    let ggx_light = geometry_schlick_ggx(NdotL, roughness);

    return ggx_view * ggx_light;
}

/// Fresnel-Schlick Approximation
/// Calculates the ratio of light reflected vs refracted at a surface
///
/// cos_theta: Cosine of angle between view direction and half-vector
/// F0: Base reflectivity at normal incidence
fn fresnel_schlick(cos_theta: f32, F0: vec3<f32>) -> vec3<f32> {
    // Clamp to prevent artifacts at grazing angles
    let clamped_cos = clamp(cos_theta, 0.0, 1.0);
    return F0 + (1.0 - F0) * pow(1.0 - clamped_cos, 5.0);
}

/// Fresnel-Schlick Approximation with roughness for IBL
/// Uses a modified Fresnel that accounts for roughness at grazing angles
///
/// cos_theta: Cosine of angle between normal and view direction (NdotV)
/// F0: Base reflectivity at normal incidence
/// roughness: Material roughness (0 = smooth, 1 = rough)
fn fresnel_schlick_roughness(cos_theta: f32, F0: vec3<f32>, roughness: f32) -> vec3<f32> {
    let clamped_cos = clamp(cos_theta, 0.0, 1.0);
    // At grazing angles, rough surfaces have less Fresnel reflection
    let one_minus_roughness = vec3<f32>(1.0 - roughness);
    return F0 + (max(one_minus_roughness, F0) - F0) * pow(1.0 - clamped_cos, 5.0);
}

// ============================================================================
// BRDF LUT Sampling (for IBL)
// ============================================================================

// Maximum mip level for the pre-filtered environment map
// The map has 5 levels (DEFAULT_PREFILTER_MIP_LEVELS), so the last one is 4
const MAX_PREFILTER_MIP: f32 = 4.0;

/// Samples the BRDF Look-Up Table for IBL specular calculations.
///
/// The BRDF LUT contains pre-integrated values for the split-sum approximation:
/// - R channel: Scale factor for F0
/// - G channel: Bias factor (added to scaled F0)
///
/// The final specular IBL is computed as:
///   specular = (F0 * scale + bias) * prefiltered_environment
///
/// NdotV: Cosine of angle between normal and view direction
/// roughness: Material roughness (0 = smooth, 1 = rough)
/// brdf_lut: The pre-computed BRDF integration LUT
/// brdf_sampler: Sampler for the LUT (should use clamp-to-edge, linear)
///
/// Returns: vec2(scale, bias)
fn sample_brdf_lut(NdotV: f32, roughness: f32) -> vec2<f32> {
    // The LUT is parameterized as:
    //   u = NdotV (x-axis)
    //   v = roughness (y-axis)
    let uv = vec2<f32>(NdotV, roughness);
    return textureSample(brdf_lut, brdf_lut_sampler, uv).rg;
}

/// Samples the pre-filtered environment map for specular IBL.
///
/// The pre-filtered map stores increasingly blurred environment reflections
/// at each mip level:
/// - Mip 0: Near-mirror reflection (roughness ~ 0)
/// - Higher mips: Progressively blurred (higher roughness)
///
/// R: Reflection direction (reflect(-V, N))
/// roughness: Material roughness (0 = smooth, 1 = rough)
///
/// Returns: Pre-filtered environment color at the appropriate blur level
fn sample_prefiltered(R: vec3<f32>, roughness: f32) -> vec3<f32> {
    // Map roughness to mip level
    // roughness 0 -> mip 0 (sharp), roughness 1 -> max mip (blurry)
    let mip = roughness * MAX_PREFILTER_MIP;
    return textureSampleLevel(prefilter_map, ibl_sampler, R, mip).rgb;
}

/// Computes the specular IBL contribution using the split-sum approximation.
///
/// This implements the full specular IBL equation:
///   specular = prefiltered_env * (F0 * brdf_lut.x + brdf_lut.y)
///
/// Where:
/// - prefiltered_env is sampled from the pre-filtered environment map
/// - brdf_lut.x is the scale factor for F0
/// - brdf_lut.y is the bias factor
///
/// N: Surface normal
/// V: View direction (from surface to camera)
/// F0: Base reflectivity at normal incidence
/// roughness: Material roughness (0 = smooth, 1 = rough)
///
/// Returns: Specular IBL contribution
// fn compute_specular_ibl(N: vec3<f32>, V: vec3<f32>, F0: vec3<f32>, roughness: f32) -> vec3<f32> {
//     // Calculate reflection direction
//     let R = reflect(-V, N);
//
//     // Sample pre-filtered environment at reflection direction and roughness-based mip
//     let prefiltered = sample_prefiltered(R, roughness);
//
//     // Sample BRDF LUT for integration factors
//     let NdotV = max(dot(N, V), 0.0);
//     let env_brdf = sample_brdf_lut(NdotV, roughness);
//
//     // Apply split-sum approximation:
//     // The BRDF LUT contains pre-integrated scale (x) and bias (y) for the Fresnel term
//     // Final specular = prefiltered * (F0 * scale + bias)
//     return prefiltered * (F0 * env_brdf.x + env_brdf.y);
// }

/// Computes the IBL specular contribution using the split-sum approximation.
///
/// This combines the BRDF LUT lookup with the Fresnel term and environment map.
///
/// F0: Base reflectivity at normal incidence
/// NdotV: Cosine of angle between normal and view direction
/// roughness: Material roughness
/// brdf_scale_bias: Pre-sampled BRDF LUT values (scale, bias)
/// prefiltered_color: Sampled prefiltered environment map color
///
/// Returns: Specular IBL contribution
// fn compute_ibl_specular(
//     F0: vec3<f32>,
//     NdotV: f32,
//     roughness: f32,
//     brdf_scale_bias: vec2<f32>,
//     prefiltered_color: vec3<f32>
// ) -> vec3<f32> {
//     // Use the roughness-aware Fresnel for IBL
//     let F = fresnel_schlick_roughness(NdotV, F0, roughness);
//
//     // Apply the split-sum approximation:
//     // specular = (F0 * scale + bias) * prefiltered_environment
//     // However, we use F instead of F0 for better edge appearance
//     return (F * brdf_scale_bias.x + brdf_scale_bias.y) * prefiltered_color;
// }

/// Point Light Attenuation
/// Calculates light falloff based on distance
/// Uses inverse square falloff with smooth range cutoff
///
/// distance: Distance from light to surface
/// range: Maximum effective range of the light
fn point_light_attenuation(distance: f32, range: f32) -> f32 {
    // Avoid division by zero
    if range <= 0.0 {
        return 0.0;
    }

    // Smooth attenuation that reaches zero at range
    let distance_ratio = distance / range;
    let attenuation_factor = clamp(1.0 - distance_ratio * distance_ratio, 0.0, 1.0);

    // Combine with inverse square falloff
    // Add small epsilon to prevent division by zero
    let inverse_square = 1.0 / (distance * distance + 0.0001);

    return attenuation_factor * attenuation_factor * inverse_square;
}

/// Spot Light Falloff
/// Calculates the cone falloff for spot lights
///
/// light_to_surface: Direction from light to surface point
/// light_dir: Spot light's forward direction
/// inner_cone_cos: Cosine of inner cone angle (full intensity)
/// outer_cone_cos: Cosine of outer cone angle (zero intensity)
fn spot_light_falloff(
    light_to_surface: vec3<f32>,
    light_dir: vec3<f32>,
    inner_cone_cos: f32,
    outer_cone_cos: f32
) -> f32 {
    let cos_angle = dot(normalize(light_to_surface), normalize(light_dir));

    // Smooth interpolation between inner and outer cone
    let cone_delta = inner_cone_cos - outer_cone_cos;

    if cone_delta <= 0.0 {
        // Fallback for invalid cone angles
        return select(0.0, 1.0, cos_angle >= inner_cone_cos);
    }

    let spot_effect = clamp((cos_angle - outer_cone_cos) / cone_delta, 0.0, 1.0);

    // Smooth the falloff
    return spot_effect * spot_effect;
}

// ============================================================================
// Shadow Sampling Functions
// ============================================================================

/// Sample shadow map with Percentage-Closer Filtering (PCF)
/// Uses a 5x5 kernel for smooth shadow edges
///
/// world_pos: World-space position of the fragment
/// Returns: Shadow factor (0.0 = fully shadowed, 1.0 = fully lit)
fn sample_shadow_pcf(world_pos: vec3<f32>) -> f32 {
    if shadow_data.shadow_map_size <= 0.0 {
        return 1.0;
    }

    // Transform world position to light clip space
    let light_pos = shadow_data.light_view_proj * vec4<f32>(world_pos, 1.0);

    // Perform perspective divide to get NDC coordinates
    let proj_coords = light_pos.xyz / light_pos.w;

    // Convert from NDC [-1,1] to texture coordinates [0,1]
    // Note: For wgpu with orthographic projection, NDC Z is already in [0,1]
    let uv = vec2<f32>(
        proj_coords.x * 0.5 + 0.5,
        proj_coords.y * -0.5 + 0.5
    );

    // Get current depth (with small bias to reduce shadow acne)
    let current_depth = proj_coords.z - shadow_data.shadow_bias;

    // Check if fragment is outside the shadow map UV bounds
    if uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 {
        return 1.0; // Outside shadow map, fully lit
    }

    // For orthographic projection, depth should already be in [0,1] range
    // But the projection might produce values outside this range
    let clamped_depth = clamp(current_depth, 0.0, 1.0);

    // PCF sampling with 5x5 kernel
    var shadow = 0.0;
    let texel_size = 1.0 / shadow_data.shadow_map_size;

    // Sample in a 5x5 pattern around the fragment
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

    // Average the 25 samples
    return shadow / 25.0;
}

/// Simpler 3x3 PCF sampling for better performance
/// world_pos: World-space position of the fragment
/// Returns: Shadow factor (0.0 = fully shadowed, 1.0 = fully lit)
fn sample_shadow_pcf_3x3(world_pos: vec3<f32>) -> f32 {
    // Transform world position to light clip space
    let light_pos = shadow_data.light_view_proj * vec4<f32>(world_pos, 1.0);

    // Perform perspective divide
    let proj_coords = light_pos.xyz / light_pos.w;

    // Convert to texture coordinates
    let uv = vec2<f32>(
        proj_coords.x * 0.5 + 0.5,
        proj_coords.y * -0.5 + 0.5
    );

    let current_depth = proj_coords.z - shadow_data.shadow_bias;

    // UV bounds check only
    if uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 {
        return 1.0;
    }

    // Clamp depth for comparison
    let clamped_depth = clamp(current_depth, 0.0, 1.0);

    // 3x3 PCF
    var shadow = 0.0;
    let texel_size = 1.0 / shadow_data.shadow_map_size;

    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            let offset = vec2<f32>(f32(x), f32(y)) * texel_size;
            shadow += textureSampleCompare(
                shadow_texture,
                shadow_sampler,
                uv + offset,
                clamped_depth
            );
        }
    }

    return shadow / 9.0;
}

// ============================================================================
// Cascaded Shadow Map (CSM) Sampling Functions
// ============================================================================

/// Get the cascade index for a given view-space depth.
/// Returns the index of the cascade that contains this depth.
///
/// view_depth: Positive distance from camera in view space
fn get_cascade_index(view_depth: f32) -> u32 {
    // Check each cascade's split depth
    for (var i = 0u; i < csm.cascade_count; i = i + 1u) {
        if view_depth < csm.cascades[i].split_depth {
            return i;
        }
    }
    // Default to last cascade if beyond all splits
    return csm.cascade_count - 1u;
}

/// Calculate blend factor between current and next cascade.
/// Returns 0.0 = use current cascade, 1.0 = use next cascade.
///
/// view_depth: Positive distance from camera in view space
/// cascade_idx: Current cascade index
fn get_cascade_blend_factor(view_depth: f32, cascade_idx: u32) -> f32 {
    // No blending if disabled or at last cascade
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

/// Sample a single CSM cascade with PCF filtering.
/// Returns shadow factor (0.0 = shadowed, 1.0 = lit).
///
/// world_pos: World-space position
/// cascade_idx: Cascade to sample
fn sample_csm_cascade(surface_pos: vec3<f32>, normal: vec3<f32>, cascade_idx: u32) -> f32 {
    let cascade = csm.cascades[cascade_idx];
    let world_pos = surface_pos + normal * cascade.normal_offset;

    // Transform world position to light clip space
    let light_pos = cascade.light_view_proj * vec4<f32>(world_pos, 1.0);
    let proj_coords = light_pos.xyz / light_pos.w;

    // Convert to UV coordinates
    var uv = vec2<f32>(
        proj_coords.x * 0.5 + 0.5,
        proj_coords.y * -0.5 + 0.5
    );

    // Apply atlas offset and scale for this cascade
    uv = uv * cascade.atlas_scale + cascade.atlas_offset;

    // Get depth with bias
    let current_depth = proj_coords.z - csm.shadow_bias;

    // Bounds check in atlas space
    let min_uv = cascade.atlas_offset;
    let max_uv = cascade.atlas_offset + vec2<f32>(cascade.atlas_scale);
    if uv.x < min_uv.x || uv.x > max_uv.x || uv.y < min_uv.y || uv.y > max_uv.y {
        return 1.0; // Outside this cascade's region
    }

    // Clamp depth
    let clamped_depth = clamp(current_depth, 0.0, 1.0);

    // PCF sampling based on kernel size
    var shadow = 0.0;
    let texel_size = cascade.texel_size * cascade.atlas_scale;

    if csm.pcf_kernel_size == 1u {
        // Hard shadows (no filtering)
        shadow = textureSampleCompare(csm_atlas, csm_sampler, uv, clamped_depth);
    } else if csm.pcf_kernel_size == 3u {
        // 3x3 PCF
        for (var x = -1; x <= 1; x++) {
            for (var y = -1; y <= 1; y++) {
                let offset = vec2<f32>(f32(x), f32(y)) * texel_size;
                shadow += textureSampleCompare(csm_atlas, csm_sampler, uv + offset, clamped_depth);
            }
        }
        shadow = shadow / 9.0;
    } else {
        // 5x5 PCF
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

/// Sample CSM with optional cascade blending for smooth transitions.
/// This is the main CSM sampling function to use.
///
/// world_pos: World-space position of the fragment
/// view_depth: Positive distance from camera in view space
/// Returns: Shadow factor (0.0 = fully shadowed, 1.0 = fully lit)
fn sample_csm(world_pos: vec3<f32>, normal: vec3<f32>, view_depth: f32) -> f32 {
    // Find the appropriate cascade for this depth
    let cascade_idx = get_cascade_index(view_depth);

    // Sample the primary cascade
    let shadow0 = sample_csm_cascade(world_pos, normal, cascade_idx);

    // Check if we need to blend with the next cascade
    if csm.blend_enabled == 1u && cascade_idx < csm.cascade_count - 1u {
        let blend = get_cascade_blend_factor(view_depth, cascade_idx);

        if blend > 0.0 {
            // Sample the next cascade and blend
            let shadow1 = sample_csm_cascade(world_pos, normal, cascade_idx + 1u);
            return mix(shadow0, shadow1, blend);
        }
    }

    return shadow0;
}

/// Sample one layer of the point and spot light shadow maps.
///
/// light_vec: Vector from the surface to the light
/// Returns: 0.0 = shadowed, 1.0 = lit
fn sample_local_shadow(layer: u32, world_pos: vec3<f32>, normal: vec3<f32>, light_vec: vec3<f32>) -> f32 {
    // A texel covers more of the surface further from the light. Moving the
    // point by that much keeps a surface from shadowing itself.
    let texel = local_shadows.texel_size.x;
    let offset = length(light_vec) * texel * 3.0 + 0.005;
    let position = world_pos + (normal + normalize(light_vec)) * offset;

    let clip = local_shadows.matrices[layer] * vec4<f32>(position, 1.0);
    if clip.w <= 0.0 {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);

    var lit = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let sample_uv = uv + vec2<f32>(f32(x), f32(y)) * texel;
            lit += textureSampleCompareLevel(local_shadow_maps, csm_sampler, sample_uv, layer, ndc.z);
        }
    }
    return lit / 9.0;
}

/// Returns which of a point light's six layers covers a direction from it.
fn point_shadow_face(direction: vec3<f32>) -> u32 {
    let size = abs(direction);
    if size.x >= size.y && size.x >= size.z {
        return select(1u, 0u, direction.x > 0.0);
    }
    if size.y >= size.z {
        return select(3u, 2u, direction.y > 0.0);
    }
    return select(5u, 4u, direction.z > 0.0);
}

/// Calculate view-space depth from world position.
/// Returns positive distance from camera.
fn calculate_view_depth(world_pos: vec3<f32>) -> f32 {
    let view_pos = camera.view * vec4(world_pos, 1.0);
    return -view_pos.z;
}

// ============================================================================
// Contact Shadow Functions
// ============================================================================

/// Project world position to screen UV and normalized depth.
///
/// Returns vec3 where:
/// - xy: Screen UV coordinates [0, 1]
/// - z: Distance from the camera plane in world units
fn project_to_screen(world_pos: vec3<f32>) -> vec3<f32> {
    let clip = camera.view_proj * vec4(world_pos, 1.0);
    let ndc = clip.xyz / clip.w;
    // Convert from NDC [-1, 1] to UV [0, 1] space
    // Note: Y is flipped for texture coordinate convention
    let uv = vec2(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    return vec3(uv, view_distance(ndc.z));
}

/// Converts a depth buffer value to the distance from the camera plane.
fn view_distance(depth: f32) -> f32 {
    let z_scale = camera.projection[2].z;
    let z_offset = camera.projection[3].z;
    if camera.projection[3].w == 1.0 {
        // Orthographic depth is already linear
        return (z_offset - depth) / z_scale;
    }
    return z_offset / (depth + z_scale);
}

/// Ray march from fragment position toward light to detect contact shadows.
///
/// Contact shadows provide fine shadow detail that traditional shadow maps miss,
/// particularly where objects are close together.
///
/// world_pos: Fragment world-space position
/// normal: Surface normal, used to start the ray clear of the surface
/// light_dir: Normalized direction toward the light
///
/// Returns: Shadow factor (0.0 = fully shadowed, 1.0 = fully lit)
fn contact_shadow_ray_march(
    world_pos: vec3<f32>,
    normal: vec3<f32>,
    light_dir: vec3<f32>,
) -> f32 {
    // Early out if contact shadows are disabled
    if contact_shadow.enabled == 0u {
        return 1.0;
    }

    // One depth value covers more of the surface further away, so both the
    // start offset and the smallest accepted gap grow with distance.
    let bias = 0.005 + calculate_view_depth(world_pos) * 0.002;
    let origin = world_pos + normal * bias;
    var occlusion = 0.0;

    // Ray march toward the light
    for (var i = 1u; i <= contact_shadow.steps; i++) {
        // Samples are closer together near the surface, where details matter
        let t = f32(i) / f32(contact_shadow.steps);
        let ray_pos = origin + light_dir * (t * t * contact_shadow.max_distance);

        // Project ray position to screen space
        let screen = project_to_screen(ray_pos);

        // Check if outside screen bounds - skip this sample
        if screen.x < 0.0 || screen.x > 1.0 || screen.y < 0.0 || screen.y > 1.0 {
            continue;
        }

        // Skip samples behind the camera
        if screen.z < 0.0 {
            continue;
        }

        // Sample the depth buffer at this screen position
        let dims = textureDimensions(depth_texture);
        let uv = screen.xy * vec2<f32>(f32(dims.x), f32(dims.y));
        let coord = vec2<i32>(
            clamp(i32(uv.x), 0, i32(dims.x) - 1),
            clamp(i32(uv.y), 0, i32(dims.y) - 1),
        );
        let sampled_depth = textureLoad(depth_texture, coord, 0).r;

        // Calculate depth difference
        // Positive = ray is behind scene geometry
        let depth_diff = screen.z - view_distance(sampled_depth);

        // Check if ray is behind scene geometry but not too far behind
        // (within the thickness threshold)
        if depth_diff > bias && depth_diff < contact_shadow.thickness + bias {
            // We hit something - calculate occlusion with distance-based fade
            // Closer hits (early steps) contribute more to shadow
            let fade = 1.0 - (f32(i) / f32(contact_shadow.steps));
            occlusion = max(occlusion, fade);
        }
    }

    // Return shadow factor: 1.0 = fully lit, lower = more shadowed
    return 1.0 - (occlusion * contact_shadow.intensity);
}

// ============================================================================
// Skybox/IBL Sampling Functions
// ============================================================================

/// Computes the reflection direction for environment sampling.
///
/// V: View direction (from surface to camera)
/// N: Surface normal
/// Returns: Reflection direction
fn compute_reflection_direction(V: vec3<f32>, N: vec3<f32>) -> vec3<f32> {
    return reflect(-V, N);
}

/// Generates a procedural sky color based on ray direction.
/// Used for IBL when no environment map is available.
///
/// direction: Normalized world-space ray direction
/// Returns: RGB sky color (in linear space)
fn sample_procedural_sky(direction: vec3<f32>) -> vec3<f32> {
    // Sky colors (in linear space)
    let sky_zenith = vec3<f32>(0.15, 0.35, 0.65);     // Deep blue at top
    let sky_horizon = vec3<f32>(0.55, 0.75, 0.95);    // Light blue at horizon
    let ground_color = vec3<f32>(0.25, 0.22, 0.20);   // Brownish gray ground

    let y = direction.y;

    var color: vec3<f32>;
    if y > 0.0 {
        // Above horizon: blend from horizon to zenith
        let t = pow(y, 0.5);
        color = mix(sky_horizon, sky_zenith, t);
    } else {
        // Below horizon: blend from horizon to ground
        let t = pow(-y, 0.5);
        color = mix(sky_horizon, ground_color, t);
    }

    return color;
}

/// Samples environment for specular IBL reflection using the split-sum approximation.
///
/// Uses the pre-filtered environment map and BRDF LUT for physically accurate
/// specular reflections with proper roughness-based blur.
///
/// N: Surface normal
/// V: View direction
/// F0: Base reflectivity
/// roughness: Material roughness
/// Returns: Specular IBL contribution
fn sample_environment_specular(N: vec3<f32>, V: vec3<f32>, F0: vec3<f32>, roughness: f32) -> vec3<f32> {
    // Calculate reflection direction
    let R = compute_reflection_direction(V, N);

    // Sample pre-filtered environment at reflection direction
    // Higher roughness = higher mip level = more blur
    let prefiltered = sample_prefiltered(R, roughness);

    // Sample BRDF LUT for integration factors
    let NdotV = max(dot(N, V), 0.0);
    let env_brdf = sample_brdf_lut(NdotV, roughness);

    // Use roughness-aware Fresnel for better edge appearance
    let F = fresnel_schlick_roughness(NdotV, F0, roughness);

    // Apply split-sum approximation:
    // specular = prefiltered * (F * scale + bias)
    return prefiltered * (F * env_brdf.x + env_brdf.y);
}

/// Samples environment for diffuse IBL using the pre-convolved irradiance map.
///
/// The irradiance map contains the hemisphere-integrated incoming light,
/// providing physically accurate diffuse ambient lighting.
///
/// N: Surface normal
/// albedo: Surface albedo color
/// metallic: Metallic factor (metals don't have diffuse IBL)
/// Returns: Diffuse IBL contribution
fn sample_environment_diffuse(N: vec3<f32>, albedo: vec3<f32>, metallic: f32) -> vec3<f32> {
    // Sample pre-convolved irradiance map in normal direction
    let irradiance = sample_irradiance(N);

    // Non-metallic surfaces have diffuse IBL
    // Metals have no diffuse reflection (kD = 0 when metallic = 1)
    let kD = (1.0 - metallic);

    // The map stores irradiance / PI (a cosine-weighted average), so the PI of
    // the Lambertian BRDF is already included.
    return kD * albedo * irradiance;
}

// ============================================================================
// Irradiance Map Sampling (for diffuse IBL)
// ============================================================================
// The following functions are for use with the irradiance map texture.
// Uncomment when full IBL is enabled.

/// Samples the pre-convolved irradiance map for diffuse IBL.
///
/// The irradiance map stores the integral of incoming radiance over the
/// hemisphere weighted by cos(theta). This gives us the diffuse lighting
/// contribution from the environment in a single texture lookup.
///
/// N: Surface normal direction
/// Returns: Irradiance (RGB) from the environment in the normal direction
fn sample_irradiance(N: vec3<f32>) -> vec3<f32> {
    return textureSample(irradiance_map, ibl_sampler, N).rgb;
}

/// Computes the diffuse IBL contribution using the irradiance map.
///
/// This function samples the pre-convolved irradiance map and applies
/// the diffuse BRDF (Lambertian) with energy conservation.
///
/// N: Surface normal
/// albedo: Surface albedo (base color)
/// metallic: Metallic factor (metals have no diffuse reflection)
/// Returns: Diffuse IBL contribution
// fn compute_diffuse_ibl(N: vec3<f32>, albedo: vec3<f32>, metallic: f32) -> vec3<f32> {
//     // Sample pre-convolved irradiance from the irradiance map
//     let irradiance = sample_irradiance(N);
//
//     // Diffuse coefficient: non-metallic surfaces have diffuse reflection
//     // Metals have no diffuse IBL (kD = 0 when metallic = 1)
//     let kD = (1.0 - metallic);
//
//     // Apply Lambertian diffuse BRDF: albedo / PI
//     // Note: The PI factor is sometimes baked into the irradiance map or
//     // handled differently depending on convention. Here we apply it
//     // explicitly for correctness.
//     return kD * albedo * irradiance / PI;
// }

/// Computes the full diffuse IBL with Fresnel consideration.
///
/// This version accounts for the Fresnel effect at grazing angles,
/// where more light is reflected specularly and less is available
/// for diffuse. Use this for more physically accurate results.
///
/// N: Surface normal
/// V: View direction (from surface to camera)
/// albedo: Surface albedo (base color)
/// metallic: Metallic factor
/// F0: Base reflectivity at normal incidence
/// roughness: Surface roughness
/// Returns: Diffuse IBL contribution with Fresnel consideration
// fn compute_diffuse_ibl_fresnel(
//     N: vec3<f32>,
//     V: vec3<f32>,
//     albedo: vec3<f32>,
//     metallic: f32,
//     F0: vec3<f32>,
//     roughness: f32
// ) -> vec3<f32> {
//     // Sample pre-convolved irradiance
//     let irradiance = sample_irradiance(N);
//
//     // Calculate Fresnel term at the surface normal direction
//     // This tells us how much light is reflected vs refracted
//     let NdotV = max(dot(N, V), 0.0);
//     let F = fresnel_schlick_roughness(NdotV, F0, roughness);
//
//     // kS is specular reflection ratio (Fresnel)
//     // kD is diffuse ratio (energy conservation: what's not reflected)
//     let kS = F;
//     let kD = (vec3<f32>(1.0) - kS) * (1.0 - metallic);
//
//     // Lambertian diffuse with irradiance
//     return kD * albedo * irradiance / PI;
// }

// ============================================================================
// Fog Calculation Functions
// ============================================================================

/// Extracts fog mode from the uniform (stored as f32 bit pattern).
/// Returns: 0 = linear, 1 = exponential, 2 = exponential squared
fn get_fog_mode() -> u32 {
    return u32(fog.mode_enabled.x);
}

/// Checks if fog is enabled.
fn is_fog_enabled() -> bool {
    return u32(fog.mode_enabled.y) == 1u;
}

/// Calculates the distance-based fog factor.
///
/// distance: Distance from camera to fragment
/// Returns: Fog factor (0.0 = fully fogged, 1.0 = no fog)
fn calculate_fog_factor(distance: f32) -> f32 {
    let mode = get_fog_mode();
    let density = fog.color_density.w;
    let start = fog.distance_params.x;
    let end = fog.distance_params.y;

    switch mode {
        case 0u: {
            // Linear fog: smooth transition between start and end
            return clamp((end - distance) / (end - start), 0.0, 1.0);
        }
        case 1u: {
            // Exponential fog
            return exp(-density * distance);
        }
        case 2u: {
            // Exponential squared fog (more aggressive falloff)
            let d = density * distance;
            return exp(-d * d);
        }
        default: {
            return 1.0;
        }
    }
}

/// Calculates the height-based fog factor.
///
/// Height fog makes fog denser near the ground and thinner at higher altitudes.
/// This creates realistic valley fog or ground mist effects.
///
/// world_pos: World-space position of the fragment
/// Returns: Height fog multiplier (0.0 = full height fog effect, 1.0 = no height effect)
fn calculate_height_fog(world_pos: vec3<f32>) -> f32 {
    let height_falloff = fog.distance_params.z;
    let base_height = fog.distance_params.w;

    // If height falloff is zero or negative, skip height fog
    if height_falloff <= 0.0 {
        return 1.0;
    }

    let height_diff = world_pos.y - base_height;
    if height_diff > 0.0 {
        // Above base height: fog diminishes with altitude
        return exp(-height_falloff * height_diff);
    }
    // At or below base height: full fog effect
    return 1.0;
}

/// Applies fog to a color based on world position and camera position.
///
/// This function combines distance fog and height fog to create atmospheric effects.
/// The fog is applied in linear HDR space before tonemapping.
///
/// color: The input color (after lighting calculations)
/// world_pos: World-space position of the fragment
/// camera_pos: World-space camera position
/// Returns: Color with fog applied
fn apply_fog(color: vec3<f32>, world_pos: vec3<f32>, camera_pos: vec3<f32>) -> vec3<f32> {
    // Early out if fog is disabled
    if !is_fog_enabled() {
        return color;
    }

    // Calculate distance from camera to fragment
    let distance = length(world_pos - camera_pos);

    // Calculate distance-based fog factor
    let distance_fog = calculate_fog_factor(distance);

    // Calculate height-based fog factor
    let height_fog = calculate_height_fog(world_pos);

    // Combine distance and height fog
    // Height fog reduces the distance fog effect at higher altitudes
    let fog_factor = 1.0 - (1.0 - distance_fog) * height_fog;

    // Get fog color from uniform
    let fog_color = fog.color_density.xyz;

    // Mix between fog color and scene color
    // fog_factor = 1.0 means no fog (original color)
    // fog_factor = 0.0 means full fog (fog color)
    return mix(fog_color, color, fog_factor);
}

// ============================================================================
// Lighting Calculation Functions
// ============================================================================

/// Calculate Cook-Torrance BRDF for a single light
/// Returns the outgoing radiance contribution from this light
fn calculate_brdf(
    N: vec3<f32>,           // Surface normal
    V: vec3<f32>,           // View direction
    L: vec3<f32>,           // Light direction (towards light)
    radiance: vec3<f32>,    // Incoming light radiance
    albedo: vec3<f32>,      // Surface albedo
    metallic: f32,          // Metallic factor
    roughness: f32,         // Roughness factor
    F0: vec3<f32>           // Base reflectivity
) -> vec3<f32> {
    // Half-vector between view and light
    let H = normalize(V + L);

    // Key dot products
    let NdotL = max(dot(N, L), 0.0);
    let NdotV = max(dot(N, V), 0.0);
    let HdotV = max(dot(H, V), 0.0);

    // Skip if light is behind surface
    if NdotL <= 0.0 {
        return vec3<f32>(0.0);
    }

    // Cook-Torrance BRDF components
    let D = distribution_ggx(N, H, roughness);
    let G = geometry_smith(N, V, L, roughness);
    let F = fresnel_schlick(HdotV, F0);

    // Specular component (Cook-Torrance)
    let numerator = D * G * F;
    let denominator = 4.0 * NdotV * NdotL + 0.0001;
    let specular = numerator / denominator;

    // Diffuse component
    // kS is the specular reflection ratio (from Fresnel)
    let kS = F;
    // kD is the diffuse ratio (energy conservation)
    // Metallic surfaces have no diffuse reflection
    var kD = (vec3<f32>(1.0) - kS) * (1.0 - metallic);

    // Lambertian diffuse
    let diffuse = kD * albedo / PI;

    // Combine and scale by light
    return (diffuse + specular) * radiance * NdotL;
}

/// Calculate contribution from directional lights
/// world_pos: Fragment world-space position (for contact shadows)
/// shadow_factor: Shadow attenuation (0.0 = fully shadowed, 1.0 = fully lit)
///                Applied to the first directional light (primary shadow caster)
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

        // Light direction points toward the light (opposite of light's direction)
        let L = normalize(-light.direction.xyz);
        let radiance = light.color.xyz;

        var contribution = calculate_brdf(N, V, L, radiance, albedo, metallic, roughness, F0);

        // Apply shadow only to the first directional light (primary sun/shadow caster)
        if i == 0u {
            // Combine shadow map factor with contact shadows
            // Take the darker shadow (minimum value) for combined effect
            let contact = contact_shadow_ray_march(world_pos, N, L);
            let combined_shadow = min(shadow_factor, contact);
            contribution = contribution * combined_shadow;
        }

        result = result + contribution;
    }

    return result;
}

/// Calculate contribution from point lights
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

        // Calculate light direction and distance
        let light_vec = light.position.xyz - world_pos;
        let distance = length(light_vec);
        let L = normalize(light_vec);

        // Early out if beyond range
        if distance > light.position.w {
            continue;
        }

        // Calculate attenuation
        let attenuation = point_light_attenuation(distance, light.position.w);
        var radiance = light.color.xyz * attenuation;

        // color.w is the first shadow map layer plus one, or zero for none
        if light.color.w > 0.5 && dot(N, L) > 0.0 {
            let layer = u32(light.color.w) - 1u + point_shadow_face(-light_vec);
            radiance = radiance * sample_local_shadow(layer, world_pos, N, light_vec);
        }

        result = result + calculate_brdf(N, V, L, radiance, albedo, metallic, roughness, F0);
    }

    return result;
}

/// Calculate contribution from spot lights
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

        // Calculate light direction and distance
        let light_vec = light.position.xyz - world_pos;
        let distance = length(light_vec);
        let L = normalize(light_vec);

        // Early out if beyond range
        if distance > light.position.w {
            continue;
        }

        // Calculate spot falloff
        let spot_falloff = spot_light_falloff(-L, light.direction.xyz, light.params.x, light.params.y);

        // Skip if outside cone
        if spot_falloff <= 0.0 {
            continue;
        }

        // Calculate distance attenuation
        let distance_attenuation = point_light_attenuation(distance, light.position.w);

        // Combined radiance
        var radiance = light.color.xyz * distance_attenuation * spot_falloff;

        // params.z is the shadow map layer plus one, or zero for none
        if light.params.z > 0.5 && dot(N, L) > 0.0 {
            let layer = u32(light.params.z) - 1u;
            radiance = radiance * sample_local_shadow(layer, world_pos, N, light_vec);
        }

        result = result + calculate_brdf(N, V, L, radiance, albedo, metallic, roughness, F0);
    }

    return result;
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
    return u32(model.texture_params.x);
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

    // Sample normal map and convert from [0, 1] to [-1, 1]
    let sampled_normal = textureSample(normal_texture, material_sampler, uv).xyz;
    var tangent_normal = sampled_normal * 2.0 - 1.0;

    // Apply normal scale (strength)
    tangent_normal = vec3<f32>(tangent_normal.xy * normal_scale, tangent_normal.z);

    // Transform from tangent space to world space
    let world_normal = TBN * tangent_normal;

    return normalize(world_normal);
}

// ============================================================================
// Fragment Shader
// ============================================================================

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Get texture flags to determine which textures are available
    let texture_flags = get_texture_flags();

    // -------------------------------------------------------------------------
    // Sample Base Color
    // -------------------------------------------------------------------------
    var base_color = model.base_color;
    if has_texture(texture_flags, HAS_BASE_COLOR_TEXTURE) {
        // Sample base color texture and multiply with uniform base color
        let sampled_color = textureSample(base_color_texture, material_sampler, in.uv);
        base_color = base_color * sampled_color;
    }
    let albedo = base_color.rgb;
    let alpha = base_color.a;

    // Alpha testing: cut holes instead of blending
    let alpha_cutoff = model.texture_params.z;
    if alpha_cutoff > 0.0 && alpha < alpha_cutoff {
        discard;
    }

    // -------------------------------------------------------------------------
    // Sample Metallic-Roughness
    // -------------------------------------------------------------------------
    // metallic_roughness: x = metallic, y = roughness, z = emissive_strength, w = normal_scale
    var metallic = model.metallic_roughness.x;
    var roughness = model.metallic_roughness.y;

    if has_texture(texture_flags, HAS_METALLIC_ROUGHNESS_TEXTURE) {
        // glTF convention: G channel = roughness, B channel = metallic
        let mr_sample = textureSample(metallic_roughness_texture, material_sampler, in.uv);
        roughness = roughness * mr_sample.g;
        metallic = metallic * mr_sample.b;
    }

    // Clamp roughness to prevent numerical issues
    roughness = clamp(roughness, MIN_ROUGHNESS, 1.0);

    // Calculate surface normal
    // Use normal mapping if normal texture is available, otherwise use vertex normal
    var N: vec3<f32>;
    if has_texture(texture_flags, HAS_NORMAL_TEXTURE) {
        // Apply normal mapping using TBN matrix
        // Normal scale is stored in metallic_roughness.w
        let normal_scale = model.metallic_roughness.w;
        N = apply_normal_mapping(
            in.world_tangent,
            in.world_normal,
            in.bitangent_sign,
            in.uv,
            normal_scale
        );
    } else {
        // Use interpolated vertex normal
        N = normalize(in.world_normal);
    }

    // View direction (from surface to camera)
    let V = normalize(in.view_direction);

    // Calculate F0 (base reflectivity)
    // Dielectrics have F0 of ~0.04, metals use albedo as F0
    let dielectric_F0 = vec3<f32>(0.04);
    let F0 = mix(dielectric_F0, albedo, metallic);

    // Calculate view-space depth for cascade selection
    let view_depth = calculate_view_depth(in.world_position);

    // Sample shadow map for directional light shadows
    // Use CSM if cascades are configured, otherwise fall back to legacy shadow map
    var shadow_factor: f32 = 1.0;
    if csm.cascade_count > 0u {
        // Use Cascaded Shadow Maps for better quality over large distances
        shadow_factor = sample_csm(in.world_position, normalize(in.world_normal), view_depth);
    } else if shadow_data.shadow_map_size > 0.0 {
        // Fall back to legacy single shadow map with PCF
        shadow_factor = sample_shadow_pcf(in.world_position);
    }

    // Accumulate lighting contributions
    var Lo = vec3<f32>(0.0);

    // Directional lights (with shadow and contact shadow applied to primary light)
    Lo = Lo + calculate_directional_lights(in.world_position, N, V, albedo, metallic, roughness, F0, shadow_factor);

    // Point lights
    Lo = Lo + calculate_point_lights(in.world_position, N, V, albedo, metallic, roughness, F0);

    // Spot lights
    Lo = Lo + calculate_spot_lights(in.world_position, N, V, albedo, metallic, roughness, F0);

    // Ambient lighting (simple approximation)
    // Note: Ambient is NOT affected by shadows (indirect lighting approximation)
    // Occlusion only blocks indirect light.
    var occlusion = 1.0;
    if has_texture(texture_flags, HAS_OCCLUSION_TEXTURE) {
        let sampled = textureSample(occlusion_texture, material_sampler, in.uv).r;
        occlusion = mix(1.0, sampled, model.texture_params.y);
    }
    let occlusion_size = vec2<i32>(textureDimensions(screen_occlusion));
    let occlusion_pixel = min(vec2<i32>(in.clip_position.xy), occlusion_size - vec2<i32>(1));
    occlusion = min(occlusion, textureLoad(screen_occlusion, occlusion_pixel, 0).r);

    // Ambient light is diffuse, which metals do not reflect
    let ambient = lighting.ambient_color.xyz * albedo * (1.0 - metallic) * occlusion;

    // IBL (Image-Based Lighting) contribution
    // Specular IBL: environment reflections on metallic surfaces
    let ibl_specular = sample_environment_specular(N, V, F0, roughness) * occlusion;
    // Diffuse IBL: ambient lighting from environment
    let ibl_diffuse = sample_environment_diffuse(N, albedo, metallic) * occlusion;

    // Emissive contribution
    // emissive_strength is stored in metallic_roughness.z
    let emissive_strength = model.metallic_roughness.z;
    var emissive = model.emissive_color.xyz * emissive_strength;
    if has_texture(texture_flags, HAS_EMISSIVE_TEXTURE) {
        emissive = emissive * textureSample(emissive_texture, material_sampler, in.uv).rgb;
    }

    // Final color: direct lighting + ambient + IBL + emissive
    // Output raw linear HDR values - tonemapping and gamma are handled by post-processing
    var final_color = ambient + Lo + ibl_specular + ibl_diffuse + emissive;

    // Apply fog BEFORE tonemapping (in linear HDR space)
    // Note: Fog is applied after all lighting to correctly fade distant objects
    final_color = apply_fog(final_color, in.world_position, camera.camera_position.xyz);

    return vec4<f32>(final_color, alpha);
}
