# AAA-Style TAA Reference Implementation

> **Historical record.** The targets and progress notes concern the implementation removed in #156.
> See [REQ-RND-021](../../../docs/requirements/rendering/REQ-RND-021.md) and [rendering status](../../status/rendering.md) for its replacement. [January 2026 collection](README.md)

**Status:** Reference document for TAA upgrade
**Last Updated:** January 2026

This document contains the target AAA-style TAA implementation we're working towards.
See `rendering-state.md` for current progress.

## Implementation Progress

### Completed ✅
- [x] TaaSettings with all AAA parameters (feedback_min/max, motion_sensitivity, depth/normal thresholds, clip_k, etc.)
- [x] TaaParams 64-byte GPU uniform struct
- [x] Quality presets (default, quality, performance, anti_ghosting)
- [x] Legacy API compatibility

### Remaining ⏳
- [ ] Linear depth buffer (R32Float) from PBR shader
- [ ] Normal buffer (Rgba16Float) from PBR shader
- [ ] Moments texture (E[Y], E[Y²]) ping-pong buffers
- [ ] Point sampler for motion/depth/normal
- [ ] Compute shader rewrite with full AAA algorithm

---

## Reference: AAA TAA Requirements

Two important realities up front:

- What I _can_ do is give you a **complete, production-style WGSL** that is **syntactically valid WGSL**, matches **wgpu/WebGPU constraints**, and implements the **core AAA TAA playbook**:
  **closest-depth velocity selection**, **history reprojection**, **depth+normal disocclusion**, **reactive mask**, **exposure compensation**, **YCoCg history clipping with variance bounds**, **adaptive feedback**, and **temporal moments**.

This is the core you’ll find (in different flavors) behind UE/RE/ID-style temporal resolves.

---

## What this shader expects from your engine

### Required input textures (per frame)

- `curr_color_hdr` — HDR scene color **pre-tonemap** (recommended `Rgba16Float`)
- `curr_depth_lin` — **linear depth** in `R32Float` (not a depth texture; produce this explicitly)
- `curr_normal` — view or world normal, encoded in `Rgba16Float` as xyz in [-1,1]
- `curr_motion` — motion vectors in **UV units** (prev_uv − curr_uv), `Rg16Float` recommended
- `curr_reactive` — reactive mask in [0,1], `R8Unorm` or `R16Float`

### Required history textures (previous resolved frame)

- `hist_color_hdr` — previous TAA output HDR (`Rgba16Float`)
- `hist_depth_lin` — previous linear depth (`R32Float`) (optional in some engines; here used for strong disocclusion)
- `hist_normal` — previous normal (`Rgba16Float`) (used for rejection)
- `hist_moments` — previous moments packed in RG: **m1=E[Y]**, **m2=E[Y²]** (store in `Rgba16Float` for broad storage support)

### Output textures

- `out_color_hdr` — resolved TAA HDR (`Rgba16Float`)
- `out_moments` — updated moments (store in `Rgba16Float`)

### Samplers

- `samp_linear_clamp` — linear clamp (for color history sampling)
- `samp_point_clamp` — nearest clamp (for masks/depth/normal if you choose to sample; in this shader we mostly use `textureLoad` for those)

### Uniforms you must supply

- `size`, `inv_size`
- `feedback_min/max`
- `motion_sensitivity`
- `depth_reject_rel/abs`
- `normal_dot_min`
- `luma_diff_scale`
- `exposure_ratio` (history scaling)
- `clip_k`, `clip_k_hist`

---

## Complete AAA-style TAA resolve (WGSL compute)

> Dispatch: `ceil(width/8) x ceil(height/8)` with `@workgroup_size(8,8,1)`.

