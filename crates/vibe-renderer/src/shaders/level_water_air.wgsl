@group(0) @binding(8) var air_volume: texture_3d<f32>;
@group(0) @binding(9) var air_sampler: sampler;
fn air_between(p: vec3f) -> Air {
    let clip = camera.main * vec4f(p, 1.);
    let uv = clip.xy / max(clip.w, 1e-6) * vec2f(0.5, -0.5) + 0.5;
    return sample_air(air_volume, air_sampler, vec3f(textureDimensions(air_volume)), uv, length(p - eye_of(p)) * 0.001);
}
