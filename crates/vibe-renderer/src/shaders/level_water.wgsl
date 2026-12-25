// Planar reflection of an opaque horizontal water surface (ADR-0173).
struct Camera {
    main: mat4x4f,
    reflected: mat4x4f,
    inverse_reflected: mat4x4f,
    eye: vec4f,
    incident: vec4f,
    // Ripple slope multiplier and time in seconds.
    wave: vec4f,
}
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(2) var linear_sampler: sampler;
@group(0) @binding(3) var capture: texture_2d<f32>;
@group(0) @binding(4) var capture_depth: texture_depth_2d;

// Matches ModelUniformPbr in pbr/uniforms.rs.
struct Model {
    model: mat4x4f, normal_matrix: mat4x4f, base: vec4f, material: vec4f,
    emissive: vec4f, textures: vec4f, previous: mat4x4f, mapping: vec4f,
}
@group(0) @binding(5) var<storage, read> models: array<Model>;
@group(0) @binding(6) var<uniform> fog: FogParams;
@group(0) @binding(7) var sky_matt: texture_cube<f32>;

fn fog_sky_light() -> vec3f {
    let up = textureSampleLevel(sky_matt, linear_sampler, vec3f(0, 1, 0), 0.).rgb;
    let down = textureSampleLevel(sky_matt, linear_sampler, vec3f(0, -1, 0), 0.).rgb;
    return 0.5 * (up + down);
}

fn eye_of(p: vec3f) -> vec3f {
    if camera.incident.w == 1. {
        return p - camera.incident.xyz * dot(p - camera.eye.xyz, camera.incident.xyz);
    }
    return camera.eye.xyz;
}

struct WaterPixel {
    @builtin(position) clip: vec4f, @location(0) position: vec3f,
    @location(1) base: vec3f, @location(2) roughness: f32,
}
@vertex fn water_vertex(@location(0) p: vec3f, @builtin(instance_index) row: u32) -> WaterPixel {
    let model = models[row];
    let position = model.model * vec4f(p, 1.);
    return WaterPixel(camera.main * position, position.xyz, model.base.rgb, model.material.y);
}

fn picture_position(p: vec3f) -> vec2f {
    let clip = camera.reflected * vec4f(p, 1.);
    return clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
}
fn ripple_normal(p: vec2f) -> vec3f {
    let t = camera.wave.y;
    let a = vec2f(0.8, 0.31);
    let b = vec2f(-0.37, 1.36);
    let c = vec2f(2.4, -1.6);
    let slope = camera.wave.x * (0.008 * a * cos(dot(p, a) + 1.1*t)
        + 0.003 * b * cos(dot(p, b) - 0.83*t) + 0.001 * c * cos(dot(p, c) + 0.65*t));
    return normalize(vec3f(-slope.x, 1., -slope.y));
}
@fragment fn water_pixel(pixel: WaterPixel) -> @location(0) vec4f {
    let p = pixel.position;
    let incident = select(normalize(p - camera.eye.xyz), camera.incident.xyz, camera.incident.w == 1.);
    let normal = ripple_normal(p.xz);
    let base = picture_position(p);
    let dims = vec2i(textureDimensions(capture));
    let ij = clamp(vec2i(base * vec2f(dims)), vec2i(0), dims - 1);
    let depth = textureLoad(capture_depth, ij, 0);
    let hit = camera.inverse_reflected * vec4f(base * vec2f(2,-2) + vec2f(-1,1), depth, 1);
    let reach = select(clamp(distance(p, hit.xyz / hit.w), 0.01, 1500.), 1500., depth >= 0.99999);
    let uv = picture_position(p + reflect(incident, normal) * reach);
    if any(uv < vec2f(0.)) || any(uv > vec2f(1.)) { discard; }
    let spread = pixel.roughness * pixel.roughness * 0.008 * min(reach, 14.);
    let dx = vec2f(spread * f32(dims.y)/f32(dims.x), 0.);
    let dy = vec2f(0., spread);
    let light = 0.5 * textureSampleLevel(capture, linear_sampler, uv, 0).rgb
        + 0.125 * (textureSampleLevel(capture, linear_sampler, uv + dx, 0).rgb
        + textureSampleLevel(capture, linear_sampler, uv - dx, 0).rgb
        + textureSampleLevel(capture, linear_sampler, uv + dy, 0).rgb
        + textureSampleLevel(capture, linear_sampler, uv - dy, 0).rgb);
    let fresnel = 0.0204 + 0.9796 * pow(1. - saturate(dot(-incident, normal)), 5.);
    let seen = through_air(mix(pixel.base, light, fresnel), air_between(p));
    return vec4f(max(apply_fog(seen, p, eye_of(p)) + light_in_air(p), vec3f(0.)), 1.);
}