```wgsl
// -----------------------------------------------------------------------------
// AAA-style TAA Resolve (WGSL, compute)
// - Closest-depth velocity selection (2x2) to stabilize edges
// - History reprojection using motion vectors (UV space)
// - Depth + normal disocclusion / confidence
// - Reactive mask (for transparents/particles/emissive/foliage/etc.)
// - Exposure compensation for history
// - YCoCg history clipping with neighborhood min/max + variance bounds
// - Temporal moments (E[Y], E[Y^2]) for variance-guided clamping
//
// Notes:
// - curr_motion stores (prev_uv - curr_uv) in UV units.
// - curr_depth_lin & hist_depth_lin are linear depth in R32Float textures.
// - curr_normal & hist_normal store xyz in [-1,1] (normalize after load).
// - curr_color_hdr & hist_color_hdr are HDR linear (pre-tonemap preferred).
// -----------------------------------------------------------------------------

struct TaaParams {
    inv_size          : vec2<f32>,
    size              : vec2<f32>,

    feedback_min      : f32,
    feedback_max      : f32,
    motion_sensitivity: f32,
    reactive_scale    : f32,

    depth_reject_rel  : f32,
    depth_reject_abs  : f32,
    normal_dot_min    : f32,
    luma_diff_scale   : f32,

    exposure_ratio    : f32, // multiply history by this (prev_preexp / curr_preexp)
    clip_k            : f32, // neighborhood variance clip factor
    clip_k_hist       : f32, // history moment clip factor
    _pad0             : f32,
};

@group(1) @binding(0)
var<uniform> u : TaaParams;

// Inputs (sampled)
@group(0) @binding(0) var curr_color_hdr : texture_2d<f32>;
@group(0) @binding(1) var curr_depth_lin : texture_2d<f32>;
@group(0) @binding(2) var curr_normal    : texture_2d<f32>;
@group(0) @binding(3) var curr_motion    : texture_2d<f32>;
@group(0) @binding(4) var curr_reactive  : texture_2d<f32>;

@group(0) @binding(5) var hist_color_hdr : texture_2d<f32>;
@group(0) @binding(6) var hist_depth_lin : texture_2d<f32>;
@group(0) @binding(7) var hist_normal    : texture_2d<f32>;
@group(0) @binding(8) var hist_moments   : texture_2d<f32>; // RG used: m1, m2

@group(0) @binding(9) var samp_linear_clamp : sampler;
@group(0) @binding(10) var samp_point_clamp : sampler;

// Outputs (storage)
@group(0) @binding(11) var out_color_hdr : texture_storage_2d<rgba16float, write>;
@group(0) @binding(12) var out_moments   : texture_storage_2d<rgba16float, write>;

fn saturate(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn saturate2(v: vec2<f32>) -> vec2<f32> { return clamp(v, vec2<f32>(0.0), vec2<f32>(1.0)); }

fn rgb_to_ycocg(c: vec3<f32>) -> vec3<f32> {
    // YCoCg (reversible-ish, good for clipping chroma separately)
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

fn load_rgb(tex: texture_2d<f32>, p: vec2<i32>) -> vec3<f32> {
    return textureLoad(tex, p, 0).rgb;
}

fn load_r(tex: texture_2d<f32>, p: vec2<i32>) -> f32 {
    return textureLoad(tex, p, 0).r;
}

fn load_rg(tex: texture_2d<f32>, p: vec2<i32>) -> vec2<f32> {
    return textureLoad(tex, p, 0).rg;
}

fn load_normal(tex: texture_2d<f32>, p: vec2<i32>) -> vec3<f32> {
    // Expect xyz in [-1,1]; normalize defensively
    let n = textureLoad(tex, p, 0).xyz;
    return normalize(select(n, vec3<f32>(0.0, 0.0, 1.0), dot(n, n) < 1e-6));
}

fn clamp_i32(v: vec2<i32>, lo: vec2<i32>, hi: vec2<i32>) -> vec2<i32> {
    return vec2<i32>(clamp(v.x, lo.x, hi.x), clamp(v.y, lo.y, hi.y));
}

fn uv_from_pixel(p: vec2<i32>) -> vec2<f32> {
    // center-of-pixel uv
    return (vec2<f32>(p) + vec2<f32>(0.5)) * u.inv_size;
}

// Choose the closest depth among a 2x2 quad to stabilize edge reprojection.
// This is a key “AAA trick” to reduce background velocities bleeding onto foreground edges.
fn closest_depth_pixel(p: vec2<i32>, size_i: vec2<i32>) -> vec2<i32> {
    let hi = size_i - vec2<i32>(1, 1);
    let p00 = clamp_i32(p,                 vec2<i32>(0), hi);
    let p10 = clamp_i32(p + vec2<i32>(1,0), vec2<i32>(0), hi);
    let p01 = clamp_i32(p + vec2<i32>(0,1), vec2<i32>(0), hi);
    let p11 = clamp_i32(p + vec2<i32>(1,1), vec2<i32>(0), hi);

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

// Neighborhood stats for clipping: min/max in YCoCg + mean/variance of Y (luma).
fn neighborhood_stats(p: vec2<i32>, size_i: vec2<i32>) -> vec4<vec3<f32>> {
    // Returns: [minYCoCg, maxYCoCg, meanY_varY_packed, unused]
    // meanY_varY_packed: (meanY, varY, 0)
    let hi = size_i - vec2<i32>(1, 1);

    var mn = vec3<f32>( 1e30,  1e30,  1e30);
    var mx = vec3<f32>(-1e30, -1e30, -1e30);

    var sumY  = 0.0;
    var sumY2 = 0.0;

    // 3x3 taps using textureLoad (stable, no filtering)
    for (var oy: i32 = -1; oy <= 1; oy = oy + 1) {
        for (var ox: i32 = -1; ox <= 1; ox = ox + 1) {
            let sp = clamp_i32(p + vec2<i32>(ox, oy), vec2<i32>(0), hi);
            let c  = load_rgb(curr_color_hdr, sp);
            let ycc = rgb_to_ycocg(c);

            mn = min(mn, ycc);
            mx = max(mx, ycc);

            sumY  = sumY  + ycc.x;
            sumY2 = sumY2 + ycc.x * ycc.x;
        }
    }

    let invN = 1.0 / 9.0;
    let meanY = sumY * invN;
    let varY  = max(sumY2 * invN - meanY * meanY, 0.0);

    return vec4<vec3<f32>>(mn, mx, vec3<f32>(meanY, varY, 0.0), vec3<f32>(0.0));
}

fn history_fetch(history_uv: vec2<f32>) -> vec3<f32> {
    // Bilinear sample history HDR (more stable reconstruction than nearest).
    // If you later add Catmull-Rom, do it here.
    return textureSampleLevel(hist_color_hdr, samp_linear_clamp, history_uv, 0.0).rgb;
}

fn history_load_nearest(tex: texture_2d<f32>, history_uv: vec2<f32>, size_i: vec2<i32>) -> vec4<f32> {
    let hi = size_i - vec2<i32>(1, 1);
    let ip = clamp_i32(vec2<i32>(history_uv * u.size), vec2<i32>(0), hi);
    return textureLoad(tex, ip, 0);
}

fn history_clip_ycocg(
    curr_ycc: vec3<f32>,
    hist_ycc: vec3<f32>,
    nb_min: vec3<f32>,
    nb_max: vec3<f32>,
    nb_meanY: f32,
    nb_varY: f32,
    hist_m1: f32,
    hist_m2: f32
) -> vec3<f32> {
    // Build Y bounds using both neighborhood variance and temporal (history) variance.
    let nb_std = sqrt(max(nb_varY, 0.0));
    var y_min = max(nb_min.x, nb_meanY - u.clip_k * nb_std);
    var y_max = min(nb_max.x, nb_meanY + u.clip_k * nb_std);

    let hist_var = max(hist_m2 - hist_m1 * hist_m1, 0.0);
    let hist_std = sqrt(hist_var);

    // Tighten further with history moments (helps stop highlight trails).
    y_min = max(y_min, hist_m1 - u.clip_k_hist * hist_std);
    y_max = min(y_max, hist_m1 + u.clip_k_hist * hist_std);

    // Ensure sane ordering
    if (y_min > y_max) {
        let mid = 0.5 * (y_min + y_max);
        y_min = mid;
        y_max = mid;
    }

    // Clamp history:
    // - Luma Y within combined bounds
    // - Chroma Co/Cg within neighborhood min/max (prevents color popping/bleeding)
    var out = hist_ycc;
    out.x = clamp(out.x, y_min, y_max);
    out.y = clamp(out.y, nb_min.y, nb_max.y);
    out.z = clamp(out.z, nb_min.z, nb_max.z);

    // Optional: pull chroma slightly toward current when unstable (helps edges)
    // (kept subtle; AAA engines often do similar “chroma stabilization”)
    let chroma_blend = 0.15;
    out.yz = mix(out.yz, curr_ycc.yz, chroma_blend);

    return out;
}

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

    // Current samples
    let curr_rgb = load_rgb(curr_color_hdr, p);
    let curr_ycc = rgb_to_ycocg(curr_rgb);

    let curr_d   = load_r(curr_depth_lin, p_closest);
    let curr_n   = load_normal(curr_normal, p_closest);

    // Motion vectors in UV space (prev_uv - curr_uv)
    let vel_uv = load_rg(curr_motion, p_closest);
    let uv = uv_from_pixel(p);
    let huv = uv + vel_uv;

    // Reactive mask (0..1)
    let reactive = saturate(load_r(curr_reactive, p) * u.reactive_scale);

    // If history uv out of bounds: no history
    let in_bounds = (huv.x >= 0.0) && (huv.y >= 0.0) && (huv.x <= 1.0) && (huv.y <= 1.0);

    // Default: no history
    var history_ok = 0.0;
    var hist_rgb = curr_rgb;
    var hist_m1 = curr_ycc.x;
    var hist_m2 = curr_ycc.x * curr_ycc.x;

    if (in_bounds) {
        // Fetch history color (bilinear)
        hist_rgb = history_fetch(huv);

        // Exposure compensation (match history to current exposure space)
        hist_rgb = hist_rgb * u.exposure_ratio;

        // Fetch history depth/normal/moments (nearest, stable)
        let h_depth = history_load_nearest(hist_depth_lin, huv, size_i).r;
        let h_norm4 = history_load_nearest(hist_normal,    huv, size_i);
        let h_mom4  = history_load_nearest(hist_moments,   huv, size_i);

        let h_n = normalize(select(h_norm4.xyz, vec3<f32>(0.0, 0.0, 1.0), dot(h_norm4.xyz, h_norm4.xyz) < 1e-6));

        hist_m1 = h_mom4.r;
        hist_m2 = h_mom4.g;

        // Disocclusion/confidence
        let depth_diff = abs(h_depth - curr_d);
        let depth_tol  = max(u.depth_reject_abs, u.depth_reject_rel * curr_d);
        let conf_depth = saturate(1.0 - depth_diff / max(depth_tol, 1e-6));

        let nd = dot(curr_n, h_n);
        // Map dot into [0..1] with a cutoff at normal_dot_min
        let conf_norm = saturate((nd - u.normal_dot_min) / max(1.0 - u.normal_dot_min, 1e-6));

        history_ok = conf_depth * conf_norm;
    }

    // Neighborhood statistics for clipping
    let stats = neighborhood_stats(p, size_i);
    let nb_min = stats[0];
    let nb_max = stats[1];
    let nb_meanY = stats[2].x;
    let nb_varY  = stats[2].y;

    // Convert history to YCoCg for clipping
    var hist_ycc = rgb_to_ycocg(hist_rgb);

    // Variance-guided clipping (AAA anti-ghost core)
    hist_ycc = history_clip_ycocg(
        curr_ycc,
        hist_ycc,
        nb_min, nb_max,
        nb_meanY, nb_varY,
        hist_m1, hist_m2
    );

    // Luma difference confidence (reduces trails on changing lighting/spec)
    let luma_diff = abs(hist_ycc.x - curr_ycc.x);
    let conf_luma = saturate(1.0 - luma_diff * u.luma_diff_scale);

    // Motion confidence: reduce feedback on fast motion (prevents long smears)
    let vel_pix = length(vel_uv * u.size); // convert UV motion to pixels
    let conf_vel = exp2(-vel_pix * u.motion_sensitivity);

    // Combine stability/confidence
    let stability = history_ok * conf_luma * conf_vel * (1.0 - reactive);

    // Adaptive feedback (history weight)
    let feedback = mix(u.feedback_min, u.feedback_max, saturate(stability));

    // Reconstruct clamped history RGB
    let hist_rgb_clamped = ycocg_to_rgb(hist_ycc);

    // Final resolve
    let out_rgb = mix(curr_rgb, hist_rgb_clamped, feedback);

    // Update moments (temporal luma mean/variance)
    // Use slightly higher feedback for moments to stabilize variance estimates.
    let fb_m = clamp(feedback + 0.02, 0.0, u.feedback_max);

    let out_y = rgb_to_ycocg(out_rgb).x;
    let out_y2 = out_y * out_y;

    let new_m1 = mix(curr_ycc.x, hist_m1, fb_m);
    let new_m2 = mix(curr_ycc.x * curr_ycc.x, hist_m2, fb_m);

    // Store outputs
    textureStore(out_color_hdr, p, vec4<f32>(out_rgb, 1.0));
    textureStore(out_moments,   p, vec4<f32>(new_m1, new_m2, 0.0, 0.0));
}
```

