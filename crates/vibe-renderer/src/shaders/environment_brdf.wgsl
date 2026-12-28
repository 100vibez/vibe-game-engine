// How much of the light of even surroundings a surface reflects to the camera: an analytic fit of
// the table that the opaque pass reads, by Karis.

/// The factor of the light that is reflected straight back (x), and what is added to it (y).
fn environment_scale_bias(roughness: f32, n_dot_v: f32) -> vec2<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a = min(r.x * r.x, exp2(-9.28 * n_dot_v)) * r.x + r.y;
    return vec2<f32>(-1.04, 1.04) * a + r.zw;
}

/// Returns how much of the reflected light reaches the camera.
fn environment_brdf(f0: vec3<f32>, roughness: f32, n_dot_v: f32) -> vec3<f32> {
    let scale_bias = environment_scale_bias(roughness, n_dot_v);
    return f0 * scale_bias.x + scale_bias.y;
}

/// The same for a clear coat, which reflects 4 % straight back (ADR-0223). The fit above is up to
/// 8 % of the light away from the table for such a layer; this one is within 2.5 %.
fn environment_coat(roughness: f32, n_dot_v: f32) -> f32 {
    let a = roughness * roughness;
    let cosine = n_dot_v + 0.24 * a / (1.0 + 0.56 * n_dot_v / (a + 0.02));
    let shadow = 1.0 + 4.6 * roughness * a / (n_dot_v + 0.69 * pow(roughness, 1.75));
    return 0.04 * (1.0 - 0.32 * a) + 0.96 * pow(saturate(1.0 - cosine), 5.0) / shadow;
}
