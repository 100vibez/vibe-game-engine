// No film grain: what stands in the place of `grain.wgsl` in a pass without it.

fn grain_here(position: vec4<f32>) -> vec3<f32> {
    return vec3(0.0);
}

fn grained(color: vec3<f32>, grain: vec3<f32>) -> vec3<f32> {
    return color;
}
