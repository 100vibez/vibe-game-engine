// GPU Frustum Culling Compute Shader
//
// This shader performs GPU-driven frustum culling on object bounding spheres.
// Visible objects have their draw commands written to an indirect draw buffer.
//
// Algorithm:
// 1. Each thread loads one object's data (transform, bounding sphere)
// 2. Transform bounding sphere center to world space
// 3. Test sphere against 6 frustum planes
// 4. If visible, atomically increment counter and write draw command

// =============================================================================
// Data Structures
// =============================================================================

/// Per-object instance data.
/// Contains transform and bounding information for culling.
struct ObjectData {
    /// World transform matrix (model to world)
    transform: mat4x4<f32>,
    /// Bounding sphere: xyz = local center, w = radius
    bounding_sphere: vec4<f32>,
    /// Mesh descriptor index for this object
    mesh_id: u32,
    /// Material index for this object
    material_id: u32,
    /// Bit flags for object state
    /// Bit 0: enabled (1 = should be rendered, 0 = skip)
    /// Bit 1: cast_shadow
    /// Bit 2: receive_shadow
    flags: u32,
    /// Padding to 16-byte alignment
    _padding: u32,
}

/// Mesh descriptor containing draw parameters.
/// One per unique mesh asset.
struct MeshDescriptor {
    /// Number of indices to draw
    index_count: u32,
    /// Offset into the index buffer
    first_index: u32,
    /// Value added to vertex index before indexing into vertex buffer
    base_vertex: i32,
    /// Padding for alignment
    _padding: u32,
}

/// Indirect draw command for indexed geometry.
/// Matches wgpu::DrawIndexedIndirect layout exactly.
struct DrawIndexedIndirect {
    /// Number of indices to draw
    index_count: u32,
    /// Number of instances to draw
    instance_count: u32,
    /// Offset into the index buffer
    first_index: u32,
    /// Value added to vertex index
    base_vertex: i32,
    /// First instance to draw
    first_instance: u32,
}

/// Culling uniform data containing frustum and camera info.
struct CullUniforms {
    /// Frustum planes (ax + by + cz + d = 0, normal pointing inward)
    /// Order: left, right, bottom, top, near, far
    frustum_planes: array<vec4<f32>, 6>,
    /// Camera position in world space (xyz) and object count (w as u32 bits in f32)
    camera_position: vec4<f32>,
}

// =============================================================================
// Bindings
// =============================================================================

/// Culling parameters (frustum planes, camera position, object count)
@group(0) @binding(0)
var<uniform> uniforms: CullUniforms;

/// Input: Array of all objects to cull
@group(0) @binding(1)
var<storage, read> objects: array<ObjectData>;

/// Input: Mesh descriptors for looking up draw parameters
@group(0) @binding(2)
var<storage, read> mesh_descriptors: array<MeshDescriptor>;

/// Output: Indirect draw commands for visible objects
@group(0) @binding(3)
var<storage, read_write> draw_commands: array<DrawIndexedIndirect>;

/// Output: Number of visible objects (atomic counter)
/// This buffer also serves as the indirect draw count
@group(0) @binding(4)
var<storage, read_write> draw_count: atomic<u32>;

/// Output: Visible object indices for instancing/material batching
@group(0) @binding(5)
var<storage, read_write> visible_indices: array<u32>;

// =============================================================================
// Constants
// =============================================================================

/// Workgroup size - 64 threads per workgroup is optimal for most GPUs
const WORKGROUP_SIZE: u32 = 64u;

/// Frustum plane indices
const PLANE_LEFT: u32 = 0u;
const PLANE_RIGHT: u32 = 1u;
const PLANE_BOTTOM: u32 = 2u;
const PLANE_TOP: u32 = 3u;
const PLANE_NEAR: u32 = 4u;
const PLANE_FAR: u32 = 5u;

/// Object flags
const FLAG_ENABLED: u32 = 1u;

// =============================================================================
// Culling Functions
// =============================================================================

