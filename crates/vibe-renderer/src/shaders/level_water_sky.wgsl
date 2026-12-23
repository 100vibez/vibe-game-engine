// Use the very same sky radiance as the main camera, including the procedural sun disc.
override guard_band: f32 = 1.;
@fragment fn sky_pixel(in: VertexOutput) -> @location(0) vec4f {
    let far = skybox.inv_view_proj * vec4f(in.place * guard_band, 0.99, 1.);
    let ray = normalize(far.xyz / far.w - skybox.camera_position.xyz) * vec3f(1.,-1.,1.);
    return vec4f(min(sky_light(ray) * skybox.params.x, vec3f(MAX_LIGHT)), 1.);
}
