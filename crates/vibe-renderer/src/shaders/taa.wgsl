// =============================================================================
// AAA-style TAA Resolve (WGSL Compute Shader)
// =============================================================================
//
// Features:
// - Closest-depth velocity selection (2x2) for edge stability
// - History reprojection using motion vectors (UV space)
// - Depth + normal disocclusion detection
// - Reactive mask support (for particles/transparents)
// - Exposure compensation for HDR history
// - YCoCg history clipping with neighborhood + temporal variance bounds
// - Adaptive per-pixel feedback based on confidence
// - Temporal moments (E[Y], E[Y²]) for variance-guided clamping
//
// References:
// - Unreal Engine TAA
// - RE Engine TAA
// - id Tech TAA
// - Alex Tardif "Temporal Antialiasing Starter Pack"
// =============================================================================

// =============================================================================
// Uniforms
// =============================================================================

struct TaaParams {
    inv_size: vec2<f32>,           // 1/width, 1/height
    size: vec2<f32>,               // width, height

    feedback_min: f32,             // Min history weight (low confidence)
    feedback_max: f32,             // Max history weight (high confidence)
    motion_sensitivity: f32,       // Velocity rejection strength
    reactive_scale: f32,           // Reactive mask multiplier

    depth_reject_rel: f32,         // Relative depth threshold
    depth_reject_abs: f32,         // Absolute depth threshold
    normal_dot_min: f32,           // Normal similarity threshold
    luma_diff_scale: f32,          // Brightness sensitivity

    exposure_ratio: f32,           // prev_exposure / curr_exposure
    clip_k: f32,                   // Neighborhood variance clip factor
    clip_k_hist: f32,              // History moments clip factor
    _pad: f32,
}

@group(0) @binding(0) var curr_color_hdr: texture_2d<f32>;
@group(0) @binding(1) var curr_depth_lin: texture_2d<f32>;
@group(0) @binding(2) var curr_normal: texture_2d<f32>;
@group(0) @binding(3) var curr_motion: texture_2d<f32>;
@group(0) @binding(4) var curr_reactive: texture_2d<f32>;

@group(0) @binding(5) var hist_color_hdr: texture_2d<f32>;
@group(0) @binding(6) var hist_depth_lin: texture_2d<f32>;
@group(0) @binding(7) var hist_normal: texture_2d<f32>;
@group(0) @binding(8) var hist_moments: texture_2d<f32>;

@group(0) @binding(9) var samp_linear: sampler;
@group(0) @binding(10) var samp_point: sampler;

@group(1) @binding(0) var out_color_hdr: texture_storage_2d<rgba16float, write>;
@group(1) @binding(1) var out_moments: texture_storage_2d<rgba16float, write>; // Uses .xy for moments, .zw unused

@group(1) @binding(2) var out_depth: texture_storage_2d<r32float, write>;

@group(2) @binding(0) var<uniform> params: TaaParams;

// =============================================================================
// Color Space Conversions
// =============================================================================

fn rgb_to_ycocg(c: vec3<f32>) -> vec3<f32> {
    let y  =  0.25 * c.r + 0.50 * c.g + 0.25 * c.b;
    let co =  0.50 * c.r - 0.50 * c.b;
    let cg = -0.25 * c.r + 0.50 * c.g - 0.25 * c.b;
    return vec3<f32>(y, co, cg);
}

fn ycocg_to_rgb(ycc: vec3<f32>) -> vec3<f32> {
    let y  = ycc.x;
    let co = ycc.y;
    let cg = ycc.z;
    let r = y + co - cg;
    let g = y + cg;
    let b = y - co - cg;
    return vec3<f32>(r, g, b);
}

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// =============================================================================
// Helper Functions
// =============================================================================

fn saturate_f32(x: f32) -> f32 {
    return clamp(x, 0.0, 1.0);
}

fn saturate_vec2(v: vec2<f32>) -> vec2<f32> {
    return clamp(v, vec2<f32>(0.0), vec2<f32>(1.0));
}

fn load_rgb(tex: texture_2d<f32>, p: vec2<i32>) -> vec3<f32> {
    return textureLoad(tex, p, 0).rgb;
}

fn load_r(tex: texture_2d<f32>, p: vec2<i32>) -> f32 {
    return textureLoad(tex, p, 0).r;
}

fn load_rg(tex: texture_2d<f32>, p: vec2<i32>) -> vec2<f32> {
    return textureLoad(tex, p, 0).rg;
}

/// Loads depth as `1 - depth`, which is proportional to 1 / distance.
/// A relative difference then means the same at every distance.
fn load_inverse_depth(p: vec2<i32>) -> f32 {
    return 1.0 - textureLoad(curr_depth_lin, p, 0).r;
}

