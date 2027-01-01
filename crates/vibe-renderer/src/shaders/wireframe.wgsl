// With gbuffer.wgsl. Each corner reads the shared position through its index.
// The stride is that of Vertex (3 position, 3 normal, 2 UV, 4 tangent).
@group(2) @binding(0) var<storage, read> vertices: array<f32>;
@group(2) @binding(1) var<storage, read> indices: array<u32>;
@group(2) @binding(2) var under: texture_2d<f32>;

struct Corner {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) @interpolate(linear) weights: vec3<f32>,
}

@vertex
fn vs_corner(@builtin(vertex_index) corner: u32, @builtin(instance_index) instance: u32) -> Corner {
    let start = 12u * indices[corner];
    let pos = vec3<f32>(vertices[start], vertices[start + 1u], vertices[start + 2u]);
    let world = objects[visible_rows[instance]].model * vec4<f32>(pos, 1.0);
    var weights = vec3<f32>(0.0);
    weights[corner % 3u] = 1.0;
    let clip = clip_of_place(camera.projection, camera.view, camera.camera_position.xyz, world.xyz);
    return Corner(clip, weights);
}

@fragment
fn fs_edge(in: Corner) -> @location(0) vec4<f32> {
    // Dividing a weight by its gradient gives perpendicular distance in pixels.
    let x = dpdx(in.weights);
    let y = dpdy(in.weights);
    let distances = in.weights / max(sqrt(x*x + y*y), vec3<f32>(1e-8));
    if min(distances.x, min(distances.y, distances.z)) > 1.0 {
        discard;
    }
    let base = textureLoad(under, vec2<i32>(in.clip.xy), 0).rgb;
    let luminance = dot(base, vec3<f32>(0.2126, 0.7152, 0.0722));
    return vec4<f32>(vec3<f32>(select(1.0, 0.0, luminance >= 0.18)), 1.0);
}
