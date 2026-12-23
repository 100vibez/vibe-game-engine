@group(0) @binding(0) var<uniform> shadow_frame: ShadowFrame;
@group(0) @binding(1) var<storage, read> spatial_samples: array<ShadowSample>;
@group(0) @binding(2) var<storage, read> previous_samples: array<ShadowSample>;
@group(0) @binding(3) var<storage, read_write> next_samples: array<ShadowSample>;
@group(0) @binding(4) var<storage, read_write> visibility: array<u32>;
@group(0) @binding(5) var shadow_depth: texture_depth_2d;
@group(0) @binding(6) var motion_vectors: texture_2d<f32>;

struct Neighborhood {
    lo: f32,
    hi: f32,
    mean: f32,
    deviation: f32,
}

fn neighborhood(pixel: vec2u, center: ShadowSample) -> Neighborhood {
    let now = sample_values(center).x;
    var lo = now;
    var hi = now;
    var sum = 0.0;
    var squares = 0.0;
    var count = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let p = vec2u(clamp(vec2i(pixel) + vec2i(x, y), vec2i(0), vec2i(shadow_frame.size.xy) - 1));
            let neighbor = spatial_samples[p.y * shadow_frame.size.x + p.x];
            if guide_matches(center, neighbor, 1.0) {
                let value = sample_values(neighbor).x;
                lo = min(lo, value);
                hi = max(hi, value);
                sum += value;
                squares += value * value;
                count += 1.0;
            }
        }
    }
    let mean = sum / max(count, 1.0);
    return Neighborhood(lo, hi, mean, sqrt(max(squares / max(count, 1.0) - mean * mean, 0.0)));
}

fn adaptive(now: f32, radius: f32, velocity: vec2f, old: f32, nearby: Neighborhood) -> f32 {
    let margin = nearby.deviation * 1.5 + 0.015;
    let bounded = clamp(old, max(nearby.lo, nearby.mean - margin), min(nearby.hi, nearby.mean + margin));
    // Estimate the edge's speed in units of its penumbra, rather than a fixed world or pixel
    // threshold. For moving blockers, disagreement with today's local mean shortens history.
    let movement = length(velocity) / max(radius, 1.0) * 0.15 + shadow_frame.lamp_motion.w / max(shadow_frame.lamp.w, 0.0001);
    let disagreement = abs(old - nearby.mean) / (nearby.deviation + 0.08);
    let instability = movement * 1.2 + shadow_frame.history_parameters.x * disagreement * 0.45;
    // A runtime caster exclusion can remove or restore an entire shadow. Drop conflicting
    // history in those pixels immediately while keeping agreement on unchanged surfaces.
    let membership_changed = shadow_frame.history_parameters.x > 1.5;
    let reject = membership_changed && abs(old - now) > 0.05;
    let weight = select(0.88 / (1.0 + instability), 0.0, reject);
    let current = mix(now, nearby.mean, 0.65 * smoothstep(1.0, 4.0, radius));
    return mix(current, bounded, weight);
}

// A fractional shadow displacement is common when a small aperture moves by only a few
// pixels. Retain the subpixel phase of the history rather than rounding it to whole pixels.
// Each contributing old pixel must still meet the receiver's depth and normal tests.
fn reprojected(before: vec2f, expected: ShadowSample) -> vec2f {
    let size = shadow_frame.size.xy;
    let place = before * vec2f(size) - 0.5;
    let base = vec2i(floor(place));
    let fraction = fract(place);
    var sum = 0.0;
    var weights = 0.0;
    for (var y = 0; y < 2; y++) {
        for (var x = 0; x < 2; x++) {
            let p = base + vec2i(x, y);
            if any(p < vec2i(0)) || any(p >= vec2i(size)) { continue; }
            let old = previous_samples[u32(p.y) * size.x + u32(p.x)];
            if guide_matches(expected, old, 0.5) {
                let w = select(1.0 - fraction.x, fraction.x, x == 1) * select(1.0 - fraction.y, fraction.y, y == 1);
                sum += sample_values(old).x * w;
                weights += w;
            }
        }
    }
    return vec2f(sum / max(weights, 0.00001), weights);
}

fn temporal(pixel: vec2u, center: ShadowSample) -> f32 {
    let values = sample_values(center);
    if shadow_frame.size.w == 0u || center.depth <= 0.0 {
        return values.x;
    }
    let size = vec2f(shadow_frame.size.xy);
    let view = view_at(shadow_frame, pixel, textureLoad(shadow_depth, vec2i(pixel), 0));
    let before = (vec2f(pixel) + 0.5 + unpack2x16float(center.motion)) / size + textureLoad(motion_vectors, vec2i(pixel), 0).xy + shadow_frame.history_parameters.zw;
    if !all(before >= vec2f(0.0)) || !all(before < vec2f(1.0)) {
        return values.x;
    }
    let world = shadow_frame.inverse_view * vec4f(view, 1.0);
    var expected = center;
    expected.depth = -(shadow_frame.previous_view * world).z;
    let old = reprojected(before, expected);
    if old.y < 0.5 {
        return values.x;
    }
    let nearby = neighborhood(pixel, center);
    return adaptive(values.x, values.y, unpack2x16float(center.motion), old.x, nearby);
}

@compute @workgroup_size(8, 8)
fn resolve_shadow(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= shadow_frame.size.xy) {
        return;
    }
    let index = id.y * shadow_frame.size.x + id.x;
    let center = spatial_samples[index];
    let filtered = temporal(id.xy, center);
    next_samples[index] = sample_with(center, vec2f(filtered, sample_values(center).y));
    visibility[index + 4u] = bitcast<u32>(filtered);
}
