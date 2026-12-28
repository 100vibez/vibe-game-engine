// Screen-Space Reflections - Resolve Pass Shader
//
// Replaces the sky reflection already in the scene colour with what the ray
// hit, weighted by how much the surface reflects. Where no ray hits, the scene
// keeps its sky reflection. Inside the box of a reflection probe, that reflection
// shows what the probe saw (ADR-0095); `reflection_probes.wgsl` is joined after
// this file, after the files that say what a pixel mirrors (`ssr_mirror_f0.wgsl`,
// `ssr_resolve_f0.wgsl`, or those of a frame with a clear coat).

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
    // Which pixel of a block was traced, when there is one ray for several.
    traced_pixel: vec2<u32>,
    _padding_2: vec2<u32>,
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
// The reflection probes, which the surfaces mirrored where they cover the sky, and the depth
// that tells where a pixel is. Without probes, their number is 0.
@group(4) @binding(2) var<uniform> reflection_probes: ReflectionProbes;
@group(4) @binding(3) var reflection_maps: texture_cube_array<f32>;
@group(4) @binding(4) var reflection_sampler: sampler;
@group(4) @binding(5) var scene_depth: texture_depth_2d;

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

/// The light that a ray from `origin` brought back from `hit_uv`: the scene around the hit, as
/// wide as the cone of the surface's lobe is there (#1030). Half of a GGX lobe's light has its
/// half vector within `atan(alpha)` of the normal, so the reflected direction is within twice
/// that angle; the cone's width on the screen grows with the length of the ray there. The
/// size of the copy whose pixels are that wide is read, between two sizes (cone-traced
/// reflections, Uludag 2014). A mirror reads the full size.
fn sample_reflection(hit_uv: vec2<f32>, origin: vec2<f32>, roughness: f32) -> vec3<f32> {
    let alpha = roughness * roughness;
    let travelled = distance(hit_uv * params.screen_size, origin * params.screen_size);
    let width = 2.0 * travelled * tan(2.0 * atan(alpha));
    let last = f32(textureNumLevels(scene_color) - 1u);
    let level = clamp(log2(max(width, 1.0)), 0.0, last);
    return textureSampleLevel(scene_color, scene_sampler, hit_uv, level).rgb;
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

/// The place of a pixel in the world.
fn world_place(uv: vec2<f32>, pixel: vec2<i32>) -> vec3<f32> {
    let depth = textureLoad(scene_depth, pixel, 0);
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let view = params.inv_projection * ndc;
    return (params.inv_view * vec4<f32>(view.xyz / view.w, 1.0)).xyz;
}

/// Returns the view-space direction from the camera through a pixel.
fn view_ray(uv: vec2<f32>) -> vec3<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let near = params.inv_projection * vec4<f32>(ndc, 0.0, 1.0);
    let far = params.inv_projection * vec4<f32>(ndc, 1.0, 1.0);
    return normalize(far.xyz / far.w - near.xyz / near.w);
}

struct Reflection {
    // Light from what the rays hit, times the confidence.
    light: vec3<f32>,
    confidence: f32,
}

/// The rays around a pixel.
struct Rays {
    // The first of the two in each direction between which the pixel is.
    first: vec2<i32>,
    // Pixels for one ray, in each direction.
    block: vec2<i32>,
    confidences: vec4<f32>,
}

fn find_rays(pixel: vec2<i32>) -> Rays {
    let traced_size = vec2<i32>(textureDimensions(ssr_mask));
    var rays: Rays;
    rays.block = vec2<i32>(textureDimensions(gbuffer_normal)) / traced_size;
    if all(rays.block == vec2<i32>(1)) {
        rays.first = pixel;
        rays.confidences = vec4<f32>(textureLoad(ssr_mask, pixel, 0).r, 0.0, 0.0, 0.0);
        return rays;
    }
    // The size of a block is added so that nothing is below zero, where a division rounds
    // towards zero.
    rays.first = (pixel - vec2<i32>(params.traced_pixel) + rays.block) / rays.block - 1;
    let corner = vec2<f32>(rays.first + 1) / vec2<f32>(traced_size);
    let found = textureGather(0, ssr_mask, ssr_sampler, corner);
    // From the order of the function, which begins at the bottom left, to rows from the top.
    rays.confidences = found.wzxy;
    return rays;
}

