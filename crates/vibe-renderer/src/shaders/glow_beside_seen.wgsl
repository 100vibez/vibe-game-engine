// How much of a point is seen past the bodies in a depth with four samples, for what glows beside the
// picture (ADR-0187). Whoever uses it binds the `camera`.

// NOTE: This struct must match CameraUniformPbr in uniforms.rs exactly!
struct CameraUniform {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    inverse_view_proj: mat4x4<f32>,
    // The factor of the exposure of the camera (x)
    exposure: vec4<f32>,
}

// The places of the four samples from the middle of a pixel, the same on every GPU.
const ACROSS = vec4<f32>(-0.125, 0.375, -0.375, 0.125);
const DOWN = vec4<f32>(-0.375, -0.125, 0.125, 0.375);

// The most by which the depth of a wall changes from one pixel to the next. More is a step from one
// body to another. A wall that is slanted by 80 degrees is 6 times as deep as wide.
fn steepest_wall(depth: f32, lines: f32) -> f32 {
    let pixels = camera.projection[1].y * lines / 2.0;
    let deep = -camera.projection[2].z;
    if camera.projection[3].w == 0.0 {
        return 6.0 * max(deep - depth, 0.0) / pixels;
    }
    return 6.0 * deep / pixels;
}

// How much of the samples of a pixel lets a point be seen, and how much they count: the more, the
// nearer they are to the point, up to one pixel.
//
// A wall is flat, so its depth at the point follows from the samples together. A sample alone would
// be a slanted wall at another depth, and a lamp on it would be partly behind it.
fn seen_past(
    hiders: texture_depth_multisampled_2d, pixel: vec2<f32>, place: vec2<f32>, depth: f32, lines: f32
) -> vec2<f32> {
    let samples = vec4<f32>(
        textureLoad(hiders, vec2<i32>(pixel), 0),
        textureLoad(hiders, vec2<i32>(pixel), 1),
        textureLoad(hiders, vec2<i32>(pixel), 2),
        textureLoad(hiders, vec2<i32>(pixel), 3)
    );
    let right = place.x - pixel.x - 0.5 - ACROSS;
    let below = place.y - pixel.y - 0.5 - DOWN;
    var slope = vec2<f32>(dot(samples, ACROSS), dot(samples, DOWN)) / dot(ACROSS, ACROSS);
    if length(slope) > steepest_wall(dot(samples, vec4<f32>(0.25)), lines) {
        slope = vec2<f32>(0.0);
    }
    let there = samples + slope.x * right + slope.y * below;
    let near = max(1.0 - abs(right), vec4<f32>(0.0)) * max(1.0 - abs(below), vec4<f32>(0.0));
    let seen = select(vec4<f32>(0.0), near, vec4<f32>(depth) <= there);
    return vec2<f32>(dot(seen, vec4<f32>(1.0)), dot(near, vec4<f32>(1.0)));
}

// How much of a point at a depth is seen past the bodies of a picture. At the edge of a wall it is a
// part, so that a lamp comes out from behind it over a distance. `flat_walls` is whether the bodies
// may be walls; those of a few pixels are not.
fn part_seen(
    hiders: texture_depth_multisampled_2d, point: vec4<f32>, depth: f32, flat_walls: bool
) -> f32 {
    let size = vec2<f32>(textureDimensions(hiders));
    // With so many lines every slope is a step. It costs less than to ask at each sample.
    let lines = select(1e20, size.y, flat_walls);
    let place = (point.xy / point.w * vec2<f32>(0.5, -0.5) + 0.5) * size;
    var seen = vec2<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let pixel = floor(place) + vec2<f32>(f32(i % 3), f32(i / 3)) - 1.0;
        let inside = clamp(pixel, vec2<f32>(0.0), size - 1.0);
        seen += seen_past(hiders, inside, place, depth, lines);
    }
    return seen.x / max(seen.y, 0.0001);
}
