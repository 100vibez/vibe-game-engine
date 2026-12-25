// Bloom post-processing shader
//
// Implements a high-quality bloom effect using:
// - 13-tap downsampling, with a limit for glints when nothing smooths the picture over time
// - 9-tap tent filter upsampling
// - No threshold by default; a soft threshold with a knee when one is set
// - A weight for each level, for the width that the scene asks for (ADR-0177)
//
// After Jimenez (2014), SIGGRAPH course Advances in Real-Time Rendering in Games

// Bind group 0: Source texture and parameters
@group(0) @binding(0) var source_texture: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> params: BloomParams;

struct BloomParams {
    // Brightness below which light does not glow. 0 lets all light through.
    threshold: f32,
    // Width of the soft start below the threshold.
    knee: f32,
    // The most light that a sample has, after the exposure. 0 is no limit.
    limit: f32,
    // What the result is multiplied by.
    weight: f32,
}

// Factor for the light from the automatic exposure (x)
@group(0) @binding(3) var<uniform> exposure: vec4<f32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// Full-screen triangle vertex shader
// Generates a full-screen triangle without vertex buffer
@vertex
fn vs_fullscreen(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // Generate full-screen triangle vertices
    // Vertex 0: (-1, -1) -> uv (0, 1)
    // Vertex 1: (3, -1)  -> uv (2, 1)
    // Vertex 2: (-1, 3)  -> uv (0, -1)
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);

    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);

    return out;
}

// Luminance calculation for brightness threshold
fn luminance(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Soft threshold function, for a threshold above 0
// Creates a smooth transition around the threshold value. The knee softens the threshold and
// is at most as wide as it, so that light below the threshold does not get stronger.
fn soft_threshold(color: vec3<f32>, threshold: f32, knee_wanted: f32) -> vec3<f32> {
    let brightness = max(max(color.r, color.g), color.b);
    let knee = min(knee_wanted, threshold);

    // Hard threshold case (knee = 0)
    if knee < 0.0001 {
        let contribution = max(brightness - threshold, 0.0);
        return color * (contribution / max(brightness, 0.0001));
    }

    // Soft knee calculation
    let soft = brightness - threshold + knee;
    let soft_clamped = clamp(soft, 0.0, 2.0 * knee);
    let soft_contribution = soft_clamped * soft_clamped / (4.0 * knee);

    // Final contribution is the max of soft and hard threshold
    let contribution = max(soft_contribution, brightness - threshold);
    let contribution_normalized = contribution / max(brightness, 0.0001);

    return color * max(contribution_normalized, 0.0);
}

// The light at a place between four pixels, with its colour, up to the limit.
//
// Without a limit, temporal smoothing has worked on the picture. Its alpha is then the brightness
// that a small lamp has more than the picture shows (REQ-RND-103). The levels of bloom have none.
fn light_at(uv: vec2<f32>) -> vec3<f32> {
    let source = textureSample(source_texture, source_sampler, uv);
    let light = source.rgb;
    if params.limit <= 0.0 {
        let seen = max(light.r, max(light.g, light.b));
        return light * (max(seen + source.a, 0.0) / max(seen, 0.000001));
    }
    return light * min(1.0, params.limit / max(luminance(light) * exposure.x, 0.0001));
}

// 13-tap downsampling filter
// High-quality box filter that reduces aliasing artifacts
// Sample pattern:
//   a - b - c
//   - j - k -
//   d - e - f
//   - l - m -
//   g - h - i
fn downsample_13tap(uv: vec2<f32>, texel: vec2<f32>) -> vec3<f32> {
    // Sample offsets
    let a = light_at(uv + texel * vec2<f32>(-2.0, -2.0));
    let b = light_at(uv + texel * vec2<f32>(0.0, -2.0));
    let c = light_at(uv + texel * vec2<f32>(2.0, -2.0));

    let d = light_at(uv + texel * vec2<f32>(-2.0, 0.0));
    let e = light_at(uv);
    let f = light_at(uv + texel * vec2<f32>(2.0, 0.0));

    let g = light_at(uv + texel * vec2<f32>(-2.0, 2.0));
    let h = light_at(uv + texel * vec2<f32>(0.0, 2.0));
    let i = light_at(uv + texel * vec2<f32>(2.0, 2.0));

    let j = light_at(uv + texel * vec2<f32>(-1.0, -1.0));
    let k = light_at(uv + texel * vec2<f32>(1.0, -1.0));
    let l = light_at(uv + texel * vec2<f32>(-1.0, 1.0));
    let m = light_at(uv + texel * vec2<f32>(1.0, 1.0));

    // Apply weighted average
    // Center (e) 0.125, corners (a, c, g, i) 0.125, edges (b, d, f, h) 0.25 and
    // inner samples (j, k, l, m) 0.5 together

    var color = e * 0.125;
    color += (a + c + g + i) * 0.03125; // 0.125 / 4
    color += (b + d + f + h) * 0.0625;  // 0.25 / 4
    color += (j + k + l + m) * 0.125;   // 0.5 / 4

    return color;
}

// 9-tap tent filter upsampling
// Creates smooth gradients when upscaling
// Sample pattern:
//   a - b - c
//   d - e - f
//   g - h - i
fn upsample_9tap(uv: vec2<f32>, texel: vec2<f32>) -> vec3<f32> {
    let a = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-1.0, -1.0)).rgb;
    let b = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(0.0, -1.0)).rgb;
    let c = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(1.0, -1.0)).rgb;

    let d = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-1.0, 0.0)).rgb;
    let e = textureSample(source_texture, source_sampler, uv).rgb;
    let f = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(1.0, 0.0)).rgb;

    let g = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-1.0, 1.0)).rgb;
    let h = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(0.0, 1.0)).rgb;
    let i = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(1.0, 1.0)).rgb;

    // Tent filter weights:
    // 1 2 1
    // 2 4 2
    // 1 2 1
    // Normalized by dividing by 16
    var color = e * 4.0;
    color += (b + d + f + h) * 2.0;
    color += (a + c + g + i);
    color *= 1.0 / 16.0;

    return color;
}

// Downsample fragment shader. Only the first pass has a threshold and a limit.
@fragment
fn fs_downsample(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source_texture));
    let light = downsample_13tap(in.uv, texel);
    if params.threshold <= 0.0 {
        return vec4<f32>(light, 0.0);
    }
    // What is too bright depends on the exposure. The result is light as before.
    let glows = soft_threshold(light * exposure.x, params.threshold, params.knee) / exposure.x;
    return vec4<f32>(glows, 0.0);
}

// Upsample fragment shader
@fragment
fn fs_upsample(in: VertexOutput) -> @location(0) vec4<f32> {
    // The strength is applied once, when the glow is mixed into the scene.
    let texel = 1.0 / vec2<f32>(textureDimensions(source_texture));
    return vec4<f32>(upsample_9tap(in.uv, texel) * params.weight, 0.0);
}
