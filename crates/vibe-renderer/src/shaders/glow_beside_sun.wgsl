// The disc of the sun in the small picture of what glows beside the picture (REQ-RND-111, ADR-0193).
// It follows fog.wgsl, sun_disc.wgsl, glow_beside_seen.wgsl and glow_beside_wide.wgsl.

// NOTE: This struct must match SunDisc in bloom/beside/sun.rs exactly!
struct SunDisc {
    // The middle of the disc at the far plane, and how many times wider it is drawn (w)
    middle: vec4<f32>,
    // From there to its rim, across and up
    right: vec4<f32>,
    up: vec4<f32>,
}

// NOTE: This struct must match SkyboxUniform in sky/skybox.rs exactly!
struct SkyboxUniform {
    way_from_picture: mat4x4<f32>,
    camera_position: vec4<f32>,
    // x: 1 to show the sky, 0 for black
    params: vec4<f32>,
    // Direction towards the sun (xyz), and the illuminance that it gives (w)
    sun: vec4<f32>,
}

@group(0) @binding(0) var<uniform> wide: Wide;
@group(0) @binding(1) var<uniform> camera: CameraUniform;
@group(0) @binding(2) var<uniform> disc: SunDisc;
@group(0) @binding(3) var<uniform> fog: FogParams;
// Factor for the light from the automatic exposure (x)
@group(0) @binding(4) var<uniform> exposure: vec4<f32>;
// The nearest of the solid bodies.
@group(0) @binding(5) var hiding: texture_depth_multisampled_2d;
@group(0) @binding(6) var<uniform> skybox: SkyboxUniform;

const CORNERS: u32 = 32u;

// Only the part of the fog that hides a light counts here, not the light of the fog itself.
fn fog_sky_light() -> vec3<f32> {
    return vec3<f32>(0.0);
}

struct SunVertex {
    @builtin(position) clip_position: vec4<f32>,
    // From the middle (0) to the rim (1)
    @location(0) place: vec2<f32>,
    // Where the point is that a disc shows here that is drawn wider.
    @location(1) own: vec4<f32>,
}

@vertex
fn vs_sun(@builtin(vertex_index) index: u32) -> SunVertex {
    let turn = f32(index / 3u + index % 3u - 1u) * 6.2831853 / f32(CORNERS);
    // A polygon with the area of the disc.
    let place = select(vec2<f32>(cos(turn), sin(turn)) * 1.0032, vec2<f32>(0.0), index % 3u == 0u);
    let off = disc.right.xyz * place.x + disc.up.xyz * place.y;
    var out: SunVertex;
    out.clip_position = clip_of_place(wide.projection, camera.view, camera.camera_position.xyz, disc.middle.xyz + off * disc.middle.w);
    // What hides it is found where it is.
    out.clip_position.z = 0.0;
    out.place = place;
    out.own = clip_of_place(wide.projection, camera.view, camera.camera_position.xyz, disc.middle.xyz + off);
    return out;
}

@fragment
fn fs_sun(in: SunVertex) -> @location(0) vec4<f32> {
    let radiance = sun_radiance(min(length(in.place), 1.0), skybox.sun.w);
    // The sun is of the sky: fog that leaves the sky alone leaves it alone, too.
    var through = vec3<f32>(1.0);
    if fog_over_sky() {
        through = fog_between(disc.middle.xyz, camera.camera_position.xyz).through;
    }
    let sent = vec3<f32>(radiance * skybox.params.x) * through;
    let light = as_bloom_reads(sent, wide.most.x, exposure.x);
    // By its brightest colour, as a body in glow_beside.wgsl: the fog takes of each its own.
    let most = max(light.r, max(light.g, light.b));
    let above_white = max(most - 1.0 / exposure.x, 0.0);
    let shown = light * (above_white / max(most, 0.000001));
    // Not behind the far plane by a rounding, where the depth is that of nothing.
    let depth = min(in.own.z / in.own.w, 1.0);
    let seen = part_seen(hiding, in.own, depth, true);
    let spread = 1.0 / (disc.middle.w * disc.middle.w);
    return vec4<f32>(shown * spread, above_white) * seen;
}
