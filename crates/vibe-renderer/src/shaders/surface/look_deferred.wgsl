// The slot `looks`, version bands, for the pass that lights all pixels at once: what the
// G-buffer says about the look of a pixel (ADR-0218).

/// The row of the look in the number that holds it above the occlusion of the material.
fn look_of(packed: f32) -> u32 {
    return u32(clamp(ceil(packed) - 1.0, 0.0, 15.0));
}

/// The occlusion of the material in the same number. One step above a row stands for an
/// occlusion of 0 (`with_look` in gbuffer.wgsl).
fn occlusion_of(packed: f32) -> f32 {
    let row = look_of(packed);
    let rest = packed - f32(row);
    return select(rest, 0.0, row > 0u && rest == 1.0 / 128.0);
}

/// How far the normal turns to the next pixel across (x) and down (y). The pass draws one
/// triangle over the picture, so the derivative of what was read at a pixel is the difference
/// to the pixel beside it, without a second read.
fn turn_across_of(normal: vec3<f32>) -> vec3<f32> {
    return dpdxFine(normal);
}

fn turn_down_of(normal: vec3<f32>) -> vec3<f32> {
    return dpdyFine(normal);
}
