// The light at a hit beside a near body, for the reflections on the screen (REQ-RND-174).
// Joined with `ssr_gather.wgsl` and `ssr_resolve.wgsl`, which have `scene_depth` and
// `distance_of`.

/// Where the light at a hit is read, in widths of what is read there: as far as the filter
/// of the scene's copy and the reading between its pixels take it from.
const AROUND_A_HIT: array<vec2<f32>, 8> = array<vec2<f32>, 8>(
    vec2<f32>(1.5, 0.0),
    vec2<f32>(-1.5, 0.0),
    vec2<f32>(0.0, 1.5),
    vec2<f32>(0.0, -1.5),
    vec2<f32>(0.6, 0.6),
    vec2<f32>(-0.6, 0.6),
    vec2<f32>(0.6, -0.6),
    vec2<f32>(-0.6, -0.6),
);

/// Something less than this part of the way to a hit is a body before it, and no part of
/// what the ray met.
const MUCH_NEARER: f32 = 0.5;

/// How wide the light at a hit is read, in pixels: `width`, or one pixel where a body much
/// nearer to the camera would be read with it. The rays around still spread the light.
fn width_at(hit_uv: vec2<f32>, width: f32) -> f32 {
    if width <= 1.0 {
        return width;
    }
    let size = vec2<i32>(textureDimensions(scene_depth));
    let hit = hit_uv * vec2<f32>(size);
    let limit = MUCH_NEARER
        * distance_of(textureLoad(scene_depth, clamp(vec2<i32>(hit), vec2<i32>(0), size - 1), 0));
    for (var i = 0; i < 8; i = i + 1) {
        let place = clamp(vec2<i32>(hit + AROUND_A_HIT[i] * width), vec2<i32>(0), size - 1);
        if distance_of(textureLoad(scene_depth, place, 0)) < limit {
            return 1.0;
        }
    }
    return width;
}