/// Mixes what the closest rays have hit.
///
/// With one ray for four pixels, a pixel takes the rays around it that left from a surface
/// like its own. The places that they hit are never mixed, only the light from there, since
/// between two objects there is something else.
fn mix_hits(rays: Rays, pixel: vec2<i32>, normal: vec3<f32>, roughness: f32) -> Reflection {
    let last_ray = vec2<i32>(textureDimensions(ssr_mask)) - 1;
    let last_pixel = vec2<i32>(textureDimensions(gbuffer_normal)) - 1;
    let count = select(4, 1, all(rays.block == vec2<i32>(1)));
    var confidences = rays.confidences;
    var result = Reflection(vec3<f32>(0.0), 0.0);
    var weights = 0.0;
    for (var i = 0; i < count; i = i + 1) {
        let ray = clamp(rays.first + vec2<i32>(i & 1, i >> 1u), vec2<i32>(0), last_ray);
        let place = min(ray * rays.block + vec2<i32>(params.traced_pixel), last_pixel);
        let away = abs(vec2<f32>(place - pixel)) / vec2<f32>(rays.block);
        let near = max(1.0 - away, vec2<f32>(0.0));
        let other = mirror_of(
            textureLoad(gbuffer_normal, place, 0),
            textureLoad(gbuffer_roughness, place, 0),
        );
        let other_normal = oct_decode(other.xy);
        let other_roughness = other.z;
        let alike = pow(saturate(dot(normal, other_normal)), 32.0)
            * saturate(1.0 - 10.0 * abs(roughness - other_roughness));
        // Never nothing, for a pixel that no ray around it is like.
        let weight = near.x * near.y * alike + 1e-5;
        weights += weight;
        let confidence = confidences[i] * weight;
        if confidence > 0.0 {
            let hit_uv = textureLoad(ssr_hit_uv, ray, 0).xy;
            let origin = (vec2<f32>(place) + 0.5) * params.inv_screen_size;
            result.light += sample_reflection(hit_uv, origin, roughness) * confidence;
            result.confidence += confidence;
        }
    }
    result.light /= weights;
    result.confidence /= weights;
    return result;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let pixel = vec2<i32>(in.position.xy);
    let scene = textureLoad(scene_color, pixel, 0);

    if params.debug_mode != 0u {
        let hit = textureSampleLevel(ssr_hit_uv, ssr_sampler, uv, 0.0);
        switch params.debug_mode {
            case 1u: {
                return vec4<f32>(textureSampleLevel(ssr_mask, ssr_sampler, uv, 0.0).rrr, 1.0);
            }
            case 2u: { return vec4<f32>(hit.xy, 0.0, 1.0); }
            case 3u: { return vec4<f32>(hit.zzz, 1.0); }
            default: {}
        }
    }

    // Most pixels of most pictures reflect nothing that is on the screen.
    let rays = find_rays(pixel);
    if params.ssr_enabled == 0u || all(rays.confidences == vec4<f32>(0.0)) {
        return vec4<f32>(scene.rgb, 1.0);
    }

    let reflectance = textureLoad(gbuffer_roughness, pixel, 0);
    let mirror = mirror_of(textureLoad(gbuffer_normal, pixel, 0), reflectance);
    let roughness = mirror.z;
    let normal = oct_decode(mirror.xy);
    let reflection = mix_hits(rays, pixel, normal, roughness);
    if reflection.confidence <= 0.001 {
        return vec4<f32>(scene.rgb, 1.0);
    }

    let ray = view_ray(uv);
    let reflected = (params.inv_view * vec4<f32>(reflect(ray, normal), 0.0)).xyz;
    let mip = roughness * params.max_roughness_mip;
    let distant = textureSampleLevel(ibl_prefilter, ibl_sampler, reflected, mip).rgb;
    // What the surface mirrored: the probes around it, and the sky where they leave it open.
    let local = light_from_reflection_probes(world_place(uv, pixel), reflected, roughness);
    let sky_color = local.rgb + distant * (1.0 - local.a);

    let part = reflected_part(reflectance, pixel);
    let brdf = environment_brdf(part.rgb, roughness, saturate(dot(normal, -ray))) * part.a;
    // Only as much of the sky is taken away as was added. Indoors that is little. Its
    // brightness is in the alpha of the scene.
    let brightness = vec3<f32>(0.2126, 0.7152, 0.0722);
    let sky = sky_color * brdf;
    let added = sky * min(scene.a / max(dot(sky, brightness), 1e-5), 1.0);
    let change = reflection.light * brdf - added * reflection.confidence;
    // Not more than the HDR picture can hold.
    return vec4<f32>(clamp(scene.rgb + change, vec3<f32>(0.0), vec3<f32>(65504.0)), 1.0);
}
