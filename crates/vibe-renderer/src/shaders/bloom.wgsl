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
    // Pixels around the picture that count, on each side. The levels have none of their own.
    border: f32,
    // Pixels inside the picture over which what is beside it takes over.
    inside: f32,
}

// Factor for the light from the automatic exposure (x)
@group(0) @binding(3) var<uniform> exposure: vec4<f32>;

// The light above white of what glows beside the picture (REQ-RND-106), with the border
@group(0) @binding(4) var beside_texture: texture_2d<f32>;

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
fn light_in_picture(uv: vec2<f32>) -> vec3<f32> {
    // Read by its level, as some places are read only beside the edge.
    let source = textureSampleLevel(source_texture, source_sampler, uv, 0.0);
    let light = source.rgb;
    if params.limit <= 0.0 {
        let seen = max(light.r, max(light.g, light.b));
        return light * (max(seen + source.a, 0.0) / max(seen, 0.000001));
    }
    return limited(light);
}

fn limited(light: vec3<f32>) -> vec3<f32> {
    return light * min(1.0, params.limit / max(luminance(light) * exposure.x, 0.0001));
}

// The light at a place near the edge or beside the picture, in pixels of the picture.
//
// Light above white comes from what was drawn beside the picture. Inside, that takes over from the
// picture little by little, and outside it fades, so that a lamp on its way out loses its glow over
// a distance. Light up to white, that of surfaces, goes on beside the edge as in a mirror there.
fn light_near_edge(place: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let light = light_in_picture((size - abs(size - abs(place))) / size);
    let away = max(-place, place - size);
    // Pixels from the edge, less than 0 inside.
    let far = max(away.x, away.y);
    if far <= -params.inside {
        return light;
    }
    let wide_uv = (place + params.border) / (size + 2.0 * params.border);
    var beside = textureSampleLevel(beside_texture, source_sampler, wide_uv, 0.0).rgb;
    if params.limit > 0.0 {
        beside = limited(beside);
    }
    let of_picture = smoothstep(0.0, 1.0, -far / params.inside);
    let near = smoothstep(0.0, 1.0, 1.0 - max(far, 0.0) / params.border);
    let most = max(light.r, max(light.g, light.b));
    let kept = min(most, 1.0) + of_picture * max(most - 1.0, 0.0);
    return light * (kept / max(most, 0.000001)) + beside * near * (1.0 - of_picture);
}

// The light at a place in pixels of a picture of `size`.
fn light_at(place: vec2<f32>, size: vec2<f32>, near_edge: bool) -> vec3<f32> {
    if near_edge {
        return light_near_edge(place, size);
    }
    return light_in_picture(place / size);
}

// 13-tap downsampling filter
// High-quality box filter that reduces aliasing artifacts
// Sample pattern:
//   a - b - c
//   - j - k -
//   d - e - f
//   - l - m -
//   g - h - i
fn downsample_13tap(place: vec2<f32>, size: vec2<f32>, near_edge: bool) -> vec3<f32> {
    // Sample offsets
    let a = light_at(place + vec2<f32>(-2.0, -2.0), size, near_edge);
    let b = light_at(place + vec2<f32>(0.0, -2.0), size, near_edge);
    let c = light_at(place + vec2<f32>(2.0, -2.0), size, near_edge);

    let d = light_at(place + vec2<f32>(-2.0, 0.0), size, near_edge);
    let e = light_at(place, size, near_edge);
    let f = light_at(place + vec2<f32>(2.0, 0.0), size, near_edge);

    let g = light_at(place + vec2<f32>(-2.0, 2.0), size, near_edge);
    let h = light_at(place + vec2<f32>(0.0, 2.0), size, near_edge);
    let i = light_at(place + vec2<f32>(2.0, 2.0), size, near_edge);

    let j = light_at(place + vec2<f32>(-1.0, -1.0), size, near_edge);
    let k = light_at(place + vec2<f32>(1.0, -1.0), size, near_edge);
    let l = light_at(place + vec2<f32>(-1.0, 1.0), size, near_edge);
    let m = light_at(place + vec2<f32>(1.0, 1.0), size, near_edge);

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
    let size = vec2<f32>(textureDimensions(source_texture));
    let place = in.uv * (size + 2.0 * params.border) - params.border;
    let from_edge = min(place, size - place);
    var light: vec3<f32>;
    // Where all 13 places are far from the edge, only the picture counts, for half the time.
    if params.border <= 0.0 || min(from_edge.x, from_edge.y) > params.inside + 4.0 {
        light = downsample_13tap(place, size, false);
    } else {
        light = downsample_13tap(place, size, true);
    }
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
