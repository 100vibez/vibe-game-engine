// Reads the depth of the picture at the points of the markers of the viewport (REQ-EDITOR-157).
// A depth texture cannot be copied in part, so the points are read by a pass of their own.

@group(0) @binding(0) var depth: texture_depth_2d;
@group(0) @binding(1) var<storage, read> points: array<vec2<u32>>;
@group(0) @binding(2) var<storage, read_write> values: array<f32>;

@compute @workgroup_size(64)
fn read_points(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if (index >= arrayLength(&points)) {
        return;
    }
    values[index] = textureLoad(depth, points[index], 0);
}
