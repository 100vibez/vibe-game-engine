// Bloom post-processing shader
//
// Implements a high-quality bloom effect using:
// - 13-tap downsampling with Karis average (anti-firefly)
// - 9-tap tent filter upsampling
// - No threshold by default; a soft threshold with a knee when one is set
//
// After Jimenez (2014), SIGGRAPH course Advances in Real-Time Rendering in Games

// Bind group 0: Source texture and parameters
@group(0) @binding(0) var source_texture: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> params: BloomParams;

struct BloomParams {
    // threshold (x), knee (y), texel_size_x (z), texel_size_y (w)
    threshold_knee_texel: vec4<f32>,
    // intensity (x), mip_level (y), is_first_downsample (z), padding (w)
    intensity_mip_first: vec4<f32>,
}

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

// Soft threshold function
// Creates a smooth transition around the threshold value. A threshold of 0 or less lets all
// light glow, as the published method of a physically based bloom does: the glow is then a
// small part of all light, and only light far brighter than its surroundings shows it. The
// knee softens the threshold and is at most as wide as it, so that light below the threshold
// does not get stronger.
fn soft_threshold(color: vec3<f32>, threshold: f32, knee_wanted: f32) -> vec3<f32> {
    if threshold <= 0.0 {
        return color;
    }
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

// Karis average for anti-firefly
// Reduces contribution from very bright pixels to prevent flickering
fn karis_average(color: vec3<f32>) -> f32 {
    let luma = luminance(color);
    return 1.0 / (1.0 + luma);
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
    let a = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-2.0, -2.0)).rgb;
    let b = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(0.0, -2.0)).rgb;
    let c = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(2.0, -2.0)).rgb;

    let d = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-2.0, 0.0)).rgb;
    let e = textureSample(source_texture, source_sampler, uv).rgb;
    let f = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(2.0, 0.0)).rgb;

    let g = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-2.0, 2.0)).rgb;
    let h = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(0.0, 2.0)).rgb;
    let i = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(2.0, 2.0)).rgb;

    let j = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-1.0, -1.0)).rgb;
    let k = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(1.0, -1.0)).rgb;
    let l = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-1.0, 1.0)).rgb;
    let m = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(1.0, 1.0)).rgb;

    // Apply weighted average
    // 4 corner samples (a, c, g, i) weight = 0.5 * 0.25 = 0.125
    // 4 edge samples (b, d, f, h) weight = 0.5 * 0.5 = 0.25
    // 1 center sample (e) weight = 0.5 * 0.5 = 0.25
    // 4 inner samples (j, k, l, m) weight = 0.5

    var color = e * 0.125;
    color += (a + c + g + i) * 0.03125; // 0.125 / 4
    color += (b + d + f + h) * 0.0625;  // 0.25 / 4
    color += (j + k + l + m) * 0.125;   // 0.5 / 4

    return color;
}

// 13-tap downsampling with Karis average for anti-firefly
// Used in first downsample pass to prevent fireflies from bright emissives
fn downsample_13tap_karis(uv: vec2<f32>, texel: vec2<f32>) -> vec3<f32> {
    // Sample offsets
    let a = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-2.0, -2.0)).rgb;
    let b = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(0.0, -2.0)).rgb;
    let c = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(2.0, -2.0)).rgb;

    let d = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-2.0, 0.0)).rgb;
    let e = textureSample(source_texture, source_sampler, uv).rgb;
    let f = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(2.0, 0.0)).rgb;

    let g = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-2.0, 2.0)).rgb;
    let h = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(0.0, 2.0)).rgb;
    let i = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(2.0, 2.0)).rgb;

    let j = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-1.0, -1.0)).rgb;
    let k = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(1.0, -1.0)).rgb;
    let l = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(-1.0, 1.0)).rgb;
    let m = textureSample(source_texture, source_sampler, uv + texel * vec2<f32>(1.0, 1.0)).rgb;

    // Calculate Karis weights for anti-firefly
    let wa = karis_average(a);
    let wb = karis_average(b);
    let wc = karis_average(c);
    let wd = karis_average(d);
    let we = karis_average(e);
    let wf = karis_average(f);
    let wg = karis_average(g);
    let wh = karis_average(h);
    let wi = karis_average(i);
    let wj = karis_average(j);
    let wk = karis_average(k);
    let wl = karis_average(l);
    let wm = karis_average(m);

    // Weighted groups
    // Group 1: corners (a, c, g, i)
    let group1 = (a * wa + c * wc + g * wg + i * wi) / (wa + wc + wg + wi + 0.0001);
    // Group 2: edges (b, d, f, h)
    let group2 = (b * wb + d * wd + f * wf + h * wh) / (wb + wd + wf + wh + 0.0001);
    // Group 3: center (e)
    let group3 = e;
    // Group 4: inner (j, k, l, m)
    let group4 = (j * wj + k * wk + l * wl + m * wm) / (wj + wk + wl + wm + 0.0001);

    // Final weighted average
    var color = group3 * 0.125;
    color += group1 * 0.125;
    color += group2 * 0.25;
    color += group4 * 0.5;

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

// Factor for the light from the automatic exposure (x)
@group(0) @binding(3) var<uniform> exposure: vec4<f32>;

// Downsample fragment shader
@fragment
fn fs_downsample(in: VertexOutput) -> @location(0) vec4<f32> {
    let threshold = params.threshold_knee_texel.x;
    let knee = params.threshold_knee_texel.y;
    let texel = 1.0 / vec2<f32>(textureDimensions(source_texture));
    let is_first = params.intensity_mip_first.z > 0.5;

    var color: vec3<f32>;

    if is_first {
        // First pass: apply threshold and Karis average
        color = downsample_13tap_karis(in.uv, texel);
        // What is too bright depends on the exposure. The result is light as before.
        color = soft_threshold(color * exposure.x, threshold, knee) / exposure.x;
    } else {
        // Subsequent passes: just downsample
        color = downsample_13tap(in.uv, texel);
    }

    return vec4<f32>(color, 1.0);
}

// Upsample fragment shader
@fragment
fn fs_upsample(in: VertexOutput) -> @location(0) vec4<f32> {
    // Intensity is applied once, when the result is added to the scene.
    let texel = 1.0 / vec2<f32>(textureDimensions(source_texture));
    let color = upsample_9tap(in.uv, texel);

    return vec4<f32>(color, 1.0);
}
