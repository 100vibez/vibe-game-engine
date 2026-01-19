// Motion Vectors Compute Shader
//
// Generates screen-space motion vectors for TAA by reprojecting the current
// frame's depth to the previous frame's camera position.
//
// Output: Rg32Float texture containing UV offset (prev_uv - current_uv)

struct MotionVectorsUniform {
    // Current frame's inverse view-projection matrix (unjittered)
    inv_view_proj: mat4x4<f32>,
    // Previous frame's view-projection matrix (unjittered)
    prev_view_proj: mat4x4<f32>,
    // Screen dimensions (width, height, 1/width, 1/height)
    screen_params: vec4<f32>,
    // Camera near (x), far (y), unused (z, w)
    depth_params: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: MotionVectorsUniform;
@group(0) @binding(1) var depth_texture: texture_depth_2d;
@group(0) @binding(2) var motion_output: texture_storage_2d<rg32float, write>;

// Linearize depth from [0, 1] to view-space z
fn linearize_depth(depth: f32, near: f32, far: f32) -> f32 {
    return near * far / (far - depth * (far - near));
}

// Reconstruct world position from screen UV and depth
fn reconstruct_world_position(uv: vec2<f32>, depth: f32, inv_view_proj: mat4x4<f32>) -> vec3<f32> {
    // Convert UV [0,1] to NDC [-1,1]
    // Note: UV.y goes top-to-bottom, NDC.y goes bottom-to-top
    let ndc = vec4<f32>(
        uv.x * 2.0 - 1.0,
        (1.0 - uv.y) * 2.0 - 1.0,
        depth,
        1.0
    );

    // Transform to world space
    let world_h = inv_view_proj * ndc;
    return world_h.xyz / world_h.w;
}

// Reproject world position to previous frame UV
fn reproject_to_prev_uv(world_pos: vec3<f32>, prev_view_proj: mat4x4<f32>) -> vec2<f32> {
    let prev_clip = prev_view_proj * vec4<f32>(world_pos, 1.0);
    let prev_ndc = prev_clip.xyz / prev_clip.w;

    // Convert NDC [-1,1] to UV [0,1]
    // Note: flip Y back to UV space
    return vec2<f32>(
        prev_ndc.x * 0.5 + 0.5,
        1.0 - (prev_ndc.y * 0.5 + 0.5)
    );
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let screen_size = vec2<u32>(u32(params.screen_params.x), u32(params.screen_params.y));

    // Bounds check
    if (global_id.x >= screen_size.x || global_id.y >= screen_size.y) {
        return;
    }

    let pixel_coord = vec2<i32>(i32(global_id.x), i32(global_id.y));
    let inv_size = params.screen_params.zw;

    // Calculate current UV (center of pixel)
    let current_uv = (vec2<f32>(global_id.xy) + 0.5) * inv_size;

    // Sample depth
    let depth = textureLoad(depth_texture, pixel_coord, 0);

    // Handle sky/background (depth = 1.0 or very close)
    // For sky, assume zero motion (static background)
    if (depth > 0.9999) {
        textureStore(motion_output, pixel_coord, vec4<f32>(0.0, 0.0, 0.0, 0.0));
        return;
    }

    // Reconstruct world position
    let world_pos = reconstruct_world_position(current_uv, depth, params.inv_view_proj);

    // Reproject to previous frame
    let prev_uv = reproject_to_prev_uv(world_pos, params.prev_view_proj);

    // Calculate motion vector (screen-space UV offset)
    // Motion = where the pixel was - where it is now
    let motion = prev_uv - current_uv;

    // Store motion vector
    textureStore(motion_output, pixel_coord, vec4<f32>(motion, 0.0, 0.0));
}
