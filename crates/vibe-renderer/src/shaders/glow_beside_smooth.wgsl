// Smooths what glows beside the picture over time, and weighs it for bloom (REQ-RND-106, ADR-0187).
// It follows glow_beside_wide.wgsl.

@group(0) @binding(0) var<uniform> wide: Wide;
// The light of this frame, and how bright the picture shows it (a).
@group(0) @binding(1) var light: texture_2d<f32>;
// What is known of what glows there: see `place_of_light`.
@group(0) @binding(2) var places: texture_2d<f32>;
@group(0) @binding(3) var history: texture_2d<f32>;
@group(0) @binding(4) var linear_sampler: sampler;

struct Smoothed {
    // What the next frame remembers.
    @location(0) history: vec4<f32>,
    // What bloom reads.
    @location(1) glow: vec4<f32>,
}

@vertex
fn vs_smooth(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i32(index & 1u) * 4 - 1), f32(i32(index >> 1u) * 4 - 1), 0.0, 1.0);
}

fn brightest(light: vec4<f32>) -> f32 {
    return max(light.r, max(light.g, light.b));
}

// Where the farthest at a place was in the frame before, for what is no body.
fn far_motion(uv: vec2<f32>) -> vec2<f32> {
    let clip = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let before = wide.far_before * vec4<f32>(clip, 1.0, 1.0);
    let then = before.xy / before.w * vec2<f32>(0.5, -0.5) + 0.5;
    return select(vec2<f32>(0.0), then - uv, before.w > 0.0);
}

@fragment
fn fs_smooth(@builtin(position) position: vec4<f32>) -> Smoothed {
    let size = vec2<f32>(textureDimensions(light));
    let uv = position.xy / size;
    // Where the frame has this place, with its shift. The glow falls by a tenth over a pixel, so
    // without this it would tremble.
    let here = uv + wide.fresh.yz;
    let now = textureSampleLevel(light, linear_sampler, here, 0.0);
    // What of the light around may have been here.
    var most = vec2<f32>(0.0);
    var body = vec4<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let place = here + (vec2<f32>(f32(i % 3), f32(i / 3)) - 1.0) / size;
        let there = textureSampleLevel(light, linear_sampler, place, 0.0);
        most = max(most, vec2<f32>(brightest(there), there.a));
        body += textureSampleLevel(places, linear_sampler, place, 0.0);
    }
    let has_body = body.w > 0.0001;
    let far = far_motion(uv);
    let motion = select(far, body.xy / max(body.w, 0.0001), has_body);
    let then = uv + motion;
    var old = textureSampleLevel(history, linear_sampler, then, 0.0);
    if wide.fresh.w == 0.0 || any(then < vec2<f32>(0.0)) || any(then > vec2<f32>(1.0)) {
        old = vec4<f32>(0.0);
    }
    // A lamp that is off or hidden is gone with this frame.
    let cut = min(1.0, most.x / max(brightest(old), 0.000001));
    old = vec4<f32>(old.rgb * cut, min(old.a, most.y));
    let kept = mix(old, now, wide.fresh.x);

    let canvas = wide.canvas;
    let place = uv * (canvas.xy + 2.0 * canvas.z) - canvas.z;
    let given = select(given_beside(place, canvas), body.z / max(body.w, 0.0001), has_body);
    return Smoothed(kept, vec4<f32>(kept.rgb * given, kept.a));
}
