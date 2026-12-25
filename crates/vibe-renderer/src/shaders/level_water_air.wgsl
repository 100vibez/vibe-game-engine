// The air of the sky before level water. `air_volume` is in level_water_lit_air.wgsl or its
// other version.
fn air_between(p: vec3f) -> Air {
    let clip = camera.main * vec4f(p, 1.);
    let uv = clip.xy / max(clip.w, 1e-6) * vec2f(0.5, -0.5) + 0.5;
    return sample_air(air_volume, air_sampler, air_volume_size(), uv, length(p - eye_of(p)) * 0.001);
}
