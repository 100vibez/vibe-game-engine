@group(0) @binding(0) var<uniform> shadow_frame: ShadowFrame;
@group(0) @binding(1) var<storage, read> input_samples: array<ShadowSample>;
@group(0) @binding(2) var<storage, read_write> output_samples: array<ShadowSample>;

fn at(pixel: vec2i) -> ShadowSample {
    let p = vec2u(clamp(pixel, vec2i(0), vec2i(shadow_frame.size.xy) - 1));
    return input_samples[p.y * shadow_frame.size.x + p.x];
}

// The first stage sees neighbouring blocker distances even at a lit sample. The next stage
// uses that propagated estimate. Both limit support to a fraction of the projected penumbra,
// so contact edges and small aperture highlights do not receive a minimum-radius blur.
fn spatial_filter(pixel: vec2i, axis: vec2i, maximum_stride: f32) -> ShadowSample {
    var center = at(pixel);
    let values = sample_values(center);
    if center.depth <= 0.0 {
        return center;
    }
    var radius = values.y;
    for (var i = -1; i <= 1; i += 2) {
        let neighbor = at(pixel + axis * i);
        if guide_matches(center, neighbor, 1.0) {
            let neighbor_radius = sample_values(neighbor).y;
            if neighbor_radius > radius {
                radius = neighbor_radius;
                center.motion = neighbor.motion;
            }
        }
    }
    if radius <= 0.5 {
        return sample_with(center, vec2f(values.x, radius));
    }
    let stride = i32(clamp(round(radius * 0.25), 1.0, maximum_stride));
    var sum = values.x * 6.0;
    var weight = 6.0;
    for (var i = -2; i <= 2; i++) {
        if i == 0 { continue; }
        let neighbor = at(pixel + axis * (i * stride));
        let distance = f32(abs(i * stride));
        if guide_matches(center, neighbor, max(1.0, distance * 0.5)) {
            let w = select(1.0, 4.0, abs(i) == 1) * clamp(radius * 0.5 + 0.5 - distance, 0.0, 1.0);
            sum += sample_values(neighbor).x * w;
            weight += w;
        }
    }
    return sample_with(center, vec2f(sum / weight, radius));
}

@compute @workgroup_size(8, 8)
fn horizontal(@builtin(global_invocation_id) id: vec3u) {
    if all(id.xy < shadow_frame.size.xy) {
        output_samples[id.y * shadow_frame.size.x + id.x] = spatial_filter(vec2i(id.xy), vec2i(1, 0), 8.0);
    }
}

@compute @workgroup_size(8, 8)
fn vertical(@builtin(global_invocation_id) id: vec3u) {
    if all(id.xy < shadow_frame.size.xy) {
        output_samples[id.y * shadow_frame.size.x + id.x] = spatial_filter(vec2i(id.xy), vec2i(0, 1), 8.0);
    }
}
