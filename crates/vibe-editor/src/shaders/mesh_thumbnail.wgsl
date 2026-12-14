// Mesh Thumbnail Shader
// Simple directional + ambient lighting for 3D mesh thumbnails
// Supports optional base color texture

struct Uniforms {
    view_proj: mat4x4<f32>,
    base_color: vec4<f32>,
    light_dir: vec4<f32>,
    // x: has_texture (0.0 or 1.0), y/z/w: unused
    flags: vec4<f32>,
}

@group(0) @binding(0)
var<uniform> uniforms: Uniforms;

@group(1) @binding(0)
var base_texture: texture_2d<f32>;
@group(1) @binding(1)
var base_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = uniforms.view_proj * vec4<f32>(in.position, 1.0);
    out.world_normal = in.normal;
    out.uv = in.uv;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Get base color from texture or uniform
    var base_color: vec4<f32>;
    if (uniforms.flags.x > 0.5) {
        // Sample texture
        base_color = textureSample(base_texture, base_sampler, in.uv);
    } else {
        // Use uniform color
        base_color = uniforms.base_color;
    }

    // Normalize vectors
    let normal = normalize(in.world_normal);
    let light_dir = normalize(uniforms.light_dir.xyz);

    // Simple diffuse lighting
    let ndotl = max(dot(normal, light_dir), 0.0);

    // Ambient + diffuse (brighter for thumbnails)
    let ambient = 0.65;
    let diffuse = ndotl * 0.65;
    let lighting = ambient + diffuse;

    // Apply lighting to base color
    let color = base_color.rgb * lighting;

    return vec4<f32>(color, base_color.a);
}
