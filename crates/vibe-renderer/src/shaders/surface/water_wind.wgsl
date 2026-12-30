// The ripples that a wind makes on level water (REQ-RND-164). A wave that is smaller than a pixel is not
// drawn: it goes into the spread of the slopes, and so into the roughness.

/// The mean square slope along each axis of the ripples that are not in the normal of the pixel.
var<private> spread: f32 = 0.;

/// The mean square slope that a wind gives open water. `mean_square_slope` in water/wind.rs has
/// the same.
fn mean_square_slope(speed: f32) -> f32 {
    return smoothstep(0.8, 2.5, speed) * (0.003 + 0.00512 * speed);
}

/// A number from 0 to 1 for a corner of the net of the gusts, which repeats after 1024.
fn gust_corner(corner: vec2f) -> f32 {
    let at = corner - 1024. * floor(corner / 1024.);
    var h = fract(at.xyx * vec3f(0.1031, 0.1030, 0.0973));
    h += dot(h, h.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
}

fn gust_net(at: vec2f) -> f32 {
    let cell = floor(at);
    let part = smoothstep(vec2f(0.), vec2f(1.), at - cell);
    let near = mix(gust_corner(cell), gust_corner(cell + vec2f(1., 0.)), part.x);
    let far = mix(gust_corner(cell + vec2f(0., 1.)), gust_corner(cell + 1.), part.x);
    return mix(near, far, part.y);
}

/// The speed of the wind at a place.
fn wind_at(p: vec2f) -> f32 {
    let at = p / water.air.w + water.origin.zw;
    let gust = 0.65 * gust_net(at) + 0.35 * gust_net(at * 3. + 17.);
    // The mean of the net is a half, and it is seldom near its ends.
    return water.air.x * max(1. + water.air.y * clamp((gust - 0.5) * 3., -1., 1.), 0.);
}

/// How strong the ripples are at a place, from 0 to 1: near the bank the water is calmer. The green
/// of the map is the distance to dry ground, over its reach (`scripts/water_depth.py`).
fn beside_the_bank(p: vec3f) -> f32 {
    if water.has_map.x == 0. {
        return 1.;
    }
    let size = vec2f(textureDimensions(depth_map));
    let on_map = vec2f(dot(water.across, vec4f(p, 1.)), dot(water.down, vec4f(p, 1.)));
    let uv = (saturate(on_map) * (size - 1.) + 0.5) / size;
    let away = textureSampleLevel(depth_map, linear_sampler, uv, 0.).g;
    return mix(AT_THE_BANK, 1., smoothstep(0., 0.5, away));
}

/// How steep the ripples are at the bank, of what they are on open water.
const AT_THE_BANK: f32 = 0.25;

/// The steepest that the drawn waves come together, and the widest that the small ripples are
/// tilted, in standard deviations of their slope. water/wind.rs says both, for the cut of the
/// mirrored view goes by them.
override steepest_waves: f32 = 3.;
override widest_tilt: f32 = 2.5;

/// The normal of the water at a place. It leaves in `spread` what the pixel is too large for.
fn ripples_at(p: vec3f) -> vec3f {
    let across = dpdx(p.xz);
    let down = dpdy(p.xz);
    if wave_count == 0 {
        return ripple_normal(p.xz);
    }
    let ripples = water.wave.x * beside_the_bank(p);
    let strength = ripples * ripples * mean_square_slope(wind_at(p.xz));
    let here = p.xz - water.origin.xy;
    // Crests are short and come in groups.
    let place = p.xz / water.air.w;
    let groups = vec2f(gust_net(place * GROUPS), gust_net(place * GROUPS * 1.31 + 57.)) * 2. - 1.;
    // All waves have the same slope.
    let each = length(water.waves[0].xy) * water.waves[0].w;
    var mixed = vec2f(1., 0.);
    var slope = vec2f(0.);
    var lost = water.air.z;
    for (var i = 0; i < wave_count; i++) {
        let wave = water.waves[i];
        // How many radians of the wave a pixel holds. Half a wave to a pixel is gone.
        let held = vec2f(dot(wave.xy, across), dot(wave.xy, down));
        let kept = exp(-0.25 * dot(held, held));
        let turned = 2.2 * dot(groups, mixed);
        let high = (1. + 0.9 * dot(groups, vec2f(-mixed.y, mixed.x))) / GROUPED;
        slope += wave.xy * (wave.w * kept * high * cos(dot(wave.xy, here) + wave.z + turned));
        lost += 0.5 * each * each * (1. - kept * kept);
        // Each wave has the groups in its own way.
        mixed = vec2f(-0.7374 * mixed.x - 0.6755 * mixed.y, 0.6755 * mixed.x - 0.7374 * mixed.y);
    }
    let all = water.air.z + 0.5 * each * each * f32(wave_count);
    slope *= min(1., steepest_waves * sqrt(0.5 * all) / max(length(slope), 1e-6));
    slope *= sqrt(strength);
    spread = 0.5 * lost * strength;
    return normalize(vec3f(-slope.x, 1., -slope.y));
}

/// The roughness of a material with the ripples that are too small for the pixel.
fn with_spread(roughness: f32) -> f32 {
    if wave_count == 0 {
        return roughness;
    }
    let square = roughness * roughness;
    return saturate(sqrt(sqrt(square * square + 2. * spread)));
}

/// How many groups of crests lie along one gust.
const GROUPS: f32 = 30.;

/// The root of the mean square of a wave that is 0.9 higher and lower in its groups, so that the
/// groups make no wind stronger. A corner of the net has a variance of 1/3 between -1 and 1, and
/// what is mixed of four of them has 0.7429 of that for each axis: 1 + 0.9² × 0.7429² / 3.
const GROUPED: f32 = 1.07192;

/// The normal of one part of the small ripples, tilted to the eye or away from it, and how much
/// of what the eye sees that part is.
fn tilted(normal: vec3f, incident: vec3f, i: i32) -> vec4f {
    let far = (f32(i) + 0.5) / f32(tilts) * 2. * widest_tilt - widest_tilt;
    let toward = normalize(-incident.xz + vec2f(1e-5, 0.));
    let turned = normalize(normal + vec3f(toward.x, 0., toward.y) * far * sqrt(spread));
    return vec4f(turned, exp(-0.5 * far * far) * max(dot(turned, -incident), 0.));
}

/// How much of the light the water mirrors, over all its small ripples (Bruneton and others, 2010).
fn mirrored_share(incident: vec3f, normal: vec3f) -> f32 {
    if wave_count == 0 {
        return water_fresnel(incident, normal);
    }
    let away = 1. - saturate(dot(-incident, normal));
    let slope = sqrt(spread);
    let rough = 1. + 22.7 * slope * sqrt(slope);
    return WATER_F0 + (1. - WATER_F0) * pow(away, 5. * exp(-2.69 * slope)) / rough;
}

/// How far from `p` the thing is that the mirrored picture shows at a place.
fn reach_at(p: vec3f, uv: vec2f) -> f32 {
    let dims = vec2i(textureDimensions(capture_depth));
    let depth = textureLoad(capture_depth, clamp(vec2i(uv * vec2f(dims)), vec2i(0), dims - 1), 0);
    if depth >= 0.99999 {
        return 1500.;
    }
    let hit = water.inverse_reflected * vec4f(uv * vec2f(2., -2.) + vec2f(-1., 1.), depth, 1.);
    return clamp(distance(p, hit.xyz / hit.w), 0.01, 1500.);
}

/// The mirrored picture over all small ripples. They stretch it down and up, and hardly aside,
/// since a tilt turns a flat ray far up and little aside.
fn mirrored_in_wind(p: vec3f, incident: vec3f, normal: vec3f) -> vec4f {
    let level = reach_at(p, picture_position(p));
    var light = vec4f(0.);
    for (var i = 0; i < tilts; i++) {
        let part = tilted(normal, incident, i);
        var ray = reflect(incident, part.xyz);
        // A ray that goes down meets another ripple, which sends it up.
        ray.y = abs(ray.y);
        let first = saturate(picture_position(p + ray * level));
        let uv = saturate(picture_position(p + ray * reach_at(p, first)));
        let away = 1. - saturate(dot(-incident, part.xyz));
        let square = away * away;
        let weight = part.w * (WATER_F0 + (1. - WATER_F0) * square * square * away);
        light += vec4f(textureSampleLevel(capture, linear_sampler, uv, 0.).rgb, 1.) * weight;
    }
    if light.a < 1e-6 {
        // A slope that faces away, of which the eye sees none of the parts.
        var middle = reflect(incident, normal);
        middle.y = abs(middle.y);
        let uv = saturate(picture_position(p + middle * level));
        return vec4f(textureSampleLevel(capture, linear_sampler, uv, 0.).rgb, 1.);
    }
    return vec4f(light.rgb / light.a, 1.);
}
