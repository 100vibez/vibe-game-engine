// Fog, for every shader that draws into the light of the scene. The shader declares
// `var<uniform> fog: FogParams` at a binding of its own.

struct FogParams {
    // color (xyz), density (w)
    color_density: vec4<f32>,
    // start_distance (x), end_distance (y), height_falloff (z), base_height (w)
    distance_params: vec4<f32>,
    // mode (x as u32), enabled (y as u32), padding (z, w)
    mode_enabled: vec4<f32>,
}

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
