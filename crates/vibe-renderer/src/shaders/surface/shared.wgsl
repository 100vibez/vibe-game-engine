// The part of the shader of lit surfaces that every version of every slot shares: the
// camera, the lights and their clusters, the BRDF, the light of the sky, and `light_of`.
//
// `SurfaceShader::source` (pbr/surface_shader.rs) joins it with one file of each slot that
// reaches into it, and with the entry points. The slots are called through `sun_reaches`,
// `lamp_reaches`, `contact_reaches`, `screen_occlusion_at`, `light_around` and
// `air_between`.

// ============================================================================
// Constants
// ============================================================================

const PI: f32 = 3.14159265359;
const MAX_DIRECTIONAL_LIGHTS: u32 = 4u;
// Blocks of the view that lamps are sorted into (light_clusters.rs)
const CLUSTER_COLUMNS: u32 = 16u;
const CLUSTER_ROWS: u32 = 9u;
const CLUSTER_SLICES: u32 = 24u;

// The brightest light that the HDR picture can hold.
const MAX_LIGHT: f32 = 65504.0;

// Minimum roughness to prevent divide-by-zero in specular calculations
const MIN_ROUGHNESS: f32 = 0.04;
// Light that a surface with a refractive index of 1.5 reflects straight back.
const DIELECTRIC_F0: f32 = 0.04;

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
    inverse_view_proj: mat4x4<f32>,
    // The factor of the exposure of the camera (x)
    exposure: vec4<f32>,
}

// Light structures
struct DirectionalLight {
    direction: vec4<f32>,
    color: vec4<f32>,
}

// A point or spot light. NOTE: This struct must match LampUniform in light_uniform.rs exactly!
struct Lamp {
    // Place (xyz) and range (w)
    position: vec4<f32>,
    direction: vec4<f32>,
    // Light (rgb), and the first layer of its shadow maps plus one (w), or 0
    color: vec4<f32>,
    // Cosines of the inner and outer angle, 1 for shadow maps in six directions, and the
    // number of the set of objects that it shines through plus one, or 0 for none
    cone: vec4<f32>,
}

// Group 1: Lighting data
// NOTE: This struct must match LightingUniform in light_uniform.rs exactly!
struct LightingUniform {
    ambient_color: vec4<f32>,
    directional_lights: array<DirectionalLight, 4>,
    num_directional: u32,
    num_lamps: u32,
    // The factor that all light was multiplied by, from the exposure of the camera
    exposure: f32,
    _padding: u32,
    // First distance, slices for each factor of e, the distance of the last lamp, and the
    // distance from the camera that they are counted from (light_clusters.rs)
    clusters: vec4<f32>,
}

// ============================================================================
// Bind Groups
// ============================================================================

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(1) @binding(0) var<uniform> lighting: LightingUniform;
@group(1) @binding(1) var<storage, read> lamps: array<Lamp>;
// For each block the first entry and their number, and then the entries: numbers of lamps
@group(1) @binding(2) var<storage, read> lamp_lists: array<u32>;

// Group 5: Full IBL textures for physically-accurate environment lighting
// - BRDF LUT: Pre-computed specular BRDF integration (split-sum approximation)
// - Irradiance map: Pre-convolved diffuse environment lighting
// - Prefilter map: Pre-filtered specular environment with roughness mip levels
@group(5) @binding(0) var brdf_lut: texture_2d<f32>;
@group(5) @binding(1) var brdf_lut_sampler: sampler;
@group(5) @binding(2) var irradiance_map: texture_cube<f32>;
@group(5) @binding(3) var ibl_sampler: sampler;
@group(5) @binding(4) var prefilter_map: texture_cube<f32>;

// Group 6: Fog parameters (fog.wgsl)
@group(6) @binding(0) var<uniform> fog: FogParams;

