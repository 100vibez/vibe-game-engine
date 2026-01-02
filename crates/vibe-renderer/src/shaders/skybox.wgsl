// Skybox Shader
//
// Renders a full-screen skybox using either a cube map texture or a
// procedural gradient sky. Uses a full-screen triangle trick to avoid
// needing vertex buffers.

// ============================================================================
// Constants
// ============================================================================

const PI: f32 = 3.14159265359;

// ============================================================================
// Uniform Structures
// ============================================================================

/// Skybox uniform containing camera data and rendering parameters.
struct SkyboxUniform {
    /// Inverse view-projection matrix for reconstructing world-space ray directions.
    inv_view_proj: mat4x4<f32>,
    /// Camera position in world space (xyz) with padding (w).
    camera_position: vec4<f32>,
    /// Parameters: x = intensity, y = use_texture (0 or 1), z, w = padding.
    params: vec4<f32>,
}

// ============================================================================
// Bind Groups
// ============================================================================

@group(0) @binding(0) var<uniform> skybox: SkyboxUniform;

@group(1) @binding(0) var cube_texture: texture_cube<f32>;
@group(1) @binding(1) var cube_sampler: sampler;

// ============================================================================
// Vertex Shader
// ============================================================================

/// Vertex output from the skybox vertex shader.
struct VertexOutput {
    /// Clip-space position.
    @builtin(position) clip_position: vec4<f32>,
    /// NDC coordinates for ray direction calculation in fragment shader.
    @location(0) ndc_pos: vec2<f32>,
}

/// Vertex shader that generates a full-screen triangle from vertex ID.
///
/// This trick generates 3 vertices that form a triangle covering the entire
/// screen without needing any vertex buffers. The triangle extends beyond
/// the screen edges to ensure full coverage after clipping.
@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // Generate full-screen triangle vertices from vertex index
    // This creates a triangle that covers the entire screen
    let x = f32(i32(vertex_index) / 2) * 4.0 - 1.0;
    let y = f32(i32(vertex_index) % 2) * 4.0 - 1.0;

    // Position at maximum depth (z = 1.0 in NDC, w = 1.0)
    // This ensures the skybox is behind all geometry
    out.clip_position = vec4<f32>(x, y, 1.0, 1.0);

    // Pass NDC position to fragment shader for per-pixel direction calculation
    out.ndc_pos = vec2<f32>(x, y);

    return out;
}

/// Computes world-space ray direction from NDC position.
fn compute_ray_direction(ndc: vec2<f32>) -> vec3<f32> {
    // Transform NDC position to clip space (no Y-flip needed for WebGPU)
    let clip_pos = vec4<f32>(ndc.x, ndc.y, 1.0, 1.0);

    // Transform to world space using inverse view-projection
    let world_pos = skybox.inv_view_proj * clip_pos;

    // Perspective divide and compute direction from camera
    let world_point = world_pos.xyz / world_pos.w;
    return normalize(world_point - skybox.camera_position.xyz);
}

// ============================================================================
// Procedural Sky Functions
// ============================================================================

/// Generates a procedural gradient sky color based on ray direction.
///
/// Creates a gradient from horizon color to zenith (sky) color, with a subtle
/// ground color below the horizon.
///
/// direction: Normalized world-space ray direction
/// Returns: RGB sky color
fn procedural_sky(direction: vec3<f32>) -> vec3<f32> {
    // Sky colors - high contrast for visible gradient
    let sky_zenith = vec3<f32>(0.05, 0.2, 0.6);       // Deep blue at top
    let sky_horizon = vec3<f32>(0.6, 0.75, 0.9);      // Light blue at horizon
    let ground_color = vec3<f32>(0.25, 0.22, 0.18);   // Brownish gray ground

    // Sun parameters (for a subtle sun glow)
    let sun_direction = normalize(vec3<f32>(0.5, 0.3, 0.8)); // Default sun position
    let sun_color = vec3<f32>(1.0, 0.95, 0.85);
    let sun_size = 0.02;  // Angular size
    let sun_glow = 0.1;   // Glow intensity

    // Calculate vertical position (y component of normalized direction)
    let y = direction.y;

    // Sky gradient based on elevation
    var color: vec3<f32>;
    if y > 0.0 {
        // Above horizon: blend from horizon to zenith
        let t = pow(y, 0.5); // Non-linear blend for more realistic sky
        color = mix(sky_horizon, sky_zenith, t);
    } else {
        // Below horizon: blend from horizon to ground
        let t = pow(-y, 0.5);
        color = mix(sky_horizon, ground_color, t);
    }

    // Add sun glow (only above horizon)
    if y > -0.1 {
        let sun_dot = max(dot(direction, sun_direction), 0.0);

        // Sun disk
        let sun_disk = smoothstep(1.0 - sun_size, 1.0, sun_dot);
        color = mix(color, sun_color, sun_disk);

        // Sun glow/halo
        let glow_factor = pow(sun_dot, 8.0) * sun_glow;
        color = color + sun_color * glow_factor;
    }

    return color;
}

/// Adds atmospheric scattering effect to the sky color.
///
/// This simulates Rayleigh scattering which makes the sky blue and sunsets
/// orange/red.
///
/// direction: Normalized world-space ray direction
/// base_color: The base sky color to enhance
/// Returns: Enhanced RGB sky color
fn apply_atmosphere(direction: vec3<f32>, base_color: vec3<f32>) -> vec3<f32> {
    // Simple atmospheric density based on how horizontal the view is
    let horizon_density = 1.0 - abs(direction.y);
    let atmosphere_factor = pow(horizon_density, 3.0) * 0.3;

    // Add slight orange/yellow tint near horizon
    let atmosphere_color = vec3<f32>(1.0, 0.9, 0.7);

    return mix(base_color, base_color * atmosphere_color, atmosphere_factor);
}

// ============================================================================
// Fragment Shader
// ============================================================================

/// Fragment shader that samples the cube map or generates procedural sky.
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Compute ray direction per-pixel for accurate results
    let direction = compute_ray_direction(in.ndc_pos);
    let intensity = skybox.params.x;
    let use_texture = skybox.params.y > 0.5;

    var color: vec3<f32>;

    if use_texture {
        // Sample cube map texture
        color = textureSample(cube_texture, cube_sampler, direction).rgb;
    } else {
        // Generate procedural sky
        color = procedural_sky(direction);
        color = apply_atmosphere(direction, color);
    }

    // Apply intensity multiplier
    color = color * intensity;

    // No gamma - output linear colors directly
    // (Surface format handles sRGB conversion if configured)
    return vec4<f32>(color, 1.0);
}

// ============================================================================
// IBL Sampling Functions (for use by other shaders)
// ============================================================================

/// Samples the skybox for environment reflection.
/// This function is intended to be called from pbr_forward.wgsl for IBL.
///
/// direction: World-space reflection direction
/// Returns: RGB color from skybox
fn sample_environment(direction: vec3<f32>, use_texture: bool) -> vec3<f32> {
    if use_texture {
        return textureSample(cube_texture, cube_sampler, direction).rgb;
    } else {
        return procedural_sky(direction);
    }
}

/// Computes the reflection direction for IBL sampling.
///
/// view_dir: View direction (from surface to camera)
/// normal: Surface normal
/// Returns: Reflection direction
fn reflect_direction(view_dir: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    return reflect(-view_dir, normal);
}
