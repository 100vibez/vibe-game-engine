// Draw the reflected sky with the main radiance model, including its sun disc.
override guard_band: f32 = 1.;
struct ReflectedSkyCamera {
    main: mat4x4f, reflected: mat4x4f, inverse_reflected: mat4x4f,
    eye: vec4f, incident: vec4f, wave: vec4f,
}
@group(0) @binding(6) var<uniform> mirror: ReflectedSkyCamera;

@fragment fn sky_pixel(in: VertexOutput) -> @location(0) vec4f {
    let far = skybox.inv_view_proj * vec4f(in.place * guard_band, 1., 1.);
    let level = mirror.wave.z;
    let eye = skybox.camera_position.xyz;
    let mirror_eye = vec3f(eye.x, 2. * level - eye.y, eye.z);
    let p = far.xyz / far.w;
    let mirror_far = vec3f(p.x, 2. * level - p.y, p.z);
    let ray = normalize(mirror_far - mirror_eye);
    var light = sky_light(ray);
    if is_fog_enabled() && fog_over_sky() && mirror_far.y > level {
        let crossing = water_crossing(mirror_eye, mirror_far, level);
        light = through_fog(light, fog_on_the_way(mirror_far, crossing, mirror_eye));
    }
    return vec4f(min(light * skybox.params.x, vec3f(MAX_LIGHT)), 1.);
}