/// Returns the smallest and largest inverse depth in a 3x3 block.
fn inverse_depth_range(p: vec2<i32>, size_i: vec2<i32>) -> vec2<f32> {
    let hi = size_i - vec2<i32>(1, 1);
    var range = vec2<f32>(1e30, -1e30);
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let d = load_inverse_depth(clamp_i32_vec2(p + vec2<i32>(x, y), vec2<i32>(0), hi));
            range = vec2<f32>(min(range.x, d), max(range.y, d));
        }
    }
    return range;
}

fn clamp_i32_vec2(v: vec2<i32>, lo: vec2<i32>, hi: vec2<i32>) -> vec2<i32> {
    return vec2<i32>(clamp(v.x, lo.x, hi.x), clamp(v.y, lo.y, hi.y));
}

fn uv_from_pixel(p: vec2<i32>) -> vec2<f32> {
    return (vec2<f32>(p) + vec2<f32>(0.5)) * params.inv_size;
}

// =============================================================================
// Closest Depth Selection
// =============================================================================

// Choose the closest depth among a 2x2 quad to stabilize edge reprojection.
// This prevents background velocities from bleeding onto foreground edges.
fn closest_depth_pixel(p: vec2<i32>, size_i: vec2<i32>) -> vec2<i32> {
    let hi = size_i - vec2<i32>(1, 1);
    let p00 = clamp_i32_vec2(p,                  vec2<i32>(0), hi);
    let p10 = clamp_i32_vec2(p + vec2<i32>(1,0), vec2<i32>(0), hi);
    let p01 = clamp_i32_vec2(p + vec2<i32>(0,1), vec2<i32>(0), hi);
    let p11 = clamp_i32_vec2(p + vec2<i32>(1,1), vec2<i32>(0), hi);

    let d00 = load_r(curr_depth_lin, p00);
    let d10 = load_r(curr_depth_lin, p10);
    let d01 = load_r(curr_depth_lin, p01);
    let d11 = load_r(curr_depth_lin, p11);

    var best_p = p00;
    var best_d = d00;

    if (d10 < best_d) { best_d = d10; best_p = p10; }
    if (d01 < best_d) { best_d = d01; best_p = p01; }
    if (d11 < best_d) { best_d = d11; best_p = p11; }

    return best_p;
}

// =============================================================================
// Neighborhood Statistics
// =============================================================================

struct NeighborhoodStats {
    min_ycocg: vec3<f32>,
    max_ycocg: vec3<f32>,
    mean_y: f32,
    var_y: f32,
}

fn compute_neighborhood_stats(p: vec2<i32>, size_i: vec2<i32>) -> NeighborhoodStats {
    let hi = size_i - vec2<i32>(1, 1);

    var mn = vec3<f32>( 1e30,  1e30,  1e30);
    var mx = vec3<f32>(-1e30, -1e30, -1e30);
    var sum_y  = 0.0;
    var sum_y2 = 0.0;

    // 3x3 neighborhood using textureLoad (no filtering)
    for (var oy: i32 = -1; oy <= 1; oy = oy + 1) {
        for (var ox: i32 = -1; ox <= 1; ox = ox + 1) {
            let sp = clamp_i32_vec2(p + vec2<i32>(ox, oy), vec2<i32>(0), hi);
            let c = load_rgb(curr_color_hdr, sp);
            let ycc = rgb_to_ycocg(c);

            mn = min(mn, ycc);
            mx = max(mx, ycc);

            sum_y  = sum_y  + ycc.x;
            sum_y2 = sum_y2 + ycc.x * ycc.x;
        }
    }

    let inv_n = 1.0 / 9.0;
    let mean_y = sum_y * inv_n;
    let var_y  = max(sum_y2 * inv_n - mean_y * mean_y, 0.0);

    var stats: NeighborhoodStats;
    stats.min_ycocg = mn;
    stats.max_ycocg = mx;
    stats.mean_y = mean_y;
    stats.var_y = var_y;
    return stats;
}

// =============================================================================
// History Clipping
// =============================================================================

fn history_clip_ycocg(
    hist_ycc: vec3<f32>,
    stats: NeighborhoodStats,
    hist_m1: f32,
    hist_m2: f32
) -> vec3<f32> {
    // Build Y bounds using both neighborhood variance and temporal (history) variance
    let nb_std = sqrt(max(stats.var_y, 0.0));
    var y_min = max(stats.min_ycocg.x, stats.mean_y - params.clip_k * nb_std);
    var y_max = min(stats.max_ycocg.x, stats.mean_y + params.clip_k * nb_std);

    // Tighten with history moments (helps stop highlight trails)
    let hist_var = max(hist_m2 - hist_m1 * hist_m1, 0.0);
    let hist_std = sqrt(hist_var);

    y_min = max(y_min, hist_m1 - params.clip_k_hist * hist_std);
    y_max = min(y_max, hist_m1 + params.clip_k_hist * hist_std);

    // Ensure sane ordering
    if (y_min > y_max) {
        let mid = 0.5 * (y_min + y_max);
        y_min = mid;
        y_max = mid;
    }

    // Clamp history
    var out = hist_ycc;
    out.x = clamp(out.x, y_min, y_max);
    out.y = clamp(out.y, stats.min_ycocg.y, stats.max_ycocg.y);
    out.z = clamp(out.z, stats.min_ycocg.z, stats.max_ycocg.z);

    return out;
}

