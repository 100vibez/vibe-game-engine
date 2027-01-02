// The camera, the lights of the scene and the lists of lamps, as the shaders of surfaces and
// the pass of the lit air read them. Each declares `camera`, `lighting`, `lamps` and
// `lamp_lists` at bindings of its own.

// Blocks of the view that lamps are sorted into (light_clusters.rs)
const CLUSTER_COLUMNS: u32 = 16u;
const CLUSTER_ROWS: u32 = 9u;
const CLUSTER_SLICES: u32 = 24u;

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

// A box by which a body takes the light of the sky. NOTE: This struct must match BodyUniform in
// body_shade.rs exactly!
struct Body {
    // From the world to the space of the box: a place from the left gives the place there
    to_box: mat3x4<f32>,
    // Half of the size (xyz) and how far the shade reaches (w)
    size: vec4<f32>,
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
    // How many of the bodies are used
    num_bodies: u32,
    // First distance, slices for each factor of e, the distance of the last lamp, and the
    // distance from the camera that they are counted from (light_clusters.rs)
    clusters: vec4<f32>,
    bodies: array<Body, 16>,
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
