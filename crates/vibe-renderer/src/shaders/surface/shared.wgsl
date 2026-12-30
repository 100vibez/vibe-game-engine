// The part of the shader of lit surfaces that every version of every slot shares: the
// camera, the lights and their clusters, the BRDF, the light of the sky, and `light_of`.
//
// `SurfaceShader::source` (pbr/surface_shader.rs) joins it with one file of each slot that
// reaches into it, and with the entry points. The slots are called through `sun_reaches`,
// `lamp_reaches`, `contact_reaches`, `screen_occlusion_at`, `light_around`, `air_between`
// and the functions of the clear coat (`coat_none.wgsl`).

// ============================================================================
// Constants
// ============================================================================

const PI: f32 = 3.14159265359;
const MAX_DIRECTIONAL_LIGHTS: u32 = 4u;

// The brightest light that the HDR picture can hold.
const MAX_LIGHT: f32 = 65504.0;

// Minimum roughness to prevent divide-by-zero in specular calculations
const MIN_ROUGHNESS: f32 = 0.04;
// Light that a surface with a refractive index of 1.5 reflects straight back.
const DIELECTRIC_F0: f32 = 0.04;

// ============================================================================
// Uniform Structures
// ============================================================================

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
// How open the sky is in the mirror direction, as far as the light probes know.
var<private> sky_open: f32;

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
    /// What arrives on the far side of a surface that passes light (REQ-RND-154).
    behind: vec3<f32>,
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

/// The light on level ground in the open, in the units of the irradiance map: that of the
/// sky from above, the ambient light, and the directional lights without a shadow.
fn light_on_level_ground() -> vec3<f32> {
    var level = sample_irradiance_level(vec3<f32>(0.0, 1.0, 0.0)) + lighting.ambient_color.xyz;
    let count = min(lighting.num_directional, MAX_DIRECTIONAL_LIGHTS);
    for (var i = 0u; i < count; i = i + 1u) {
        let light = lighting.directional_lights[i];
        level += light.color.xyz * max(-light.direction.y, 0.0) / PI;
    }
    return level;
}

/// The light `sky` of the sky on a face with the normal `N`, with the ground of the scene in
/// the place of the lower half of the picture of the sky (REQ-RND-168): the colour of the
/// ground times the light on level ground, by the part of that half that the face sees. A
/// scene that states no colour keeps `sky`, and so does a face that looks straight up.
fn sky_over_ground(sky: vec3<f32>, N: vec3<f32>) -> vec3<f32> {
    if lighting.ground == 0u {
        return sky;
    }
    let below = 0.5 - 0.5 * N.y;
    // A face within about a tenth of a degree of straight up counts as up. Where all pixels
    // are lit at once, the normal of such a face can come back a step or two of a float
    // below 1, and its light is to stay as it is to the last bit.
    if below < 1e-6 {
        return sky;
    }
    // Ten bits for each part of the colour, red in the lowest (`Lighting::set_ground`).
    let parts = vec3<u32>(lighting.ground, lighting.ground >> 10u, lighting.ground >> 20u);
    let ground = vec3<f32>(parts & vec3<u32>(1023u)) / 1023.0;
    let lower = sample_irradiance_level(vec3<f32>(0.0, -1.0, 0.0));
    return max(sky + below * (ground * light_on_level_ground() - lower), vec3<f32>(0.0));
}

/// The light of the sky on a matt face with the normal `N`, over the ground of the scene.
fn ambient_on(N: vec3<f32>) -> vec3<f32> {
    return sky_over_ground(sample_irradiance(N), N);
}

/// The same without the need that neighbouring pixels do it, too.
fn ambient_level_on(N: vec3<f32>) -> vec3<f32> {
    return sky_over_ground(sample_irradiance_level(N), N);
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

        // Only the first directional light casts shadows (the sun). The shadow map and the
        // contact shadow are combined by taking the darker.
        var reach = 1.0;
        if i == 0u {
            reach = min(shadow_factor, contact_reaches(world_pos, N, L));
        }
        // The look of the surface decides what the light makes of it (ADR-0218).
        let lit = sun_lit(N, V, L, radiance, albedo, metallic, roughness, F0, reach, i == 0u);
        result = result + sun_on_coat(lit, V, L, radiance * reach);
    }

    return result;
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
        let flat_cosine = dot(flat_normal, L);
        // More than zero for a lamp behind a thin surface, which lights its far side.
        let passes = lamp_passes(dot(N, L), flat_cosine);
        let dark = lamp_is_behind(dot(N, L), flat_cosine) && coat_is_dark(flat_cosine);
        if dark && passes <= 0.0 {
            continue;
        }
        let cone = spot_light_falloff(-L, lamp.direction.xyz, lamp.cone.x, lamp.cone.y);
        if cone <= 0.0 {
            continue;
        }
        let radiance = lamp.color.rgb * cone * point_light_attenuation(distance, lamp.position.w);
        // The shadow is looked up on the side of the surface that the lamp lights.
        let lit_side = select(flat_normal, -flat_normal, passes > 0.0);
        let reach = lamp_reaches(lamp, lamp_index, pixel, world_pos, lit_side, light_vec);
        if passes > 0.0 {
            result += under_coat(lamp_through(radiance * reach * passes));
            // A look can light the near side from a lamp behind it, too (ADR-0218).
            if dark {
                continue;
            }
        }
        let lit = lamp_lit(N, V, L, radiance, albedo, metallic, roughness, F0, reach);
        result += lamp_on_coat(lit, V, L, radiance * reach);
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
    // Row of the look in the table of the scene, 0 for a material that names none (ADR-0218)
    look: u32,
    // How much of a clear coat lies over it, and the roughness of the coat (REQ-RND-152)
    coat: vec2<f32>,
    // How far the normal turns to the next pixel across and down
    turn_across: vec3<f32>,
    turn_down: vec3<f32>,
    // Share of the light that a thin surface passes to its far side, by colour (REQ-RND-154)
    through: vec3<f32>,
}

