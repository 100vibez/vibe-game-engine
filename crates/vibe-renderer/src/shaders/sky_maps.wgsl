// Draws the sky into the faces of cube maps, and filters it for the light on surfaces.
//
// The sky without a picture is that of `atmosphere.wgsl`, which is put before this file with
// `sky_table.wgsl`.
//
// Sources: Karis 2013 (SIGGRAPH course) for the filtered map, and Křivánek
// and Colbert 2008 (*GPU-Based Importance Sampling*) for taking each sample from a smaller
// level of the sky, the less likely it is. Small bright spots such as the sun then leave no
// dots.

// The faces of the cube are +X, -X, +Y, -Y, +Z and -Z, in that order.
struct Params {
    _unused: u32,
    // 0 the built-in sky, 1 the same light everywhere, 2 a picture
    kind: u32,
    intensity: f32,
    // Angle that the picture is turned by around the vertical axis
    rotation: f32,
    // The roughness of the surface that a level of the map of mirrors is for, per level
    roughness_step: f32,
    // Pixels along a side of the sky's faces
    size: f32,
    // The luminance that texels of a picture are cut off at, so that its sun is left to the
    // directional light of the scene; 0 keeps them
    sun_limit: f32,
    _padding: f32,
    // Direction towards the sun (xyz), and the illuminance that it gives on the ground (w),
    // for the sky without a picture. 0 when there is no sun.
    sun: vec4<f32>,
}

const PI: f32 = 3.14159265359;
const SAMPLES: u32 = 256u;

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var sky: texture_cube<f32>;
@group(0) @binding(3) var map_sampler: sampler;
@group(0) @binding(4) var transmittance_table: texture_2d<f32>;
@group(0) @binding(5) var multiple_table: texture_2d<f32>;
@group(0) @binding(6) var table_sampler: sampler;
@group(0) @binding(7) var ground_table: texture_2d<f32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    // Place on the face, from -1 to 1. y points up.
    @location(0) place: vec2<f32>,
    // The instance of the draw: the face of the cube (slot % 6) and, for the map of rough
    // mirrors, the level (slot / 6). One set of numbers then serves every face and level.
    @location(1) @interpolate(flat) slot: u32,
}

@vertex
fn vs_main(
    @builtin(vertex_index) index: u32,
    @builtin(instance_index) slot: u32,
) -> VertexOutput {
    let place = vec2<f32>(f32(i32(index) / 2) * 4.0 - 1.0, f32(i32(index) % 2) * 4.0 - 1.0);
    return VertexOutput(vec4<f32>(place, 0.0, 1.0), place, slot);
}

/// Direction from the middle of the cube to a place on the face.
fn direction_at(place: vec2<f32>, slot: u32) -> vec3<f32> {
    var direction: vec3<f32>;
    switch slot % 6u {
        case 0u: { direction = vec3<f32>(1.0, place.y, -place.x); }
        case 1u: { direction = vec3<f32>(-1.0, place.y, place.x); }
        case 2u: { direction = vec3<f32>(place.x, 1.0, -place.y); }
        case 3u: { direction = vec3<f32>(place.x, -1.0, place.y); }
        case 4u: { direction = vec3<f32>(place.x, place.y, 1.0); }
        default: { direction = vec3<f32>(-place.x, place.y, -1.0); }
    }
    return normalize(direction);
}

/// The light of the sky from a direction.
@fragment
fn fs_sky(in: VertexOutput) -> @location(0) vec4<f32> {
    let direction = direction_at(in.place, in.slot);
    var light = vec3<f32>(1.0);
    if params.kind == 0u {
        light = vec3<f32>(0.0);
        if params.sun.w > 0.0 {
            light = sky_light(direction, params.sun);
        }
    } else if params.kind == 2u {
        // The middle of the picture is straight ahead, at -Z.
        let turn = atan2(direction.x, -direction.z) + params.rotation;
        let uv = vec2<f32>(turn / (2.0 * PI) + 0.5, acos(direction.y) / PI);
        light = textureSampleLevel(picture, map_sampler, uv, 0.0).rgb;
        let luminance = dot(light, LUMINANCE);
        if params.sun_limit > 0.0 && luminance > params.sun_limit {
            light *= params.sun_limit / luminance;
        }
    }
    // Not more than the maps can hold.
    return vec4<f32>(min(light * params.intensity, vec3<f32>(65504.0)), 1.0);
}

/// The table of the sky seen from the ground (`sky_table.wgsl`), for the sky without a
/// picture and with a sun: the same light as `fs_sky` gives its direction.
@fragment
fn fs_table(in: VertexOutput) -> @location(0) vec4<f32> {
    let towards = normalize(params.sun.xyz);
    let direction = table_direction_of(table_place(in.place), towards);
    let light = sky_light(direction, params.sun) * params.intensity;
    return vec4<f32>(min(light, vec3<f32>(65504.0)), 1.0);
}

