// Draws the sky behind everything, seen through the fog of the scene (ADR-0129).
// `sky_table.wgsl` and `fog.wgsl` are put before this file.

struct SkyboxUniform {
    inv_view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    // x: 1 to show the sky, 0 for black
    params: vec4<f32>,
    // Direction towards the sun (xyz), and the illuminance that it gives (w); 0 for no disc.
    // With a sun, the sky is the sky without a picture, read from `sky_table`.
    sun: vec4<f32>,
}

// The angle from the middle of the sun to its edge, seen from the earth: 0.2666 degrees.
const SUN_RADIUS: f32 = 0.004653;
// Not more than the picture can hold.
const MAX_LIGHT: f32 = 65504.0;

@group(0) @binding(0) var<uniform> skybox: SkyboxUniform;
@group(0) @binding(1) var sky: texture_cube<f32>;
@group(0) @binding(2) var sky_sampler: sampler;
// The sky without a picture seen from the ground, with more rows near the horizon (ADR-0074)
@group(0) @binding(3) var sky_table: texture_2d<f32>;
@group(0) @binding(4) var<uniform> fog: FogParams;
// The light of the sky on matt surfaces, which lights the fog
@group(0) @binding(5) var sky_matt: texture_cube<f32>;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) place: vec2<f32>,
}

/// One triangle that covers the screen, at the largest depth.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    let place = vec2<f32>(f32(i32(index) / 2) * 4.0 - 1.0, f32(i32(index) % 2) * 4.0 - 1.0);
    return VertexOutput(vec4<f32>(place, 1.0, 1.0), place);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let far = skybox.inv_view_proj * vec4<f32>(in.place, 1.0, 1.0);
    let direction = normalize(far.xyz / far.w - skybox.camera_position.xyz);
    let light = sky_light(direction);
    return vec4<f32>(min(light * skybox.params.x, vec3<f32>(MAX_LIGHT)), 1.0);
}

/// The same, seen through the fog of the scene as a place at the far plane would be, so that
/// the ground just before the far plane and the sky just after it meet without a step. A
/// frame with fog draws with this entry point, one without with `fs_main`.
@fragment
fn fs_fogged(in: VertexOutput) -> @location(0) vec4<f32> {
    let far = skybox.inv_view_proj * vec4<f32>(in.place, 1.0, 1.0);
    let far_point = far.xyz / far.w;
    let direction = normalize(far_point - skybox.camera_position.xyz);
    var light = sky_light(direction);
    if skybox.params.x > 0.0 {
        light = through_fog(light, fog_between(far_point, skybox.camera_position.xyz));
        light = max(light + light_in_air(vec3<f32>(in.place, 1.0)), vec3<f32>(0.0));
    }
    return vec4<f32>(min(light * skybox.params.x, vec3<f32>(MAX_LIGHT)), 1.0);
}

/// The light of the sky in a direction, with the disc of the sun.
fn sky_light(direction: vec3<f32>) -> vec3<f32> {
    var light: vec3<f32>;
    if skybox.sun.w > 0.0 {
        let place = table_place_of(direction, normalize(skybox.sun.xyz));
        light = textureSampleLevel(sky_table, sky_sampler, place, 0.0).rgb;
    } else {
        light = textureSampleLevel(sky, sky_sampler, direction, 0.0).rgb;
    }
    return light + sun_disc(direction);
}

/// The light of the disc of the sun in a direction. Its edge is darker than its middle: the
/// linear law of limb darkening, 1 - u (1 - mu), with u = 0.6 for visible light.
fn sun_disc(direction: vec3<f32>) -> vec3<f32> {
    if skybox.sun.w <= 0.0 || dot(direction, skybox.sun.xyz) <= 0.0 {
        return vec3<f32>(0.0);
    }
    // The sine of the angle, which stays precise for small angles where the cosine does not.
    let angle = asin(min(length(cross(direction, skybox.sun.xyz)), 1.0));
    if angle >= SUN_RADIUS {
        return vec3<f32>(0.0);
    }
    let solid_angle = 3.14159265 * SUN_RADIUS * SUN_RADIUS;
    let edge = angle / SUN_RADIUS;
    let mu = sqrt(max(1.0 - edge * edge, 0.0));
    // The average of mu over the disc is 2/3, so that of the law is 1 - u / 3 = 0.8.
    let darkening = (1.0 - 0.6 * (1.0 - mu)) / 0.8;
    return vec3<f32>(skybox.sun.w / solid_angle * darkening);
}

/// The average light of the sky around the fog (fog.wgsl): the mean of the light on a matt
/// surface that faces up and one that faces down.
fn fog_sky_light() -> vec3<f32> {
    let up = textureSampleLevel(sky_matt, sky_sampler, vec3<f32>(0.0, 1.0, 0.0), 0.0).rgb;
    let down = textureSampleLevel(sky_matt, sky_sampler, vec3<f32>(0.0, -1.0, 0.0), 0.0).rgb;
    return 0.5 * (up + down);
}
