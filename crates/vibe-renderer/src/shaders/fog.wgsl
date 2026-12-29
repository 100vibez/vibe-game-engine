// Fog, for every shader that draws into the light of the scene (ADR-0129). The shader declares
// `var<uniform> fog: FogParams` at a binding of its own, and `fog_sky_light()`: the average
// light of the sky around the fog, after the exposure.

struct FogParams {
    // color (xyz), density (w)
    color_density: vec4<f32>,
    // start_distance (x), end_distance (y), height_falloff (z), base_height (w)
    distance_params: vec4<f32>,
    // mode (x), enabled (y), lit (z), anisotropy (w)
    mode_enabled: vec4<f32>,
    // The direction towards the sun that lights the fog (xyz)
    sun_direction: vec4<f32>,
    // The light of that sun after the exposure (xyz)
    sun_light: vec4<f32>,
    // The ambient light of the scene after the exposure (xyz), and the distance from the camera
    // that the exponential modes leave clear (w)
    ambient: vec4<f32>,
    // The knots of the curve by distance (REQ-RND-159): the optical depth towards the sun for
    // red, green and blue (xyz), and the distance (w)
    knots: array<vec4<f32>, 24>,
    // The optical depth of each knot away from the sun (xyz)
    knots_away: array<vec4<f32>, 24>,
    // The colour of the fog away from the sun (xyz), and the number of knots (w)
    away: vec4<f32>,
    // The cosine of the angle to the sun up to which the fog is that towards it (x) and from
    // which it is that away from it (y); 1 where the two differ and a sun lights the scene
    // (z); 1 where the sky is seen through the fog (w)
    turn: vec4<f32>,
}

/// The fog between the camera and a place: the part of the light of the place that comes
/// through it, and the light that the fog itself sends towards the camera.
struct Fog {
    through: vec3<f32>,
    light: vec3<f32>,
}

const FOG_PI: f32 = 3.14159265;

/// Extracts fog mode from the uniform (stored as f32 bit pattern).
/// Returns: 0 = linear, 1 = exponential, 2 = exponential squared, 3 = a curve by distance
fn get_fog_mode() -> u32 {
    return u32(fog.mode_enabled.x);
}

/// Checks if fog is enabled.
fn is_fog_enabled() -> bool {
    return u32(fog.mode_enabled.y) == 1u;
}

/// The part of the light of a place that the fog hides, for a way through it of `s` metres
/// in fog as thick as at its base height: 0 for none, 1 for all.
fn fog_amount(s: f32) -> f32 {
    let density = fog.color_density.w;
    let start = fog.distance_params.x;
    let end = fog.distance_params.y;
    switch get_fog_mode() {
        case 0u: {
            return 1.0 - clamp((end - s) / (end - start), 0.0, 1.0);
        }
        case 1u: {
            return 1.0 - exp(-density * s);
        }
        case 2u: {
            let d = density * s;
            return 1.0 - exp(-d * d);
        }
        default: {
            return 0.0;
        }
    }
}

/// The mean of e^-x for x from `a` to `a + k`, also for a `k` near 0.
fn fog_mean_exp(a: f32, k: f32) -> f32 {
    if k < 1e-4 {
        return exp(-a - 0.5 * k);
    }
    return exp(-a) * (1.0 - exp(-k)) / k;
}

/// How thick the fog is on average along a straight way from the height `y0` to `y1`,
/// against its thickness at the base height: its density falls by e^(-falloff (y - base))
/// above the base and stays as it is below (Wenzel 2006; Quilez 2010).
fn fog_mean_density(y0: f32, y1: f32) -> f32 {
    let falloff = fog.distance_params.z;
    if falloff <= 0.0 {
        return 1.0;
    }
    let base = fog.distance_params.w;
    let low = min(y0, y1) - base;
    let high = max(y0, y1) - base;
    if high <= 0.0 {
        return 1.0;
    }
    let start = max(low, 0.0);
    let above = fog_mean_exp(falloff * start, falloff * (high - start));
    let span = high - low;
    if span < 1e-6 {
        return above;
    }
    return (start - low + (high - start) * above) / span;
}

/// The part of the light of a source that the fog turns by an angle, from its cosine: the phase
/// function of Henyey and Greenstein (1941).
fn fog_turned(cos_angle: f32) -> f32 {
    let g = fog.mode_enabled.w;
    let denominator = max(1.0 + g * g - 2.0 * g * cos_angle, 1e-4);
    return (1.0 - g * g) / (4.0 * FOG_PI * denominator * sqrt(denominator));
}

/// The light that the fog sends along `direction` (from the camera), where it hides all: its
/// albedo times the light of the sun turned towards the camera, and the light of the sky and of the scene around it; or its own colour, unlit.
fn fog_light(direction: vec3<f32>) -> vec3<f32> {
    let albedo = fog.color_density.xyz;
    if fog.mode_enabled.z == 0.0 {
        return albedo;
    }
    return albedo * fog_lit_by(direction);
}

/// The light that reaches lit fog and that it sends along `direction`, for an albedo of 1.
fn fog_lit_by(direction: vec3<f32>) -> vec3<f32> {
    let phase = fog_turned(dot(direction, fog.sun_direction.xyz));
    let around = fog_sky_light() + fog.ambient.xyz;
    return fog.sun_light.xyz * phase + around;
}

/// Whether the sky is seen through the fog, too. Without, the fog lies on objects only.
fn fog_over_sky() -> bool {
    return fog.turn.w > 0.0;
}