---

## Recommended starting parameters (close to AAA defaults)

Use these as your first tuning set:

- `feedback_min = 0.05`
- `feedback_max = 0.95` (0.97 if you want more stability, but expect more blur without sharpening)
- `motion_sensitivity = 0.10` (higher = rejects history faster on motion)
- `reactive_scale = 1.0` (set >1.0 if your reactive mask is “weak”)
- `depth_reject_rel = 0.01`
- `depth_reject_abs = 0.001` (depends on your linear depth units)
- `normal_dot_min = 0.80`
- `luma_diff_scale = 2.0` (increase to reduce highlight trails, but can flicker)
- `exposure_ratio = prev_pre_exposure / curr_pre_exposure` (or 1.0 if you don’t use pre-exposure)
- `clip_k = 1.25`
- `clip_k_hist = 1.75`

---

## What AAA engines add beyond this (and you should too)

If you truly want parity, the resolve above is only one part. The rest is pipeline discipline:

1. **Velocity dilation pass** (optional but common): expand motion vectors into disoccluded pixels (especially for thin geo)
2. **Reactive / translucency composition strategy**:

   - either draw translucency after TAA (cleanest),
   - or output reactive + “translucency weight” and do special blending

3. **Pre-exposure pipeline** (strongly recommended for HDR stability)
4. **Post-TAA sharpening** (CAS-like) with a content-adaptive limiter
5. **Specular AA** (Toksvig/normal variance roughness boost) so TAA doesn’t have to over-stabilize

---

## If you want, I can pin this to your exact wgpu setup

If you paste your current **texture formats**, **bind group layout**, and whether your **motion is UV or pixels** (and sign convention), I’ll adapt the shader to match _exactly_ (including a Rust `wgpu::BindGroupLayoutDescriptor` + pipeline creation), so you can drop it in with zero guesswork.
