// What the bodies of the scene leave of the light of the sky (REQ-RND-171, ADR-0234). A game
// gives a body one box or a few, and a surface near a box loses what the box hides from it.
// Nothing is read of the picture, so the underside of a body counts too.
//
// The part of the even light that a polygon hides is a sum over its edges (Lambert). The
// outline of a box, as a point sees it, has four to six. A sum over the same edges in
// directions that are stretched to the shape of the mirrored lobe gives the part of the
// mirrored light (linearly transformed cosines, Heitz et al. 2016).

/// Under this roughness the border of a box in the mirrored light gets no sharper. The sum
/// loses its precision where the lobe is as narrow as a line.
const SHARPEST_BODY: f32 = 0.1;

/// The angle between two directions over its sine and over a whole turn, from their cosine.
/// An arc cosine is not precise enough here and shows as rings (Hill and Heitz 2016).
fn angle_over_sine(cosine: f32) -> f32 {
    let y = abs(cosine);
    let part = (0.8543985 + (0.4965155 + 0.0145206 * y) * y) / (3.4175940 + (4.1616724 + y) * y);
    return select(0.5 * inverseSqrt(max(1.0 - y * y, 1e-7)) - part, part, cosine > 0.0);
}

/// What the edge between two directions adds to the hidden part of a lobe around z.
fn hidden_at_edge(first: vec3<f32>, second: vec3<f32>) -> f32 {
    let a = normalize(first);
    let b = normalize(second);
    return (a.y * b.x - a.x * b.y) * angle_over_sine(clamp(dot(a, b), -1.0, 1.0));
}

/// The four edges of a box along one axis. `place` and `size` have that axis first. An edge
/// is part of the outline where one of its two sides is seen and the other is not. `even`
/// and `lobe` take a direction to the lobe of the even and of the mirrored light.
fn hidden_along(place: vec3<f32>, size: vec3<f32>, even: mat3x3<f32>, lobe: mat3x3<f32>) -> vec2<f32> {
    var hidden = vec2<f32>(0.0);
    for (var i = 0u; i < 4u; i = i + 1u) {
        let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
        let seen = place.yz * corner > size.yz;
        if seen.x == seen.y {
            continue;
        }
        let across = corner * size.yz - place.yz;
        let first = vec3<f32>(-size.x - place.x, across);
        let second = vec3<f32>(size.x - place.x, across);
        let turn = corner.x * corner.y * select(-1.0, 1.0, seen.x);
        hidden += turn * vec2<f32>(
            hidden_at_edge(even * first, even * second),
            hidden_at_edge(lobe * first, lobe * second),
        );
    }
    return hidden;
}

/// The same matrix for directions whose parts are in the order y, z, x.
fn turned(m: mat3x3<f32>) -> mat3x3<f32> {
    return mat3x3<f32>(m[1], m[2], m[0]);
}

/// A direction at right angles to another.
fn beside(N: vec3<f32>) -> vec3<f32> {
    let axis = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(N.x) >= 0.7);
    return normalize(cross(axis, N));
}

/// The normal that mirrors a view above the surface. Where a normal map tilts away from the
/// camera, the mirrored way goes into the surface. It meets the ground beside it, which
/// mirrors it up again, so its height over the flat surface is turned around.
fn mirrors_upward(N: vec3<f32>, V: vec3<f32>) -> vec3<f32> {
    let mirrored = 2.0 * max(dot(N, V), 1e-3) * N - V;
    let height = dot(mirrored, flat_normal);
    if height >= 0.0 {
        return N;
    }
    return normalize(mirrored - 2.0 * height * flat_normal + V);
}

/// The part of the even light (x) and of the mirrored light (y) that a box hides from a
/// place with the normal `N`. `M` is the normal for the mirrored light. All are in the space
/// of the box, whose middle is the origin.
fn hidden_by_box(
    place: vec3<f32>,
    size: vec3<f32>,
    N: vec3<f32>,
    M: vec3<f32>,
    V: vec3<f32>,
    roughness: f32,
) -> vec2<f32> {
    let facing = max(dot(M, V), 1e-3);
    let mirrored = 2.0 * facing * M - V;
    let tangent = beside(N);
    let level = cross(M, V);
    let is_steep = dot(level, level) < 1e-6;
    let aside = beside(M);
    let side = select(normalize(select(level, aside, is_steep)), aside, is_steep);
    // The slopes of the lobe are twice those of its facets, and narrower across the view.
    let smooth_as = max(roughness, SHARPEST_BODY);
    let wide = 2.0 * smooth_as * smooth_as;
    let even = transpose(mat3x3<f32>(tangent, cross(N, tangent), N));
    let lobe = transpose(mat3x3<f32>(
        side / (wide * facing),
        cross(mirrored, side) / wide,
        mirrored,
    ));
    var hidden = hidden_along(place, size, even, lobe);
    let even_y = turned(even);
    let lobe_y = turned(lobe);
    hidden += hidden_along(place.yzx, size.yzx, even_y, lobe_y);
    hidden += hidden_along(place.zxy, size.zxy, turned(even_y), turned(lobe_y));
    // The part of the lobe that is over the surface at all.
    let high = facing * facing;
    let over = 0.5 + 0.5 * facing * inverseSqrt(high + wide * wide * (1.0 - high));
    return clamp(vec2<f32>(hidden.x, hidden.y / over), vec2<f32>(0.0), vec2<f32>(1.0));
}

/// What the bodies leave of the even light (x) and of the mirrored light (y) at a place, for
/// a surface of a roughness. Both are 1 in a scene without bodies.
fn bodies_leave(position: vec3<f32>, N: vec3<f32>, V: vec3<f32>, roughness: f32) -> vec2<f32> {
    var left = vec2<f32>(1.0);
    if lighting.num_bodies == 0u {
        return left;
    }
    let M = mirrors_upward(N, V);
    for (var i = 0u; i < lighting.num_bodies; i = i + 1u) {
        let to_box = lighting.bodies[i].to_box;
        let size = lighting.bodies[i].size.xyz;
        let reach = lighting.bodies[i].size.w;
        let place = (vec4<f32>(position, 1.0) * to_box).xyz;
        // Inside of the box the light stays, and it ends without a border.
        let away = length(max(abs(place) - size, vec3<f32>(0.0)));
        if away <= 0.0 || away >= reach {
            continue;
        }
        let counts = smoothstep(0.0, 0.01 * reach, away) * (1.0 - smoothstep(0.5 * reach, reach, away));
        let normal = (vec4<f32>(N, 0.0) * to_box).xyz;
        let mirroring = (vec4<f32>(M, 0.0) * to_box).xyz;
        let viewer = (vec4<f32>(V, 0.0) * to_box).xyz;
        left *= 1.0 - counts * hidden_by_box(place, size, normal, mirroring, viewer, roughness);
    }
    return left;
}
