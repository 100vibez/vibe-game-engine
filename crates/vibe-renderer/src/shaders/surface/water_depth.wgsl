// How deep level water is at a place (REQ-RND-163). This is the one place that knows where the
// depth comes from: a second source for a sea or a long river belongs here, and the look in
// level_water.wgsl does not change with it.

/// The depth at one point of the map, in parts of the greatest one: less than zero on dry land.
/// The map holds square roots, and mixing those is not mixing depths, so each point is decoded
/// before it is mixed.
fn depth_at_point(point: vec2i) -> f32 {
    let stored = textureLoad(depth_map, point, 0);
    return stored.r * stored.r - stored.b * stored.b;
}

/// The depth of the water below a place of its surface, in metres. Less than zero where the
/// ground is higher than the water.
fn water_depth_at(p: vec3f) -> f32 {
    let deepest = water.loss.w;
    if water.has_map.x == 0. {
        return deepest;
    }
    let size = vec2i(textureDimensions(depth_map));
    let on_map = vec2f(dot(water.across, vec4f(p, 1.)), dot(water.down, vec4f(p, 1.)));
    let at = saturate(on_map) * vec2f(size - 1);
    let first = clamp(vec2i(at), vec2i(0), max(size - 2, vec2i(0)));
    let last = min(first + 1, size - 1);
    let part = at - vec2f(first);
    let near = mix(depth_at_point(first), depth_at_point(vec2i(last.x, first.y)), part.x);
    let far = mix(depth_at_point(vec2i(first.x, last.y)), depth_at_point(last), part.x);
    return deepest * mix(near, far, part.y);
}
