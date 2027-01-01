// Draw the reflected sky with the main radiance model, including its sun disc.
override guard_band: f32 = 1.;
struct ReflectedSkyCamera {
    reflected: mat4x4f, way_from_mirror: mat4x4f, wave: vec4f,
}
@group(0) @binding(6) var<uniform> mirror: ReflectedSkyCamera;

@fragment fn sky_pixel(in: VertexOutput) -> @location(0) vec4f {
    let far = skybox.way_from_picture * vec4f(in.place * guard_band, 1., 1.);
    let level = mirror.wave.z;
    let eye = skybox.camera_position.xyz;
    let mirror_eye = vec3f(eye.x, 2. * level - eye.y, eye.z);
    let way = far.xyz / far.w * vec3f(1., -1., 1.);
    let mirror_far = mirror_eye + way;
    let ray = normalize(way);
    var light = sky_light(ray);
    if is_fog_enabled() && fog_over_sky() && mirror_far.y > level {
        let crossing = water_crossing(mirror_eye, mirror_far, level);
        light = through_fog(light, fog_on_the_way(mirror_far, crossing, mirror_eye));
    }
    return vec4f(min(light * skybox.params.x, vec3f(MAX_LIGHT)), 1.);
}
