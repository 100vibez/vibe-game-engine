// The slot `looks`, version bands: light in bands, a colour for shadows and a highlight with an
// edge (REQ-RND-144, REQ-RND-147, REQ-RND-148, ADR-0218). A surface whose row of the table is
// empty is lit as without looks.

struct Look {
    // Where each band ends, as the cosine to the light, and the width of the blend there:
    // at, soft, at, soft. A look with one edge has its second out of reach.
    edges: vec4<f32>,
    // Level and tint of the lowest band (rgb), and 1 for a row that has a look (a)
    low: vec4<f32>,
    // Level and tint of the middle band (rgb), and the width of the blend at the edge of a
    // cast shadow, as a share of what the filter of the shadow gives (a)
    middle: vec4<f32>,
    // Level and tint of the highest band (rgb), and the roughness from which a surface has no
    // highlight with an edge (a)
    high: vec4<f32>,
    // Colour of bounced and ambient light on the side turned away from the sun (rgb)
    shade: vec4<f32>,
    // The same where only a cast shadow keeps the sun away (rgb)
    cast_shadow: vec4<f32>,
    // The highlight with an edge: where it ends as a share of its peak, the width of the blend
    // there, its brightness and its size. All 0: the highlight of the material.
    highlight: vec4<f32>,
    // The colour of that highlight (rgb) and its stretch along the horizon of the picture (a)
    highlight_tint: vec4<f32>,
}

struct Looks {
    // Row 0: materials that name no look. Rows 1 to 15: the named looks.
    rows: array<Look, 16>,
}

@group(6) @binding(19) var<uniform> looks: Looks;

// The row of the look of the surface that is lit, and how far its normal turns to the next
// pixel across and down. The settings are read from the table where they are used: a copy of
// the whole row costs every pixel time, also one without a look.
var<private> look_row: u32;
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
    look_row = surface.look;
    turn_across = of_one_surface(surface.turn_across);
    turn_down = of_one_surface(surface.turn_down);
    shadow_colour = vec3<f32>(1.0);
}

fn has_look() -> bool {
    return looks.rows[look_row].low.a > 0.0;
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
    let first = band_step(
        cosine, change, looks.rows[look_row].edges.x, looks.rows[look_row].edges.y,
    );
    let second = band_step(
        cosine, change, looks.rows[look_row].edges.z, looks.rows[look_row].edges.w,
    );
    let lit = mix(
        mix(looks.rows[look_row].low.rgb, looks.rows[look_row].middle.rgb, first),
        looks.rows[look_row].high.rgb,
        second,
    );
    let open = clamp((reach - 0.5) / max(looks.rows[look_row].middle.a, 1e-3) + 0.5, 0.0, 1.0);
    return Band(mix(min(looks.rows[look_row].low.rgb, lit), lit, open), first, open);
}

// The half vector turns by about this much from one pixel to the next on a flat surface.
const LEAST_CHANGE: f32 = 5e-4;
// The blend at the edge of a highlight, in pixels of turning normal.
const HIGHLIGHT_BLEND: f32 = 1.5;
// A highlight fades over this much roughness below the roughness at which it is gone.
const HIGHLIGHT_FADE: f32 = 0.15;

/// How much of its highlight with an edge a surface of this roughness has. A rough surface
/// has none: its highlight would be as wide as the surface.
fn highlight_of(roughness: f32) -> f32 {
    let upto = looks.rows[look_row].high.a;
    let fades = 1.0 - smoothstep(upto - HIGHLIGHT_FADE, upto, roughness);
    return select(fades, 1.0, upto >= 1.0);
}

/// The sine between the normal and the half vector at which the highlight of a material with
/// the squared width `a2` has the share `share` of its peak.
fn sine_at(share: f32, a2: f32) -> f32 {
    return sqrt(a2 * (inverseSqrt(share) - 1.0) / (1.0 - a2));
}

/// How much of the highlight with an edge a light gives: 1 inside the edge, 0 outside. The
/// edge lies where the highlight of the material, as wide as `size` makes it, has the share
/// `at` of its peak.
fn edged_highlight(N: vec3<f32>, H: vec3<f32>, roughness: f32) -> f32 {
    let width = min(roughness * roughness * looks.rows[look_row].highlight.w, 0.99);
    let a2 = width * width;
    // How far the half vector is from the normal, in the surface.
    let aside = H - N * dot(N, H);
    var distance = dot(aside, aside);
    let stretch = looks.rows[look_row].highlight_tint.a;
    // The horizon of the picture, laid into the surface.
    let right = (vec4<f32>(1.0, 0.0, 0.0, 0.0) * camera.view).xyz;
    let across = right - N * dot(N, right);
    let along = dot(across, across);
    if stretch != 0.0 && along > 1e-4 {
        let level_way = across * inverseSqrt(along);
        let wide = dot(aside, level_way) / (1.0 + stretch);
        let high = dot(aside, cross(N, level_way)) / (1.0 - stretch);
        distance = wide * wide + high * high;
    }
    let at = looks.rows[look_row].highlight.x;
    let inner = sine_at(min(at + 0.5 * looks.rows[look_row].highlight.y, 1.0), a2);
    let outer = sine_at(max(at - 0.5 * looks.rows[look_row].highlight.y, 1e-3), a2);
    let turn = min(length(turn_across) + length(turn_down), WIDEST_TURN);
    // Wider than the blend of a band: a highlight is many times brighter than the surface
    // around it, and a thinner border does not stay at rest when the picture is smoothed over
    // time.
    let blend = 0.5 * max(outer - inner, HIGHLIGHT_BLEND * max(turn, LEAST_CHANGE));
    let edge = sine_at(at, a2);
    return 1.0 - smoothstep(edge - blend, edge + blend, sqrt(distance));
}

/// Light of one light in bands. The highlight is that of the material, or the one with an
/// edge where the look has it.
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
    if looks.rows[look_row].highlight.x > 0.0 {
        // One brightness inside the edge: a share of what the light gives a white matt surface
        // that faces it. A metal gives it its colour. It ends with the band of a cast shadow.
        let colour = looks.rows[look_row].highlight_tint.rgb
            * mix(vec3<f32>(1.0), albedo, metallic);
        let facing = clamp(NdotL * 20.0, 0.0, 1.0) * band.open * highlight_of(roughness);
        let highlight = edged_highlight(N, H, roughness)
            * looks.rows[look_row].highlight.z / PI;
        return (diffuse + colour * highlight * facing) * radiance;
    }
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
        let in_sight = mix(looks.rows[look_row].cast_shadow.rgb, vec3<f32>(1.0), band.open);
        shadow_colour = mix(looks.rows[look_row].shade.rgb, in_sight, band.above);
    }
    return banded(N, V, L, radiance, albedo, metallic, roughness, F0, reach, band);
}

/// Whether a lamp is behind the surface. A band can reach behind it.
fn lamp_is_behind(cosine: f32, flat_cosine: f32) -> bool {
    if !has_look() {
        return cosine <= 0.0 || flat_cosine <= 0.0;
    }
    let dark = all(looks.rows[look_row].low.rgb == vec3<f32>(0.0));
    return dark && cosine < looks.rows[look_row].edges.x
        - 0.5 * max(looks.rows[look_row].edges.y, WIDEST_TURN);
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