/// The place in a table that a fragment fills: from 0 to 1, with 0 at the top left.
fn table_place(place: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(place.x * 0.5 + 0.5, 0.5 - place.y * 0.5);
}

/// The table of the transmittance.
@fragment
fn fs_transmittance(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(transmittance_texel(table_place(in.place)), 1.0);
}

/// The table of the light that is scattered more than once.
@fragment
fn fs_multiple(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(multiple_texel(table_place(in.place)), 1.0);
}

/// The table of the light of the sky on the ground.
@fragment
fn fs_ground(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(ground_texel(table_place(in.place)), 1.0);
}

/// A level of the sky with half the size of the one that is bound.
@fragment
fn fs_half(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSampleLevel(sky, map_sampler, direction_at(in.place, in.slot), 0.0);
}

/// What every surface gets from a sky that has the same light everywhere: that light.
fn even_light() -> vec4<f32> {
    return vec4<f32>(vec3<f32>(min(params.intensity, 65504.0)), 1.0);
}

/// Places that fill a square evenly (Hammersley).
fn place_of(i: u32) -> vec2<f32> {
    return vec2<f32>(
        (f32(i) + 0.5) / f32(SAMPLES),
        f32(reverseBits(i)) * 2.3283064365386963e-10,
    );
}

/// The sky from a direction that is found with a probability per solid angle.
fn sample_sky(direction: vec3<f32>, probability: f32) -> vec3<f32> {
    let sample_angle = 1.0 / (f32(SAMPLES) * max(probability, 1e-6));
    let pixel_angle = 4.0 * PI / (6.0 * params.size * params.size);
    let level = max(0.5 * log2(sample_angle / pixel_angle) + 1.0, 0.0);
    return textureSampleLevel(sky, map_sampler, direction, level).rgb;
}

/// Turns a direction around Z into one around a normal.
fn around(normal: vec3<f32>, direction: vec3<f32>) -> vec3<f32> {
    let up = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(normal.y) < 0.999);
    let tangent = normalize(cross(up, normal));
    let bitangent = cross(normal, tangent);
    return tangent * direction.x + bitangent * direction.y + normal * direction.z;
}

/// Light that a matt surface receives, divided by pi.
@fragment
fn fs_matt(in: VertexOutput) -> @location(0) vec4<f32> {
    if params.kind == 1u {
        return even_light();
    }
    let normal = direction_at(in.place, in.slot);
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < SAMPLES; i = i + 1u) {
        let place = place_of(i);
        let phi = 2.0 * PI * place.x;
        let side = sqrt(place.y);
        let up = sqrt(1.0 - place.y);
        let direction = around(normal, vec3<f32>(side * cos(phi), side * sin(phi), up));
        sum += sample_sky(direction, up / PI);
    }
    return vec4<f32>(sum / f32(SAMPLES), 1.0);
}

/// What a rough mirror shows when it is looked at from straight above.
@fragment
fn fs_mirrored(in: VertexOutput) -> @location(0) vec4<f32> {
    if params.kind == 1u {
        return even_light();
    }
    let normal = direction_at(in.place, in.slot);
    let roughness = f32(in.slot / 6u) * params.roughness_step;
    if roughness == 0.0 {
        return vec4<f32>(textureSampleLevel(sky, map_sampler, normal, 0.0).rgb, 1.0);
    }
    let alpha = roughness * roughness;
    var sum = vec3<f32>(0.0);
    var weights = 0.0;
    for (var i = 0u; i < SAMPLES; i = i + 1u) {
        // A facet of the GGX distribution, and the direction that it mirrors.
        let place = place_of(i);
        let phi = 2.0 * PI * place.x;
        let up2 = (1.0 - place.y) / (1.0 + (alpha * alpha - 1.0) * place.y);
        let side = sqrt(1.0 - up2);
        let facet = vec3<f32>(side * cos(phi), side * sin(phi), sqrt(up2));
        let mirrored = vec3<f32>(2.0 * facet.z * facet.xy, 2.0 * facet.z * facet.z - 1.0);
        if mirrored.z > 0.0 {
            let d = up2 * (alpha * alpha - 1.0) + 1.0;
            let probability = alpha * alpha / (PI * d * d) * 0.25;
            sum += sample_sky(around(normal, mirrored), probability) * mirrored.z;
            weights += mirrored.z;
        }
    }
    return vec4<f32>(sum / weights, 1.0);
}
