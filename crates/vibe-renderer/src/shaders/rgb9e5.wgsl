// Colours of light in 32 bits: three mantissas of 9 bits with a shared exponent of 5 bits,
// as the format RGB9E5 of GPUs stores them. The volumes of probes keep the light of each pixel
// so (ADR-0119).

const RGB9E5_MAX: f32 = 65408.0;

fn pack_rgb9e5(colour: vec3<f32>) -> u32 {
    let c = clamp(colour, vec3<f32>(0.0), vec3<f32>(RGB9E5_MAX));
    let largest = max(c.r, max(c.g, c.b));
    var exponent = max(-16.0, floor(log2(largest))) + 16.0;
    var step = exp2(exponent - 24.0);
    if floor(largest / step + 0.5) >= 512.0 {
        step = step * 2.0;
        exponent = exponent + 1.0;
    }
    let m = vec3<u32>(floor(c / step + 0.5));
    return m.r | (m.g << 9u) | (m.b << 18u) | (u32(exponent) << 27u);
}

fn unpack_rgb9e5(packed: u32) -> vec3<f32> {
    let step = exp2(f32(packed >> 27u) - 24.0);
    let m = vec3<u32>(packed & 511u, (packed >> 9u) & 511u, (packed >> 18u) & 511u);
    return vec3<f32>(m) * step;
}
