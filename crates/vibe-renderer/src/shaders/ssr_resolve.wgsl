// Screen-Space Reflections - Resolve Pass Shader
//
// Replaces the sky reflection already in the scene colour with what the ray
// hit, weighted by how much the surface reflects. Where no ray hits, the scene
// keeps its sky reflection.

// ============================================================================
// Uniform Structures
// ============================================================================

struct ResolveParams {
    inv_projection: mat4x4<f32>,
    inv_view: mat4x4<f32>,
    screen_size: vec2<f32>,
    inv_screen_size: vec2<f32>,
    max_roughness_mip: f32,
    ssr_enabled: u32,
    debug_mode: u32,
    _padding: u32,
}

// ============================================================================
// Bindings
// ============================================================================

@group(0) @binding(0) var<uniform> params: ResolveParams;

// SSR results
@group(1) @binding(0) var ssr_hit_uv: texture_2d<f32>;
@group(1) @binding(1) var ssr_mask: texture_2d<f32>;
@group(1) @binding(2) var ssr_sampler: sampler;

// Scene color for reflection sampling
@group(2) @binding(0) var scene_color: texture_2d<f32>;
@group(2) @binding(1) var scene_sampler: sampler;

// GBuffer for roughness and normal
@group(3) @binding(0) var gbuffer_roughness: texture_2d<f32>;
@group(3) @binding(1) var gbuffer_normal: texture_2d<f32>;
@group(3) @binding(2) var gbuffer_sampler: sampler;

// IBL fallback
@group(4) @binding(0) var ibl_prefilter: texture_cube<f32>;
@group(4) @binding(1) var ibl_sampler: sampler;

// ============================================================================
// Vertex Shader (Full-screen quad)
// ============================================================================

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // Full-screen triangle
    let x = f32((vertex_index << 1u) & 2u);
    let y = f32(vertex_index & 2u);

    out.position = vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, 1.0 - y);

    return out;
}

// ============================================================================
// Fragment Shader
// ============================================================================

/// Samples scene color with roughness-based blur.
fn sample_reflection(hit_uv: vec2<f32>, roughness: f32) -> vec3<f32> {
    // For rough surfaces, use a small blur kernel
    if roughness < 0.1 {
        return textureSampleLevel(scene_color, scene_sampler, hit_uv, 0.0).rgb;
    }

    // Simple 3x3 blur weighted by roughness
    let blur_radius = roughness * 2.0 * params.inv_screen_size;
    var color = vec3<f32>(0.0);
    var weight = 0.0;

    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let offset = vec2<f32>(f32(x), f32(y)) * blur_radius;
            let sample_uv = hit_uv + offset;

            // Skip out-of-bounds samples
            if sample_uv.x >= 0.0 && sample_uv.x <= 1.0 &&
               sample_uv.y >= 0.0 && sample_uv.y <= 1.0 {
                let w = 1.0 / (1.0 + f32(abs(x) + abs(y)));
                color = color + textureSampleLevel(scene_color, scene_sampler, sample_uv, 0.0).rgb * w;
                weight = weight + w;
            }
        }
    }

    return color / max(weight, 0.001);
}

/// Returns how much of the reflected light reaches the camera.
///
/// Analytic fit of the BRDF lookup table the opaque pass uses, by Karis.
fn environment_brdf(f0: vec3<f32>, roughness: f32, n_dot_v: f32) -> vec3<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a = min(r.x * r.x, exp2(-9.28 * n_dot_v)) * r.x + r.y;
    let scale_bias = vec2<f32>(-1.04, 1.04) * a + r.zw;
    return f0 * scale_bias.x + scale_bias.y;
}

/// Folds a place on a square back to a direction (octahedral map).
fn oct_decode(place: vec2<f32>) -> vec3<f32> {
    var v = vec3<f32>(place, 1.0 - abs(place.x) - abs(place.y));
    if v.z < 0.0 {
        let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
        v = vec3<f32>((1.0 - abs(v.yx)) * signs, v.z);
    }
    return normalize(v);
}

/// Returns the view-space direction from the camera through a pixel.
fn view_ray(uv: vec2<f32>) -> vec3<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let near = params.inv_projection * vec4<f32>(ndc, 0.0, 1.0);
    let far = params.inv_projection * vec4<f32>(ndc, 1.0, 1.0);
    return normalize(far.xyz / far.w - near.xyz / near.w);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;

    // Base scene color
    let scene = textureSample(scene_color, scene_sampler, uv);
    let scene_color_sample = scene.rgb;

    // Sample SSR results
    let hit_data = textureSample(ssr_hit_uv, ssr_sampler, uv);
    let hit_uv = hit_data.xy;
    let hit_depth = hit_data.z;
    let ssr_confidence = textureSample(ssr_mask, ssr_sampler, uv).r;

    // Sample GBuffer
    let reflectance = textureSample(gbuffer_roughness, gbuffer_sampler, uv);
    let roughness = reflectance.r;
    let f0 = reflectance.gba;
    let dims = textureDimensions(gbuffer_normal);
    let pixel = min(vec2<u32>(uv * vec2<f32>(dims)), dims - vec2<u32>(1u));
    let normal = oct_decode(textureLoad(gbuffer_normal, pixel, 0).xy);

    if params.debug_mode == 1u {
        return vec4<f32>(vec3<f32>(ssr_confidence), 1.0);
    }
    if params.debug_mode == 2u {
        return vec4<f32>(hit_uv, 0.0, 1.0);
    }
    if params.debug_mode == 3u {
        return vec4<f32>(vec3<f32>(hit_depth), 1.0);
    }

    // Early out if SSR is disabled
    if params.ssr_enabled == 0u {
        return vec4<f32>(scene_color_sample, 1.0);
    }

    if ssr_confidence <= 0.001 {
        return vec4<f32>(scene_color_sample, 1.0);
    }

    let ray = view_ray(uv);
    let reflected = (params.inv_view * vec4<f32>(reflect(ray, normal), 0.0)).xyz;
    let mip = roughness * params.max_roughness_mip;
    let sky_color = textureSampleLevel(ibl_prefilter, ibl_sampler, reflected, mip).rgb;
    let hit_color = sample_reflection(hit_uv, roughness);

    let brdf = environment_brdf(f0, roughness, saturate(dot(normal, -ray)));
    // Only as much of the sky is taken away as was added. Indoors that is little. Its
    // brightness is in the alpha of the scene.
    let brightness = vec3<f32>(0.2126, 0.7152, 0.0722);
    let sky = sky_color * brdf;
    let added = sky * min(scene.a / max(dot(sky, brightness), 1e-5), 1.0);
    let change = (hit_color * brdf - added) * ssr_confidence;
    // Not more than the HDR picture can hold.
    return vec4<f32>(clamp(scene_color_sample + change, vec3<f32>(0.0), vec3<f32>(65504.0)), 1.0);
}