/// The average light of the sky around the fog: the mean of the light on a matt surface that
/// faces up and one that faces down, which is the radiance of a sky that is the same in all
/// directions (ADR-0129).
fn fog_sky_light() -> vec3<f32> {
    let up = textureSampleLevel(irradiance_map, ibl_sampler, vec3<f32>(0.0, 1.0, 0.0), 0.0).rgb;
    let down = textureSampleLevel(irradiance_map, ibl_sampler, vec3<f32>(0.0, -1.0, 0.0), 0.0).rgb;
    return 0.5 * (up + down);
}

// ============================================================================
// The Camera
// ============================================================================

/// Whether the camera draws in orthographic projection: its rays are parallel.
fn is_orthographic() -> bool {
    return camera.projection[3].w != 0.0;
}

/// Where the ray of the camera that sees a place starts: the camera's position in
/// perspective, and the point of the plane of an orthographic camera behind the place. The
/// air and the fog between the two are those that the place is seen through.
fn eye_of(position: vec3<f32>) -> vec3<f32> {
    if is_orthographic() {
        let depth = -(camera.view * vec4<f32>(position, 1.0)).z;
        return position + toward_viewer(position) * depth;
    }
    return camera.camera_position.xyz;
}

/// The direction from a place towards the camera that sees it: towards the camera's position
/// in perspective, and against the view of an orthographic camera, whose rays are parallel
/// and do not depend on how far back it stands (REQ-RND-058).
fn toward_viewer(position: vec3<f32>) -> vec3<f32> {
    if is_orthographic() {
        return normalize(vec3<f32>(camera.view[0].z, camera.view[1].z, camera.view[2].z));
    }
    return normalize(camera.camera_position.xyz - position);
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

/// Part of the facets that neither the light nor the camera is hidden from, over
/// 4 NdotL NdotV. Height-correlated Smith term of GGX (Heitz 2014).
fn visibility_smith(NdotV: f32, NdotL: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let light = NdotL * sqrt(NdotV * NdotV * (1.0 - a2) + a2);
    let view = NdotV * sqrt(NdotL * NdotL * (1.0 - a2) + a2);
    return 0.5 / max(light + view, 1e-6);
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

// ============================================================================
// BRDF LUT Sampling (for IBL)
// ============================================================================

// Maximum mip level for the pre-filtered environment map
// The map has 5 levels (MIRRORED_LEVELS), so the last one is 4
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

/// How a surface shares out the light, seen from the camera.
struct SurfaceEnergy {
    /// Part of evenly bright surroundings that is reflected.
    reflected: vec3<f32>,
    /// Factor for the light that is reflected more than once between facets, which
    /// the GGX model leaves out (Turquin 2019).
    repeated: vec3<f32>,
    /// Part of the light that enters a surface that is not a metal.
    entered: f32,
}

// Set at the beginning of the fragment shader, and the same for all lights.
var<private> energy: SurfaceEnergy;
// Normal of the surface itself, without its normal map.
var<private> flat_normal: vec3<f32>;

fn surface_energy(NdotV: f32, roughness: f32, F0: vec3<f32>) -> SurfaceEnergy {
    let table = sample_brdf_lut(NdotV, roughness);
    // What a white surface reflects, without and with the repeated part.
    let single = table.x + table.y;
    let missing = 1.0 / single - 1.0;
    let dielectric = (DIELECTRIC_F0 * table.x + table.y) * (1.0 + DIELECTRIC_F0 * missing);
    var result: SurfaceEnergy;
    result.repeated = 1.0 + F0 * missing;
    result.reflected = (F0 * table.x + table.y) * result.repeated;
    result.entered = 1.0 - dielectric;
    return result;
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

/// Light that arrives from the surroundings.
struct Surroundings {
    /// What a matt surface reflects.
    matt: vec3<f32>,
    /// What is seen in the mirror direction, blurred by the roughness.
    mirrored: vec3<f32>,
}

// ============================================================================
// Irradiance Map Sampling (for diffuse IBL)
// ============================================================================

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

/// The same without the need that neighbouring pixels do it, too.
fn sample_irradiance_level(N: vec3<f32>) -> vec3<f32> {
    return textureSampleLevel(irradiance_map, ibl_sampler, N, 0.0).rgb;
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
    let NdotV = max(dot(N, V), 1e-4);
    let HdotV = max(dot(H, V), 0.0);

    // A normal map can turn a surface towards a light that is behind it.
    if NdotL <= 0.0 || dot(flat_normal, L) <= 0.0 {
        return vec3<f32>(0.0);
    }

    // Light that the facets reflect once, and what comes back after more times.
    let D = distribution_ggx(N, H, roughness);
    let F = fresnel_schlick(HdotV, F0);
    let specular = D * visibility_smith(NdotV, NdotL, roughness) * F * energy.repeated;

    // What is not reflected enters the surface. Metals swallow it.
    let diffuse = albedo * (1.0 - metallic) * energy.entered / PI;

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
            let contact = contact_reaches(world_pos, N, L);
            let combined_shadow = min(shadow_factor, contact);
            contribution = contribution * combined_shadow;
        }

        result = result + contribution;
    }

    return result;
}

// Whether every lamp of the scene is taken, in place of those of the camera's blocks. The
// capture of a reflection probe sees all directions, and lists every lamp in order (ADR-0095).
override ALL_LAMPS: bool = false;

/// The list of lamps near a place: its first entry and their number.
fn lamps_near(position: vec3<f32>) -> vec2<u32> {
    if ALL_LAMPS {
        return vec2<u32>(0u, lighting.num_lamps);
    }
    let distance = -(camera.view * vec4<f32>(position, 1.0)).z - lighting.clusters.w;
    if lighting.num_lamps == 0u || distance > lighting.clusters.z {
        return vec2<u32>(0u);
    }
    let clip = camera.view_proj * vec4<f32>(position, 1.0);
    let screen = clamp(clip.xy / clip.w * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(0.9999));
    let tile = vec2<u32>(screen * vec2<f32>(f32(CLUSTER_COLUMNS), f32(CLUSTER_ROWS)));
    var slice = 0u;
    if distance > lighting.clusters.x {
        let logarithm = log(distance / lighting.clusters.x);
        slice = min(1u + u32(logarithm * lighting.clusters.y), CLUSTER_SLICES - 1u);
    }
    let block = (slice * CLUSTER_ROWS + tile.y) * CLUSTER_COLUMNS + tile.x;
    return vec2<u32>(lamp_lists[2u * block], lamp_lists[2u * block + 1u]);
}

/// Light of the point and spot lights
fn calculate_lamps(
    world_pos: vec3<f32>,
    N: vec3<f32>,
    V: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    F0: vec3<f32>,
    pixel: vec2<i32>
) -> vec3<f32> {
    var result = vec3<f32>(0.0);
    let list = lamps_near(world_pos);
    for (var i = 0u; i < list.y; i = i + 1u) {
        let lamp_index = lamp_lists[list.x + i];
        let lamp = lamps[lamp_index];
        let light_vec = lamp.position.xyz - world_pos;
        let distance = length(light_vec);
        if distance > lamp.position.w {
            continue;
        }
        let L = light_vec / max(distance, 1e-5);
        // A normal map can face the lamp even when the surface faces away.
        if dot(N, L) <= 0.0 || dot(flat_normal, L) <= 0.0 {
            continue;
        }
        let cone = spot_light_falloff(-L, lamp.direction.xyz, lamp.cone.x, lamp.cone.y);
        if cone <= 0.0 {
            continue;
        }
        var radiance = lamp.color.rgb * cone * point_light_attenuation(distance, lamp.position.w);
        radiance *= lamp_reaches(lamp, lamp_index, pixel, world_pos, N, light_vec);
        result += calculate_brdf(N, V, L, radiance, albedo, metallic, roughness, F0);
    }
    return result;
}

// ============================================================================
// Fragment Shader
// ============================================================================

/// A place on a surface, ready to be lit.
struct Surface {
    position: vec3<f32>,
    // To the camera
    viewer: vec3<f32>,
    // With the normal map
    normal: vec3<f32>,
    // Of the surface itself
    flat_normal: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    // With the exposure of the camera
    emissive: vec3<f32>,
    // Part of the surroundings that the material leaves open
    occlusion: f32,
    // Place in the picture
    pixel: vec2<i32>,
}

/// What the air between the camera and a place does to the light from there: the part that
/// it lets through, and the light that it scatters towards the camera on the way. The slot
/// `air` gives it (`air_between`).
struct Air {
    through: vec3<f32>,
    light: vec3<f32>,
}

/// The light of a place as the camera receives it through `air`.
fn through_air(light: vec3<f32>, air: Air) -> vec3<f32> {
    return light * air.through + air.light;
}

/// Light that a surface sends to the camera, before tone mapping.
/// How bright the mirrored surroundings are in the result of `light_of`. The pass for
/// reflections takes them away where it knows better.
var<private> mirrored_light: f32;

// Only thin panes in the transparent pass send this share through the surface.
var<private> transmission: f32;
var<private> through_pane: vec3<f32>;

fn light_of(surface: Surface) -> vec3<f32> {
    let N = surface.normal;
    let V = surface.viewer;
    let albedo = surface.albedo * (1.0 - transmission);
    let metallic = surface.metallic;
    let roughness = clamp(surface.roughness, MIN_ROUGHNESS, 1.0);
    let F0 = mix(vec3<f32>(DIELECTRIC_F0), surface.albedo, metallic);
    flat_normal = surface.flat_normal;
    energy = surface_energy(max(dot(N, V), 1e-4), roughness, F0);

    // Light from the sun and from lamps
    let sun = sun_reaches(surface.position, flat_normal);
    var light = calculate_directional_lights(surface.position, N, V, albedo, metallic, roughness, F0, sun);
    light += calculate_lamps(surface.position, N, V, albedo, metallic, roughness, F0, surface.pixel);

    // Occlusion only blocks light from the surroundings.
    let screen = screen_occlusion_at(surface.pixel);
    let occlusion = min(surface.occlusion, screen);

    // Light from the surroundings. Metals have no diffuse reflection.
    let reflected = compute_reflection_direction(V, N);
    let surroundings = light_around(surface.position, N, V, reflected, roughness);
    let matt = lighting.ambient_color.xyz + energy.entered * surroundings.matt;
    light += albedo * (1.0 - metallic) * matt * occlusion;
    let mirrored = energy.reflected * surroundings.mirrored * occlusion;
    light += mirrored;

    // The air and fog are light, too, so they come before tone mapping. The fog of the
    // scene is nearer to the camera than the air of the sky, which reaches far.
    // The glow arrives with the exposure of the camera, as the lights have it.
    let eye = eye_of(surface.position);
    let glow = surface.emissive;
    // The background already contains the light between the eye and the
    // pane. Add back just the share lost when tinting that background.
    through_pane = transmission * (1.0 - metallic) * energy.entered * surface.albedo;
    var air = air_between(surface.position);
    air.light *= 1.0 - through_pane;
    var foggy = through_air(light + glow, air);
    var without = through_air(light + glow - mirrored, air);
    if is_fog_enabled() {
        var fogged = fog_between(surface.position, eye);
        fogged.light *= 1.0 - through_pane;
        foggy = through_fog(foggy, fogged);
        without = through_fog(without, fogged);
    }
    mirrored_light = dot(foggy - without, vec3<f32>(0.2126, 0.7152, 0.0722));
    return min(foggy, vec3<f32>(MAX_LIGHT));
}
