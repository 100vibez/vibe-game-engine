// The wide picture of what is beside the picture, for bloom (REQ-RND-106, ADR-0187).

// NOTE: This struct must match Wide in bloom/beside/smooth.rs exactly!
struct Wide {
    // The lens of the picture with what is beside it, with the shift of this frame.
    projection: mat4x4<f32>,
    // From the world to that picture in the frame before, without a shift.
    before: mat4x4<f32>,
    // From a place in this frame to where the farthest is in the one before.
    far_before: mat4x4<f32>,
    // The picture in pixels (xy), the border on each side, and how far the hand-over goes inside.
    canvas: vec4<f32>,
    // The part of a frame in the light over time (x), where 1 is no memory, and the shift of this
    // frame as a part of the wide picture (yz). Whether the frame before had any light (w).
    fresh: vec4<f32>,
    // The most light that bloom reads, after the exposure (x). 0 is no limit. And the sides of the
    // picture that have a lamp (y): 1 left, 2 right, 4 bottom, 8 top.
    most: vec4<f32>,
}

// The light that bloom reads of a point of the picture: not more than its limit, nor than the
// picture can store. It is so before the light of a small body is spread over a wider one, as
// otherwise that would glow more beside the picture than in it.
fn as_bloom_reads(light: vec3<f32>, limit: f32, exposure: f32) -> vec3<f32> {
    let most = max(light.r, max(light.g, light.b));
    var part = min(1.0, 65504.0 / max(most, 0.0001));
    if limit > 0.0 {
        let seen = dot(light, vec3<f32>(0.2126, 0.7152, 0.0722)) * exposure;
        part = min(part, limit / max(seen, 0.0001));
    }
    return light * part;
}

// How much of the light at a place of the picture, in its pixels, the small picture gives. It takes
// over from the picture inside, and fades outside, so that a lamp on its way out loses its glow
// over a distance.
fn given_beside(place: vec2<f32>, canvas: vec4<f32>) -> f32 {
    let away = max(-place, place - canvas.xy);
    let far = max(away.x, away.y);
    let near = smoothstep(0.0, 1.0, 1.0 - max(far, 0.0) / canvas.z);
    return near * smoothstep(0.0, 1.0, 1.0 + far / canvas.w);
}

// What the small picture knows of a point that glows, for the smoothing: how far it was away in the
// frame before (xy), as a part of the wide picture, how much of its light counts (z), and its
// light, which the others are multiplied with (w). So of two bodies at a pixel the brighter counts,
// and one that is hidden does not. `drawn` is the point with the `shift` of the frame.
fn place_of_light(
    drawn: vec4<f32>, shift: vec2<f32>, before: vec4<f32>, light: f32, canvas: vec4<f32>
) -> vec4<f32> {
    let now = vec4<f32>(drawn.xy - shift * vec2<f32>(2.0, -2.0) * drawn.w, drawn.zw);
    let moved = (before.xy / before.w - now.xy / now.w) * vec2<f32>(0.5, -0.5);
    let given = given_beside(place_in_picture(now, canvas), canvas);
    // Not so much that the sum of some has no number in the format.
    return vec4<f32>(moved, given, 1.0) * min(light, 1000.0);
}

// The place in the picture, in its pixels, of a point in the clip space of the wide picture.
fn place_in_picture(point: vec4<f32>, canvas: vec4<f32>) -> vec2<f32> {
    let part = point.xy / point.w * vec2<f32>(0.5, -0.5) + 0.5;
    return part * (canvas.xy + 2.0 * canvas.z) - canvas.z;
}
