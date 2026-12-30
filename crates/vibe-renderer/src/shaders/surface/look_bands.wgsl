// The slot `looks`, version bands: light in bands and a colour for shadows (REQ-RND-144,
// REQ-RND-147, ADR-0218). A surface whose row of the table is empty is lit as without looks.

struct Look {
    // Where each band ends, as the cosine to the light, and the width of the blend there:
    // at, soft, at, soft. A look with one edge has its second out of reach.
    edges: vec4<f32>,
    // Level and tint of the lowest band (rgb), and 1 for a row that has a look (a)
    low: vec4<f32>,
    // Level and tint of the middle band (rgb), and the width of the blend at the edge of a
    // cast shadow, as a share of what the filter of the shadow gives (a)
    middle: vec4<f32>,
    // Level and tint of the highest band (rgb)
    high: vec4<f32>,
    // Colour of bounced and ambient light on the side turned away from the sun (rgb)
    shade: vec4<f32>,
    // The same where only a cast shadow keeps the sun away (rgb)
    cast_shadow: vec4<f32>,
    // The optical depth of the air that the surface stands for, more than its distance says
    // (rgb), REQ-RND-160
    air: vec4<f32>,
    // The same where the surface is seen away from the sun (rgb)
    air_away: vec4<f32>,
}

struct Looks {
    // Row 0: materials that name no look. Rows 1 to 15: the named looks.
    rows: array<Look, 16>,
}

@group(6) @binding(19) var<uniform> looks: Looks;

// The look of the surface that is lit, and how far its normal turns to the next pixel across
// and down.
var<private> look: Look;
var<private> turn_across: vec3<f32>;
var<private> turn_down: vec3<f32>;
// What the look makes of bounced and ambient light: the sun sets it.
var<private> shadow_colour: vec3<f32>;

// An edge is never wider than this because of a turning normal.
const WIDEST_TURN: f32 = 0.5;
// A turn longer than this is no turn of one surface: at an outline and at a crease the next
// pixel belongs to another thing or to another side. Its square.
const NO_TURN: f32 = 0.5;

/// The turn of the normal to the next pixel, if both pixels are of one surface.
fn of_one_surface(turn: vec3<f32>) -> vec3<f32> {
    return select(turn, vec3<f32>(0.0), dot(turn, turn) > NO_TURN);
}

fn look_begins(surface: Surface) {
    look = looks.rows[surface.look];
    turn_across = of_one_surface(surface.turn_across);
    turn_down = of_one_surface(surface.turn_down);
    shadow_colour = vec3<f32>(1.0);
}

fn has_look() -> bool {
    return look.low.a > 0.0;
}

/// The optical depth of the air that the surface stands for, more than its distance says
/// (REQ-RND-160): seen towards the sun, and away from it.
fn look_air() -> vec3<f32> {
    return look.air.xyz;
}

fn look_air_away() -> vec3<f32> {
    return look.air_away.xyz;
}

/// The cosine between the surface and a light. A normal map cannot turn a surface towards a
/// light that is behind it.
fn cosine_to(N: vec3<f32>, L: vec3<f32>) -> f32 {
    let mapped = dot(N, L);
    let flat = dot(flat_normal, L);
    return select(mapped, min(mapped, flat), flat <= 0.0);
}

/// One soft step. The blend is `soft` wide and never thinner than the cosine changes across
/// one pixel, which smooths a hard edge.
fn band_step(cosine: f32, change: f32, at: f32, soft: f32) -> f32 {
    let width = max(max(soft, change), 1e-4);
    return smoothstep(at - 0.5 * width, at + 0.5 * width, cosine);
}

struct Band {
    // Level and tint of the light
    colour: vec3<f32>,
    // 0 in the lowest band, 1 above it
    above: f32,
    // 0 in a cast shadow, 1 outside
    open: f32,
}

/// The band of a light that `reach` of arrives. A cast shadow enters only the lowest edge,
/// so its soft border never shows a middle band, and it never brightens a surface.
fn band_of(N: vec3<f32>, L: vec3<f32>, reach: f32) -> Band {
    let cosine = cosine_to(N, L);
    let change = min(abs(dot(turn_across, L)) + abs(dot(turn_down, L)), WIDEST_TURN);
    let first = band_step(cosine, change, look.edges.x, look.edges.y);
    let second = band_step(cosine, change, look.edges.z, look.edges.w);
    let lit = mix(mix(look.low.rgb, look.middle.rgb, first), look.high.rgb, second);
    let open = clamp((reach - 0.5) / max(look.middle.a, 1e-3) + 0.5, 0.0, 1.0);
    return Band(mix(min(look.low.rgb, lit), lit, open), first, open);
}

/// Light of one light in bands. The highlight stays as the material gives it.
fn banded(
    N: vec3<f32>,
    V: vec3<f32>,
    L: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    F0: vec3<f32>,
    reach: f32,
    band: Band,
) -> vec3<f32> {
    let diffuse = albedo * (1.0 - metallic) * energy.entered / PI * band.colour;
    let NdotL = dot(N, L);
    if NdotL <= 0.0 || dot(flat_normal, L) <= 0.0 {
        return diffuse * radiance;
    }
    let H = normalize(V + L);
    let D = distribution_ggx(N, H, roughness);
    let F = fresnel_schlick(max(dot(H, V), 0.0), F0);
    let visible = visibility_smith(max(dot(N, V), 1e-4), NdotL, roughness);
    let specular = D * visible * F * energy.repeated;
    return (diffuse + specular * NdotL * reach) * radiance;
}

/// Light of a directional light, of which `reach` arrives. The first one is the sun, whose
/// band and shadow decide the colour of bounced and ambient light.
fn sun_lit(
    N: vec3<f32>,
    V: vec3<f32>,
    L: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    F0: vec3<f32>,
    reach: f32,
    first: bool,
) -> vec3<f32> {
    if !has_look() {
        return calculate_brdf(N, V, L, radiance, albedo, metallic, roughness, F0) * reach;
    }
    let band = band_of(N, L, reach);
    if first {
        let in_sight = mix(look.cast_shadow.rgb, vec3<f32>(1.0), band.open);
        shadow_colour = mix(look.shade.rgb, in_sight, band.above);
    }
    return banded(N, V, L, radiance, albedo, metallic, roughness, F0, reach, band);
}

/// Whether a lamp is behind the surface. A band can reach behind it.
fn lamp_is_behind(cosine: f32, flat_cosine: f32) -> bool {
    if !has_look() {
        return cosine <= 0.0 || flat_cosine <= 0.0;
    }
    let dark = all(look.low.rgb == vec3<f32>(0.0));
    return dark && cosine < look.edges.x - 0.5 * max(look.edges.y, WIDEST_TURN);
}

/// Light of a lamp, of which `reach` arrives: in bands by its own cosine. Its fall with
/// distance is in `radiance` and stays smooth.
fn lamp_lit(
    N: vec3<f32>,
    V: vec3<f32>,
    L: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    F0: vec3<f32>,
    reach: f32,
) -> vec3<f32> {
    if !has_look() {
        return calculate_brdf(N, V, L, radiance * reach, albedo, metallic, roughness, F0);
    }
    let band = band_of(N, L, reach);
    return banded(N, V, L, radiance, albedo, metallic, roughness, F0, reach, band);
}

/// Bounced and ambient light as the look colours it: it stays smooth, and adds no light
/// where there is none.
fn shaded(light: vec3<f32>) -> vec3<f32> {
    return light * shadow_colour;
}