/// Computes signed distance from point to plane.
/// Positive = inside (on normal side), Negative = outside.
fn point_to_plane_distance(point: vec3<f32>, plane: vec4<f32>) -> f32 {
    // plane.xyz = normal, plane.w = -d (distance from origin)
    // Distance = dot(normal, point) + d = dot(normal, point) - (-d)
    return dot(plane.xyz, point) + plane.w;
}

/// Tests if a bounding sphere is visible against the frustum.
/// Returns true if the sphere is at least partially inside the frustum.
///
/// # Arguments
/// * `center` - World space center of the bounding sphere
/// * `radius` - Radius of the bounding sphere
///
/// # Returns
/// * `true` if sphere intersects or is inside frustum
/// * `false` if sphere is completely outside any frustum plane
fn sphere_vs_frustum(center: vec3<f32>, radius: f32) -> bool {
    // Test against all 6 frustum planes
    // If the sphere is completely outside any plane, it's culled

    // Left plane
    if point_to_plane_distance(center, uniforms.frustum_planes[PLANE_LEFT]) < -radius {
        return false;
    }

    // Right plane
    if point_to_plane_distance(center, uniforms.frustum_planes[PLANE_RIGHT]) < -radius {
        return false;
    }

    // Bottom plane
    if point_to_plane_distance(center, uniforms.frustum_planes[PLANE_BOTTOM]) < -radius {
        return false;
    }

    // Top plane
    if point_to_plane_distance(center, uniforms.frustum_planes[PLANE_TOP]) < -radius {
        return false;
    }

    // Near plane
    if point_to_plane_distance(center, uniforms.frustum_planes[PLANE_NEAR]) < -radius {
        return false;
    }

    // Far plane
    if point_to_plane_distance(center, uniforms.frustum_planes[PLANE_FAR]) < -radius {
        return false;
    }

    return true;
}

/// Transforms a bounding sphere from local to world space.
/// Accounts for non-uniform scaling by taking the maximum scale component.
///
/// # Arguments
/// * `local_sphere` - Bounding sphere in local space (xyz = center, w = radius)
/// * `transform` - Model-to-world transformation matrix
///
/// # Returns
/// * World space bounding sphere (xyz = center, w = radius)
fn transform_bounding_sphere(local_sphere: vec4<f32>, transform: mat4x4<f32>) -> vec4<f32> {
    // Transform center to world space
    let world_center = (transform * vec4<f32>(local_sphere.xyz, 1.0)).xyz;

    // Extract scale from transform matrix columns
    // For non-uniform scaling, use the maximum scale to ensure conservative culling
    let scale_x = length(transform[0].xyz);
    let scale_y = length(transform[1].xyz);
    let scale_z = length(transform[2].xyz);
    let max_scale = max(max(scale_x, scale_y), scale_z);

    // Scale radius by maximum scale factor
    let world_radius = local_sphere.w * max_scale;

    return vec4<f32>(world_center, world_radius);
}

// =============================================================================
// Main Compute Shader
// =============================================================================

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let object_index = global_id.x;

    // Extract object count from camera_position.w (stored as f32, interpret as u32)
    let object_count = u32(uniforms.camera_position.w);

    // Bounds check
    if object_index >= object_count {
        return;
    }

    // Load object data
    let object = objects[object_index];

    // Skip disabled objects
    if (object.flags & FLAG_ENABLED) == 0u {
        return;
    }

    // Transform bounding sphere to world space
    let world_sphere = transform_bounding_sphere(object.bounding_sphere, object.transform);

    // Frustum culling test
    if !sphere_vs_frustum(world_sphere.xyz, world_sphere.w) {
        return;
    }

    // Object is visible - atomically get slot index
    let slot = atomicAdd(&draw_count, 1u);

    // Look up mesh descriptor
    let mesh = mesh_descriptors[object.mesh_id];

    // Write indirect draw command
    draw_commands[slot].index_count = mesh.index_count;
    draw_commands[slot].instance_count = 1u;
    draw_commands[slot].first_index = mesh.first_index;
    draw_commands[slot].base_vertex = mesh.base_vertex;
    draw_commands[slot].first_instance = object_index;

    // Store visible object index for potential batching/instancing
    visible_indices[slot] = object_index;
}
