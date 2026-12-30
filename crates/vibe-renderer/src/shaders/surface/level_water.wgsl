// The entry points that draw level water (ADR-0173): the picture of the mirrored camera over
// the water's own colour, which the scene lights as it lights every other surface.

// NOTE: This struct must match WaterView in water/pass.rs exactly!
struct WaterView {
    // Of the mirrored camera
    reflected: mat4x4f,
    inverse_reflected: mat4x4f,
    // Multiplier of the slopes of the ripples (x), time in seconds (y), height of the water (z)
    wave: vec4f,
}

// Matches ModelUniformPbr in pbr/uniforms.rs.
struct Model {
    model: mat4x4f, normal_matrix: mat4x4f, base: vec4f, material: vec4f,
    emissive: vec4f, textures: vec4f, previous: mat4x4f, mapping: vec4f,
}

@group(2) @binding(0) var<uniform> water: WaterView;
@group(2) @binding(1) var<storage, read> models: array<Model>;
@group(2) @binding(2) var linear_sampler: sampler;
@group(2) @binding(3) var capture: texture_2d<f32>;
@group(2) @binding(4) var capture_depth: texture_depth_2d;

struct WaterPixel {
    @builtin(position) clip: vec4f, @location(0) position: vec3f,
    // The colour of the material
    @location(1) base: vec3f,
    // Its metallic (x) and its roughness (y)
    @location(2) material: vec2f,
    // Row of the look in the table of the scene
    @location(3) @interpolate(flat) look: u32,
}
@vertex fn water_vertex(@location(0) p: vec3f, @builtin(instance_index) row: u32) -> WaterPixel {
    let model = models[row];
    let position = model.model * vec4f(p, 1.);
    // The row of the look is in the flags above those of the textures (ADR-0218).
    let look = (u32(model.textures.x) >> 8u) & 15u;
    let clip = camera.view_proj * position;
    return WaterPixel(clip, position.xyz, model.base.rgb, model.material.xy, look);
}

fn picture_position(p: vec3f) -> vec2f {
    let clip = water.reflected * vec4f(p, 1.);
    return clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
}
fn ripple_normal(p: vec2f) -> vec3f {
    let t = water.wave.y;
    let a = vec2f(0.8, 0.31);
    let b = vec2f(-0.37, 1.36);
    let c = vec2f(2.4, -1.6);
    let slope = water.wave.x * (0.008 * a * cos(dot(p, a) + 1.1*t)
        + 0.003 * b * cos(dot(p, b) - 0.83*t) + 0.001 * c * cos(dot(p, c) + 0.65*t));
    return normalize(vec3f(-slope.x, 1., -slope.y));
}

/// What the water itself sends back of the light that enters it: that of the sun and of lamps
/// with their shadows, of the sky and what bounces. The mirrored picture has the glare, so
/// there is none here, and the caller takes off what is reflected.
fn own_light(water: Surface) -> vec3f {
    var surface = water;
    let p = surface.position;
    let at = surface.pixel;
    let normal = surface.normal;
    let viewer = surface.viewer;
    // What a metal swallows is no colour.
    let base = surface.albedo * (1. - surface.metallic);
    surface.roughness = 1.;
    flat_normal = surface.flat_normal;
    energy = SurfaceEnergy(vec3f(0.), vec3f(0.), 1.);
    look_begins(surface);
    coat_begins(surface);

    let none = vec3f(0.);
    let sun = sun_reaches(p, flat_normal, at);
    var light = calculate_directional_lights(p, normal, viewer, base, 0., 1., none, sun);
    light += calculate_lamps(p, normal, viewer, base, 0., 1., none, at);
    let around = light_around(p, normal, viewer, reflect(-viewer, normal), 1.);
    let matt = lighting.ambient_color.xyz + around.matt;
    return light + shaded(base * matt * screen_occlusion_at(at));
}

/// The water as a surface that the scene lights.
fn surface_of_water(pixel: WaterPixel, normal: vec3f, viewer: vec3f) -> Surface {
    var surface: Surface;
    surface.position = pixel.position;
    surface.viewer = viewer;
    surface.normal = normal;
    surface.flat_normal = vec3f(0., 1., 0.);
    surface.albedo = pixel.base;
    surface.metallic = pixel.material.x;
    surface.roughness = pixel.material.y;
    surface.occlusion = 1.;
    surface.pixel = vec2i(pixel.clip.xy);
    surface.look = pixel.look;
    surface.turn_across = dpdx(normal);
    surface.turn_down = dpdy(normal);
    return surface;
}

struct Marked {
    @location(0) light: vec4f,
    @location(1) mark: f32,
}

@fragment fn water_pixel(pixel: WaterPixel) -> @location(0) vec4f {
    return light_of_water(pixel);
}

/// The same where reflections are searched on the screen: the mark says that this pixel has its
/// mirror already.
@fragment fn water_pixel_marked(pixel: WaterPixel) -> Marked {
    return Marked(light_of_water(pixel), 1.);
}

fn light_of_water(pixel: WaterPixel) -> vec4f {
    let p = pixel.position;
    let incident = -toward_viewer(p);
    let normal = ripple_normal(p.xz);
    let surface = surface_of_water(pixel, normal, -incident);
    let base = picture_position(p);
    let dims = vec2i(textureDimensions(capture));
    let ij = clamp(vec2i(base * vec2f(dims)), vec2i(0), dims - 1);
    let depth = textureLoad(capture_depth, ij, 0);
    let hit = water.inverse_reflected * vec4f(base * vec2f(2,-2) + vec2f(-1,1), depth, 1);
    let reach = select(clamp(distance(p, hit.xyz / hit.w), 0.01, 1500.), 1500., depth >= 0.99999);
    let uv = picture_position(p + reflect(incident, normal) * reach);
    if any(uv < vec2f(0.)) || any(uv > vec2f(1.)) {
        // The mirrored picture ends here. No other pass lights the water, so it is an ordinary
        // surface, which mirrors the sky and the probes.
        return vec4f(light_of(surface), 1.);
    }
    let own = own_light(surface);
    let spread = surface.roughness * surface.roughness * 0.008 * min(reach, 14.);
    let dx = vec2f(spread * f32(dims.y)/f32(dims.x), 0.);
    let dy = vec2f(0., spread);
    let light = 0.5 * textureSampleLevel(capture, linear_sampler, uv, 0).rgb
        + 0.125 * (textureSampleLevel(capture, linear_sampler, uv + dx, 0).rgb
        + textureSampleLevel(capture, linear_sampler, uv - dx, 0).rgb
        + textureSampleLevel(capture, linear_sampler, uv + dy, 0).rgb
        + textureSampleLevel(capture, linear_sampler, uv - dy, 0).rgb);
    let fresnel = 0.0204 + 0.9796 * pow(1. - saturate(dot(-incident, normal)), 5.);
    let seen = through_air(mix(own, light, fresnel), air_between(p));
    let foggy = max(apply_fog(seen, p, eye_of(p)) + light_in_air(p), vec3f(0.));
    return vec4f(min(foggy, vec3f(MAX_LIGHT)), 1.);
}