/// The fog of the curve by distance (REQ-RND-159) on a way of `distance` metres along
/// `direction`: its optical depth for each colour is straight between the knots, that of the
/// first knot before it, and goes on with the last slope beyond the last. Where the fog has a
/// second colour, the results towards the sun and away from it are blended by the angle of the
/// way to the sun. `more` and `more_away` are the air that the place stands for beyond its
/// distance (REQ-RND-160), towards the sun and away from it.
fn fog_by_curve(distance: f32, direction: vec3<f32>, more: vec3<f32>, more_away: vec3<f32>) -> Fog {
    let count = u32(fog.away.w);
    var i = 1u;
    for (; i + 1u < count; i++) {
        if distance < fog.knots[i].w {
            break;
        }
    }
    let near = fog.knots[i - 1u];
    let far = fog.knots[i];
    // Above 1 beyond the last knot: the last slope goes on.
    let part = max((distance - near.w) / max(far.w - near.w, 1e-6), 0.0);
    var through = exp(-max(mix(near.xyz, far.xyz, part), vec3<f32>(0.0)) - more);
    var light = fog.color_density.xyz * (1.0 - through);
    if fog.turn.z > 0.0 {
        let depth_away = mix(fog.knots_away[i - 1u].xyz, fog.knots_away[i].xyz, part);
        let through_away = exp(-max(depth_away, vec3<f32>(0.0)) - more_away);
        let towards = smoothstep(fog.turn.y, fog.turn.x, dot(direction, fog.sun_direction.xyz));
        light = mix(fog.away.xyz * (1.0 - through_away), light, towards);
        through = mix(through_away, through, towards);
    }
    if fog.mode_enabled.z != 0.0 {
        light *= fog_lit_by(direction);
    }
    return Fog(through, light);
}

/// The distance from the camera that the exponential modes leave clear, 0 in linear fog
/// (REQ-RND-151).
fn fog_clear_distance() -> f32 {
    return fog.ambient.w;
}

/// The fog on the way from `begin` to a place, on a ray of the camera that set out at `eye`. The
/// clear distance counts from the eye, also where the way begins later, as behind the surface
/// of level water.
fn fog_on_the_way(position: vec3<f32>, begin: vec3<f32>, eye: vec3<f32>) -> Fog {
    return fog_with_more(position, begin, eye, vec3<f32>(0.0), vec3<f32>(0.0));
}

/// The same for a surface that stands for more air than its distance says (REQ-RND-160): the
/// optical depth `more` is counted once, with the fog of the way and with its light. Seen away
/// from the sun in fog of two colours it is `more_away`. Without fog there is no air.
fn fog_with_more(
    position: vec3<f32>,
    begin: vec3<f32>,
    eye: vec3<f32>,
    more: vec3<f32>,
    more_away: vec3<f32>,
) -> Fog {
    if !is_fog_enabled() {
        return Fog(vec3<f32>(1.0), vec3<f32>(0.0));
    }
    let way = position - begin;
    let distance = length(way);
    let direction = way / max(distance, 1e-6);
    if get_fog_mode() == 3u {
        // The curve counts from the eye, also where the way begins later.
        let none = vec3<f32>(0.0);
        let before = fog_by_curve(length(begin - eye), direction, none, none);
        let whole = fog_by_curve(length(position - eye), direction, more, more_away);
        let through = whole.through / max(before.through, vec3<f32>(1e-6));
        return Fog(through, (whole.light - before.light) / max(before.through, vec3<f32>(1e-6)));
    }
    let has_more = any(more > vec3<f32>(0.0));
    var s = 0.0;
    let clear = fog_clear_distance();
    if clear > 0.0 {
        let skipped = clamp(clear - length(begin - eye), 0.0, distance);
        if skipped >= distance && !has_more {
            // Nearer than the clear distance: the light of the place, exactly.
            return Fog(vec3<f32>(1.0), vec3<f32>(0.0));
        }
        let foggy_from = begin.y + direction.y * skipped;
        s = (distance - skipped) * fog_mean_density(foggy_from, position.y);
    } else {
        s = distance * fog_mean_density(begin.y, position.y);
    }
    let amount = fog_amount(s);
    if !has_more {
        return Fog(vec3<f32>(1.0 - amount), fog_light(direction) * amount);
    }
    let through = (1.0 - amount) * exp(-more);
    return Fog(through, fog_light(direction) * (1.0 - through));
}

/// The fog between `eye`, where the ray of the camera starts, and a place.
fn fog_between(position: vec3<f32>, eye: vec3<f32>) -> Fog {
    return fog_on_the_way(position, eye, eye);
}

/// Light seen through the fog.
fn through_fog(light: vec3<f32>, between: Fog) -> vec3<f32> {
    return light * between.through + between.light;
}

/// Applies the fog between the camera at `camera_pos` and a place at `world_pos` to the light
/// of the place, in linear HDR space before tone mapping.
fn apply_fog(color: vec3<f32>, world_pos: vec3<f32>, camera_pos: vec3<f32>) -> vec3<f32> {
    if !is_fog_enabled() {
        return color;
    }
    return through_fog(color, fog_between(world_pos, camera_pos));
}

/// First point above the water along a ray from the virtual eye. The capture handles fog
/// from this point to the source; the water surface handles the segment to the real eye.
fn water_crossing(eye: vec3f, place: vec3f, level: f32) -> vec3f {
    let fraction = clamp((level - eye.y) / max(place.y - eye.y, 1e-8), 0., 1.);
    return mix(eye, place, fraction);
}
