// Contact shadows: rays through the depth of the picture, towards the sun. One version of
// the slot `contact_shadows`. Defines `contact_reaches`, which the shared part calls.

// Contact shadow parameters for fine shadow detail
struct ContactShadowParams {
    max_distance: f32,      // Max ray distance in world units (default: 0.5m)
    thickness: f32,         // Object thickness assumption (default: 0.1m)
    steps: u32,             // Ray march steps (8-16)
    intensity: f32,         // Shadow intensity (0.0-1.0)
}

@group(3) @binding(3) var<uniform> contact_shadow: ContactShadowParams;
@group(3) @binding(4) var depth_texture: texture_2d<f32>;

/// Calculate view-space depth from world position.
/// Returns positive distance from camera.
fn calculate_view_depth(world_pos: vec3<f32>) -> f32 {
    let view_pos = camera.view * vec4(world_pos, 1.0);
    return -view_pos.z;
}

/// Project world position to screen UV and normalized depth.
///
/// Returns vec3 where:
/// - xy: Screen UV coordinates [0, 1]
/// - z: Distance from the camera plane in world units
fn project_to_screen(world_pos: vec3<f32>) -> vec3<f32> {
    let clip = clip_of_place(camera.projection, camera.view, camera.camera_position.xyz, world_pos);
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
fn contact_reaches(
    world_pos: vec3<f32>,
    normal: vec3<f32>,
    light_dir: vec3<f32>,
) -> f32 {
    // Read once, and not in the loop: there, Mesa's software driver (llvmpipe, LLVM 22) reads
    // from a null pointer and crashes.
    let settings = contact_shadow;

    // One depth value covers more of the surface further away, so both the
    // start offset and the smallest accepted gap grow with distance.
    let bias = 0.005 + calculate_view_depth(world_pos) * 0.002;
    let origin = world_pos + normal * bias;
    var occlusion = 0.0;

    // Ray march toward the light
    for (var i = 1u; i <= settings.steps; i++) {
        // Samples are closer together near the surface, where details matter
        let t = f32(i) / f32(settings.steps);
        let ray_pos = origin + light_dir * (t * t * settings.max_distance);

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
        if depth_diff > bias && depth_diff < settings.thickness + bias {
            // We hit something - calculate occlusion with distance-based fade
            // Closer hits (early steps) contribute more to shadow
            let fade = 1.0 - (f32(i) / f32(settings.steps));
            occlusion = max(occlusion, fade);
        }
    }

    // Return shadow factor: 1.0 = fully lit, lower = more shadowed
    return 1.0 - (occlusion * settings.intensity);
}
