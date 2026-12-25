// No vignette: what stands in the place of `vignette.wgsl` in a frame without it.

fn with_vignette(light: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    return light;
}
