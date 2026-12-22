// A filter sample carries visibility, projected penumbra radius, linear depth, and a
// world-space geometric normal, including an explicit background marker (depth zero).
struct ShadowSample {
    values: u32,
    depth: f32,
    normal: u32,
    motion: u32,
}

struct ShadowFrame {
    inverse_projection: mat4x4f,
    inverse_view: mat4x4f,
    previous_view: mat4x4f,
    lamp: vec4f,
    // Projection to pixels (x), orthographic (y), lamp range (z), unused (w).
    projection: vec4f,
    // Width, height, noise frame, history enabled.
    size: vec4u,
    // Current minus previous emitter position in view space and absolute radius change.
    lamp_motion: vec4f,
    // Geometry changed (x), previous instance transforms available (y), jitter offset (zw).
    history_parameters: vec4f,
}

fn sample_values(sample: ShadowSample) -> vec2f {
    return unpack2x16float(sample.values);
}

fn sample_with(sample: ShadowSample, values: vec2f) -> ShadowSample {
    return ShadowSample(pack2x16float(values), sample.depth, sample.normal, sample.motion);
}

fn view_at(frame: ShadowFrame, pixel: vec2u, depth: f32) -> vec3f {
    let uv = (vec2f(pixel) + 0.5) / vec2f(frame.size.xy);
    let clip = vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let view = frame.inverse_projection * clip;
    return view.xyz / view.w;
}

fn guide_normal(sample: ShadowSample) -> vec3f {
    return oct_decode(unpack2x16snorm(sample.normal));
}

fn guide_matches(a: ShadowSample, b: ShadowSample, step: f32) -> bool {
    if a.depth <= 0.0 || b.depth <= 0.0 {
        return false;
    }
    let difference = abs(a.depth - b.depth);
    return difference <= max(0.01, a.depth * 0.015) * step && (a.normal == b.normal || dot(guide_normal(a), guide_normal(b)) > 0.9);
}
