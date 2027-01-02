// The entry points that draw level water (ADR-0173): the picture of the mirrored camera over
// the water's own colour, which the scene lights as it lights every other surface.

/// Whether the pass has drawn the mirrored picture. Without it the water mirrors the sky and the
/// reflection probes, as every other surface does.
override mirrors_view: bool = true;

/// How many waves of a wind the water has, or 0 for the three that need none (REQ-RND-164).
override wave_count: i32 = 0;

/// How many parts of the small ripples each look into the mirrored picture.
override tilts: i32 = 8;

// NOTE: This struct must match WaterView in water/pass.rs exactly!
struct WaterView {
    // Of the mirrored camera
    reflected: mat4x4f,
    // From a place of its picture to the way from it
    way_from_mirror: mat4x4f,
    // Multiplier of the slopes of the ripples (x), time in seconds (y), height of the water (z)
    wave: vec4f,
    // The next four are DepthUniform in water/depth.rs. Loss on each metre by colour (rgb), and
    // the greatest depth in metres (a)
    loss: vec4f,
    // Where a place of the world is on the map, from 0 to 1: across and down
    across: vec4f,
    down: vec4f,
    // 1 if the map is there (x), and the greatest height of dry ground on it in metres (y)
    has_map: vec4f,
    // The last three are WindUniform in water/wind.rs. Of each wave the turns in 2π metres (xy),
    // where it is at the origin (z), and its height in a wind that makes a mean square slope of 1
    waves: array<vec4f, 16>,
    // The place that the waves are counted from (xy), and where the gusts are (zw)
    origin: vec4f,
    // The mean speed (x), the gusts (y), the mean square slope of what is too short to be drawn,
    // in the same wind (z), and the size of the gusts in metres (w)
    air: vec4f,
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
@group(2) @binding(5) var depth_map: texture_2d<f32>;
// Only where the bed is read from a copy: the picture before the water, and its depth.
@group(2) @binding(6) var behind: texture_2d<f32>;
@group(2) @binding(7) var behind_depth: texture_depth_2d;

struct WaterPixel {
    // The depth is compared with that of `depth_prepass.wgsl`, to the last bit.
    @builtin(position) @invariant clip: vec4f, @location(0) position: vec3f,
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
    let clip = clip_of_place(camera.projection, camera.view, camera.camera_position.xyz, position.xyz);
    let base = at_most_white(model.base.rgb);
    return WaterPixel(clip, position.xyz, base, model.material.xy, look);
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
///
/// The mirrored picture has no glare for water in a wind (`water_wind.wgsl`): it is here, and
/// `entered` is the part of the light that enters.
fn own_light(water: Surface, entered: vec3f) -> vec3f {
    var surface = water;
    let p = surface.position;
    let at = surface.pixel;
    let normal = surface.normal;
    let viewer = surface.viewer;
    // What a metal swallows is no colour.
    let base = surface.albedo * (1. - surface.metallic) * entered;
    let glares = wave_count > 0;
    let roughness = select(1., clamp(water.roughness, MIN_ROUGHNESS, 1.), glares);
    let F0 = vec3f(select(0., WATER_F0, glares));
    surface.roughness = 1.;
    flat_normal = surface.flat_normal;
    energy = SurfaceEnergy(vec3f(0.), F0 / WATER_F0, 1.);
    look_begins(surface);
    coat_begins(surface);

    let sun = sun_reaches(p, flat_normal);
    var light = calculate_directional_lights(p, normal, viewer, base, 0., roughness, F0, sun);
    light += calculate_lamps(p, normal, viewer, base, 0., roughness, F0, at);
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
    surface.roughness = with_spread(pixel.material.y);
    surface.occlusion = 1.;
    surface.pixel = vec2i(pixel.clip.xy);
    surface.look = pixel.look;
    surface.turn_across = dpdx(normal);
    surface.turn_down = dpdy(normal);
    return surface;
}

/// Where the thing is that the mirrored picture shows at a place, from 0 to 1, and a depth.
fn mirrored_place(uv: vec2f, depth: f32) -> vec3f {
    let way = water.way_from_mirror * vec4f(uv * vec2f(2., -2.) + vec2f(-1., 1.), depth, 1.);
    let eye = camera.camera_position.xyz;
    return vec3f(eye.x, 2. * water.wave.z - eye.y, eye.z) + way.xyz / way.w;
}

/// The mirrored picture where the water shows it (rgb), and whether it is there (a). It ends a
/// little outside the picture of the camera.
fn mirrored_view(p: vec3f, incident: vec3f, normal: vec3f, roughness: f32) -> vec4f {
    // The last is 1 where the pass drew no view, since something hid the water a moment ago.
    if !mirrors_view || water.wave.w > 0. {
        return vec4f(0.);
    }
    if wave_count > 0 {
        return mirrored_in_wind(p, incident, normal);
    }
    let base = picture_position(p);
    let dims = vec2i(textureDimensions(capture));
    let ij = clamp(vec2i(base * vec2f(dims)), vec2i(0), dims - 1);
    let depth = textureLoad(capture_depth, ij, 0);
    let away = distance(p, mirrored_place(base, depth));
    let reach = select(clamp(away, 0.01, 1500.), 1500., depth >= 0.99999);
    let uv = picture_position(p + reflect(incident, normal) * reach);
    if any(uv < vec2f(0.)) || any(uv > vec2f(1.)) {
        return vec4f(0.);
    }
    let blur = roughness * roughness * 0.008 * min(reach, 14.);
    let dx = vec2f(blur * f32(dims.y)/f32(dims.x), 0.);
    let dy = vec2f(0., blur);
    let light = 0.5 * textureSampleLevel(capture, linear_sampler, uv, 0).rgb
        + 0.125 * (textureSampleLevel(capture, linear_sampler, uv + dx, 0).rgb
        + textureSampleLevel(capture, linear_sampler, uv - dx, 0).rgb
        + textureSampleLevel(capture, linear_sampler, uv + dy, 0).rgb
        + textureSampleLevel(capture, linear_sampler, uv - dy, 0).rgb);
    return vec4f(light, 1.);
}

/// Part of the light that water mirrors when it is seen from straight above.
const WATER_F0: f32 = 0.0204;

/// How much of the light the surface mirrors. The rest goes through it.
fn water_fresnel(incident: vec3f, normal: vec3f) -> f32 {
    return WATER_F0 + 0.9796 * pow(1. - saturate(dot(-incident, normal)), 5.);
}

/// Light that leaves the water at `p`, after its way to the eye.
fn from_water(light: vec3f, p: vec3f) -> vec3f {
    let seen = through_air(light, air_between(p));
    let foggy = max(apply_fog(seen, p, eye_of(p)) + light_in_air(p), vec3f(0.));
    return min(foggy, vec3f(MAX_LIGHT));
}

@fragment fn water_pixel(pixel: WaterPixel) -> @location(0) vec4f {
    return on_the_ground(pixel);
}

fn on_the_ground(pixel: WaterPixel) -> vec4f {
    let p = pixel.position;
    let incident = -toward_viewer(p);
    let normal = ripples_at(p);
    let surface = surface_of_water(pixel, normal, -incident);
    let mirrored = mirrored_view(p, incident, normal, surface.roughness);
    if mirrored.a == 0. {
        // No other pass lights the water, so without the mirrored picture it is an ordinary
        // surface, which mirrors the sky and the probes.
        return vec4f(light_of(surface), 1.);
    }
    let share = mirrored_share(incident, normal);
    var seen: vec3f;
    if wave_count > 0 {
        seen = own_light(surface, vec3f(1. - share)) + mirrored.rgb * share;
    } else {
        seen = mix(own_light(surface, vec3f(1.)), mirrored.rgb, share);
    }
    return vec4f(from_water(seen, p), 1.);
}

/// The water where it has no mirrored picture: what leaves it of `colour`, and what an ordinary
/// surface as smooth mirrors, the sky and the probes with the highlights of the sun and of
/// lamps. Both in one, so that each shadow is looked up once.
fn light_without_a_view(water: Surface, colour: vec3f) -> vec3f {
    let p = water.position;
    let normal = water.normal;
    let viewer = water.viewer;
    let roughness = clamp(water.roughness, MIN_ROUGHNESS, 1.);
    let F0 = vec3f(WATER_F0);
    flat_normal = water.flat_normal;
    energy = surface_energy(max(dot(normal, viewer), 1e-4), roughness, F0);
    look_begins(water);
    coat_begins(water);
    let sun = sun_reaches(p, flat_normal);
    var light = calculate_directional_lights(p, normal, viewer, colour, 0., roughness, F0, sun);
    light += calculate_lamps(p, normal, viewer, colour, 0., roughness, F0, water.pixel);
    let toward = compute_reflection_direction(viewer, normal);
    let around = light_around(p, normal, viewer, toward, roughness);
    let matt = lighting.ambient_color.xyz + energy.entered * around.matt;
    return light + shaded(colour * matt) + energy.reflected * around.mirrored;
}

/// Over how many metres of depth the water begins at its shore.
const SHORE: f32 = 0.03;

/// What a depth of water makes of the light: what is left of the bed, by colour, and the light of
/// the water itself with what it mirrors.
struct InWater {
    bed: vec3f,
    light: vec3f,
}

fn in_the_water(pixel: WaterPixel, normal: vec3f, incident: vec3f, depth: f32) -> InWater {
    let surface = surface_of_water(pixel, normal, -incident);
    let fresnel = mirrored_share(incident, normal);
    // The light comes straight down, and goes to the eye as the surface bends it.
    let cosine = saturate(dot(-incident, normal));
    let bent = sqrt(1. - (1. - cosine * cosine) / (1.333 * 1.333));
    let kept = exp(-water.loss.rgb * depth * (1. + 1. / bent));
    let begun = smoothstep(0., SHORE, depth);
    let mirrored = mirrored_view(pixel.position, incident, normal, surface.roughness);
    var light: vec3f;
    if mirrored.a == 0. {
        let colour = surface.albedo * (1. - surface.metallic) * (1. - kept);
        light = begun * light_without_a_view(surface, colour);
    } else {
        let entered = (1. - kept) * (1. - fresnel);
        var own: vec3f;
        if wave_count > 0 {
            own = own_light(surface, entered);
        } else {
            own = own_light(surface, vec3f(1.)) * (1. - kept) * (1. - fresnel);
        }
        light = begun * (own + mirrored.rgb * fresnel);
    }
    return InWater(mix(vec3f(1.), kept * (1. - fresnel), begun), light);
}

/// Water with a bed (REQ-RND-163): its light (rgb), and what it takes from the light of the bed
/// (a), which is in the picture and is blended with it. One number for all three colours, since a
/// blended pixel has no more.
fn over_the_bed(pixel: WaterPixel) -> vec4f {
    let p = pixel.position;
    let depth = water_depth_at(p);
    if depth <= 0. {
        discard;
    }
    let seen = in_the_water(pixel, ripples_at(p), -toward_viewer(p), depth);
    let covered = max(1. - dot(seen.bed, vec3f(1. / 3.)), 1e-4);
    // The bed has the fog of its own way in its picture. The water has the fog of a surface, in
    // the share of the picture that it covers.
    return vec4f(from_water(seen.light / covered, p) * covered, covered);
}

/// How far below the surface the thing is that the picture shows at a pixel, in metres. Less than
/// zero for what stands before the water or over it, and `deepest` where the picture has nothing.
/// The depth is that of the middle of the pixel, whose ray gives the height.
fn depth_behind(pixel: vec2i, surface: f32, deepest: f32) -> f32 {
    let depth = textureLoad(behind_depth, pixel, 0);
    if depth >= 1. {
        return deepest;
    }
    let uv = (vec2f(pixel) + 0.5) / vec2f(textureDimensions(behind_depth));
    return surface - place_of_depth(uv * vec2f(2., -2.) + vec2f(-1., 1.), depth).y;
}

/// Whether one of the four pixels that are mixed at a place shows a thing that stands before the
/// water or over it. Each is asked by itself: a thing just above the water has another depth in
/// each of them, and only on its own ray that depth has its own height.
fn is_hidden(at: vec2f, surface: f32) -> bool {
    let first = vec2i(at - 0.5);
    for (var i = 0; i < 4; i++) {
        if depth_behind(first + vec2i(i & 1, i >> 1), surface, 1.) <= 0. {
            return true;
        }
    }
    return false;
}

/// The pixel that shows the bed through a surface that the ripples turn. Without ripples it is
/// the one below the water, since the bed is drawn where it stands.
fn bent_by_ripples(p: vec3f, incident: vec3f, normal: vec3f, depth: f32) -> vec2f {
    let turned = refract(incident, normal, 1. / 1.333);
    let straight = refract(incident, vec3f(0., 1., 0.), 1. / 1.333);
    let moved = depth * (turned / max(-turned.y, 0.1) - straight / max(-straight.y, 0.1));
    let seen = p + incident * depth / max(-incident.y, 0.02);
    let clip = camera.view_proj * vec4f(seen + moved, 1.);
    let uv = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    return uv * vec2f(textureDimensions(behind));
}

/// The same with the bed read from the copy of the picture: each colour has its own loss, and
/// what stands in the water its own depth.
fn with_the_bed(pixel: WaterPixel) -> vec4f {
    let p = pixel.position;
    let mapped = water_depth_at(p);
    if mapped <= 0. {
        discard;
    }
    let incident = -toward_viewer(p);
    let normal = ripples_at(p);
    let size = vec2f(textureDimensions(behind));
    var at = pixel.clip.xy;
    var depth = max(depth_behind(vec2i(at), p.y, mapped), 0.);
    let bent = bent_by_ripples(p, incident, normal, min(depth, mapped));
    if all(bent >= vec2f(0.5)) && all(bent < size - 0.5) {
        if !is_hidden(bent, p.y) {
            at = bent;
            depth = max(depth_behind(vec2i(bent), p.y, mapped), 0.);
        }
    }
    let seen = in_the_water(pixel, normal, incident, depth);
    let bed = textureSampleLevel(behind, linear_sampler, at / size, 0.).rgb;
    let covered = max(1. - seen.bed, vec3f(1e-4));
    return vec4f(from_water(seen.light / covered, p) * covered + bed * seen.bed, 1.);
}

@fragment fn water_over_bed(pixel: WaterPixel) -> @location(0) vec4f {
    return over_the_bed(pixel);
}
@fragment fn water_with_bed(pixel: WaterPixel) -> @location(0) vec4f {
    return with_the_bed(pixel);
}

struct Marked {
    @location(0) light: vec4f,
    @location(1) mark: f32,
}

/// Where reflections are searched on the screen, the mark says that this pixel has its mirror
/// already.
@fragment fn water_pixel_marked(pixel: WaterPixel) -> Marked {
    return Marked(on_the_ground(pixel), 1.);
}

/// The same over a bed: a smooth stone under water sends no ray, since what it finds would lie on
/// top of the water.
@fragment fn water_over_bed_marked(pixel: WaterPixel) -> Marked {
    return Marked(over_the_bed(pixel), 1.);
}
@fragment fn water_with_bed_marked(pixel: WaterPixel) -> Marked {
    return Marked(with_the_bed(pixel), 1.);
}