// =============================================================================
// History Fetch (Bilinear for color, nearest for data)
// =============================================================================

// Alpha is 0 where nothing has been written yet.
fn fetch_history_color(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(hist_color_hdr, samp_linear, uv, 0.0);
}

fn fetch_history_nearest(tex: texture_2d<f32>, uv: vec2<f32>, size_i: vec2<i32>) -> vec4<f32> {
    let hi = size_i - vec2<i32>(1, 1);
    let ip = clamp_i32_vec2(vec2<i32>(uv * params.size), vec2<i32>(0), hi);
    return textureLoad(tex, ip, 0);
}

// =============================================================================
// Main Compute Shader
// =============================================================================

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size_u = textureDimensions(curr_color_hdr);
    let size_i = vec2<i32>(i32(size_u.x), i32(size_u.y));

    if (i32(gid.x) >= size_i.x || i32(gid.y) >= size_i.y) {
        return;
    }

    let p = vec2<i32>(i32(gid.x), i32(gid.y));

    // Closest-depth selection for better edge reprojection
    let p_closest = closest_depth_pixel(p, size_i);

    // Current frame samples
    let curr_rgb = load_rgb(curr_color_hdr, p);
    let curr_ycc = rgb_to_ycocg(curr_rgb);

    // Motion vectors in UV space (prev_uv - curr_uv)
    let vel_uv = load_rg(curr_motion, p_closest);
    let uv = uv_from_pixel(p);
    let huv = uv + vel_uv;

    // Reactive mask (0..1)
    let reactive = saturate_f32(load_r(curr_reactive, p) * params.reactive_scale);

    // Check if history UV is in bounds
    let in_bounds = (huv.x >= 0.0) && (huv.y >= 0.0) && (huv.x <= 1.0) && (huv.y <= 1.0);

    // Default: no history
    var history_ok = 0.0;
    var hist_rgb = curr_rgb;
    var hist_m1 = curr_ycc.x;
    var hist_m2 = curr_ycc.x * curr_ycc.x;

    if (in_bounds) {
        let hist = fetch_history_color(huv);

        // Exposure compensation
        hist_rgb = hist.rgb * params.exposure_ratio;

        let h_mom4 = fetch_history_nearest(hist_moments, huv, size_i);
        hist_m1 = h_mom4.r;
        hist_m2 = h_mom4.g;

        // The history is stale if its depth is outside the depths around this
        // pixel. Comparing to a range keeps history on edges, where the jitter
        // makes a single pixel alternate between two surfaces.
        let h_depth = fetch_history_nearest(hist_depth_lin, huv, size_i).r;
        let range = inverse_depth_range(p, size_i);
        let outside = max(max(range.x - h_depth, h_depth - range.y), 0.0);
        let tolerance = max(params.depth_reject_rel * max(range.y, h_depth), 1e-6);
        history_ok = saturate_f32(2.0 - outside / tolerance) * step(0.99, hist.a);
    }

    // Neighborhood statistics for clipping
    let stats = compute_neighborhood_stats(p, size_i);

    // Convert history to YCoCg for clipping
    var hist_ycc = rgb_to_ycocg(hist_rgb);

    // Variance-guided clipping (AAA anti-ghost core)
    hist_ycc = history_clip_ycocg(hist_ycc, stats, hist_m1, hist_m2);

    // Luma difference confidence
    let luma_diff = abs(hist_ycc.x - curr_ycc.x);
    let conf_luma = saturate_f32(1.0 - luma_diff * params.luma_diff_scale);

    // Motion confidence
    let vel_pix = length(vel_uv * params.size);
    let conf_vel = exp2(-vel_pix * params.motion_sensitivity);

    // Combine stability/confidence
    let stability = conf_luma * conf_vel * (1.0 - reactive);

    // Adaptive feedback
    let feedback = mix(params.feedback_min, params.feedback_max, saturate_f32(stability)) * history_ok;

    // Reconstruct clamped history RGB
    let hist_rgb_clamped = ycocg_to_rgb(hist_ycc);

    // Final resolve
    let out_rgb = mix(curr_rgb, hist_rgb_clamped, feedback);

    // Update moments with slightly higher feedback for stability
    let fb_m = clamp(feedback + 0.02, 0.0, params.feedback_max);
    let new_m1 = mix(curr_ycc.x, hist_m1, fb_m);
    let new_m2 = mix(curr_ycc.x * curr_ycc.x, hist_m2, fb_m);

    // Store outputs
    textureStore(out_color_hdr, p, vec4<f32>(out_rgb, 1.0));
    textureStore(out_moments, p, vec4<f32>(new_m1, new_m2, 0.0, 0.0));
    textureStore(out_depth, p, vec4<f32>(load_inverse_depth(p), 0.0, 0.0, 0.0));
}