/// Light that a surface sends to the camera, before tone mapping.
/// How bright the mirrored surroundings are in the result of `light_of`. The pass for
/// reflections takes them away where it knows better.
var<private> mirrored_light: f32;

// Water capture fog starts at the intersection with the reflecting plane.
override FOG_FROM_WATER: bool = false;
// Only thin panes in the transparent pass send this share through the surface.
var<private> transmission: f32;
var<private> through_pane: vec3<f32>;
// What the surface passes to its far side, spread evenly (the slot `light_through`).
var<private> light_passing: vec3<f32>;

fn light_of(surface: Surface) -> vec3<f32> {
    let N = surface.normal;
    let V = surface.viewer;
    // What a thin surface passes on, it does not reflect. The largest channel is taken,
    // since a pixel holds the share by colour and not the factor of the file (ADR-0225).
    light_passing = passing(surface);
    let kept = 1.0 - max(light_passing.r, max(light_passing.g, light_passing.b));
    let albedo = surface.albedo * (1.0 - transmission) * kept;
    let metallic = surface.metallic;
    let roughness = clamp(surface.roughness, MIN_ROUGHNESS, 1.0);
    let F0 = mix(vec3<f32>(DIELECTRIC_F0), surface.albedo, metallic);
    flat_normal = surface.flat_normal;
    energy = surface_energy(max(dot(N, V), 1e-4), roughness, F0);
    look_begins(surface);
    coat_begins(surface);

    // Light from the sun and from lamps
    let sun = sun_reaches(surface.position, flat_normal);
    var light = calculate_directional_lights(surface.position, N, V, albedo, metallic, roughness, F0, sun);
    light += calculate_lamps(surface.position, N, V, albedo, metallic, roughness, F0, surface.pixel);
    light += under_coat(sun_through(surface, sun));

    // Occlusion only blocks light from the surroundings.
    let screen = screen_occlusion_at(surface.pixel);
    let occlusion = min(surface.occlusion, screen);

    // Light from the surroundings. Metals have no diffuse reflection.
    let reflected = compute_reflection_direction(V, N);
    sky_open = 1.0;
    let surroundings = light_around(surface.position, N, V, reflected, roughness);
    let matt = lighting.ambient_color.xyz + energy.entered * surroundings.matt;
    light += under_coat(shaded(albedo * (1.0 - metallic) * matt * occlusion));
    light += under_coat(around_through(surroundings.behind, occlusion));
    let base_mirrored = under_coat(energy.reflected * surroundings.mirrored * occlusion);
    light += base_mirrored;
    let coat_mirrored = coat_mirrors(surface.position, V, occlusion);
    light += coat_mirrored;
    let mirrored = mirrored_on_screen(base_mirrored, coat_mirrored);

    // The air and fog are light, too, so they come before tone mapping. The fog of the
    // scene is nearer to the camera than the air of the sky, which reaches far.
    // The glow arrives with the exposure of the camera, as the lights have it.
    let eye = eye_of(surface.position);
    let glow = under_coat(surface.emissive);
    // The background already contains the light between the eye and the
    // pane. Add back just the share lost when tinting that background.
    through_pane = under_coat(transmission * (1.0 - metallic) * energy.entered * surface.albedo);
    var air = air_between(surface.position);
    air.light *= 1.0 - through_pane;
    var foggy = through_air(light + glow, air);
    var without = through_air(light + glow - mirrored, air);
    if is_fog_enabled() {
        var fog_begin = eye;
        if FOG_FROM_WATER {
            fog_begin = water_crossing(eye, surface.position, camera.exposure.y);
        }
        var fogged = fog_on_the_way(surface.position, fog_begin, eye);
        fogged.light *= 1.0 - through_pane;
        foggy = through_fog(foggy, fogged);
        without = through_fog(without, fogged);
        let lit = light_in_air(surface.position) * (1.0 - through_pane);
        foggy = max(foggy + lit, vec3<f32>(0.0));
        without = max(without + lit, vec3<f32>(0.0));
    }
    mirrored_light = dot(foggy - without, vec3<f32>(0.2126, 0.7152, 0.0722));
    return min(foggy, vec3<f32>(MAX_LIGHT));
}
