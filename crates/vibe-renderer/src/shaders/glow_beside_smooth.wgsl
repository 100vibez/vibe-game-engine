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

// How far the band around the edge reaches into the picture, in its pixels: the hand-over, and what
// the filter of bloom reads beside it.
fn band_inside() -> f32 {
    return wide.canvas.w + 8.0;
}

// The band, in four parts: above, below, left and right. Nothing reads the light in the middle, and
// a side without a lamp stays dark.
@vertex
fn vs_smooth(
    @builtin(vertex_index) index: u32, @builtin(instance_index) part: u32
) -> @builtin(position) vec4<f32> {
    let deep = (wide.canvas.z + band_inside()) / (wide.canvas.xy + 2.0 * wide.canvas.z);
    let sides = u32(wide.most.y);
    let has = vec4<bool>((sides & 8u) != 0u, (sides & 4u) != 0u, (sides & 1u) != 0u, (sides & 2u) != 0u);
    if !has[part] {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    var low = vec2<f32>(0.0);
    var high = vec2<f32>(1.0);
    switch part {
        case 0u: { high.y = deep.y; }
        case 1u: { low.y = 1.0 - deep.y; }
        default: {
            // The corners belong to the parts above and below, when they are drawn.
            low.y = select(0.0, deep.y, has.x);
            high.y = select(1.0, 1.0 - deep.y, has.y);
            if part == 2u {
                high.x = deep.x;
            } else {
                low.x = 1.0 - deep.x;
            }
        }
    }
    // Two triangles
    let corner = vec2<f32>(f32((0x1au >> index) & 1u), f32((0x34u >> index) & 1u));
    let uv = mix(low, high, corner);
    return vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
}

// Whether the light of the frame before is known at a place: in the band, and not at its rim.
fn is_known(uv: vec2<f32>) -> bool {
    let canvas = wide.canvas;
    let place = uv * (canvas.xy + 2.0 * canvas.z) - canvas.z;
    let away = max(-place, place - canvas.xy);
    let far = max(away.x, away.y);
    return far > 3.0 - band_inside() && far < canvas.z;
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
    if wide.fresh.w == 0.0 {
        old = vec4<f32>(0.0);
    }
    // A lamp that is off or hidden is gone with this frame.
    let cut = min(1.0, most.x / max(brightest(old), 0.000001));
    old = vec4<f32>(old.rgb * cut, min(old.a, most.y));
    // What comes out of the picture was seen there, and what comes from farther out counts for nothing
    // yet. So both count at once.
    let kept = mix(old, now, select(1.0, wide.fresh.x, is_known(then)));

    let canvas = wide.canvas;
    let place = uv * (canvas.xy + 2.0 * canvas.z) - canvas.z;
    let given = select(given_beside(place, canvas), body.z / max(body.w, 0.0001), has_body);
    return Smoothed(kept, vec4<f32>(kept.rgb * given, kept.a));
}
