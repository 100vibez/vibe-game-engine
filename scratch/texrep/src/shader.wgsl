// Scratch prototype for the #765 study: a full-screen plane with five material maps,
// read plainly (off), with three reads on a triangle grid (A) or with the
// distribution-preserving blend (B).
const HAS_VARIATION: bool = true;
const PI: f32 = 3.14159265;

struct Params {
    view: vec4<f32>,  // x: 0 ortho / 1 perspective, y: pixels per repeat (ortho) or metres per repeat, z,w: size
    cam: vec4<f32>,   // x: height, y: pitch, z: tan(fov/2), w: mip bias
    mode: vec4<f32>,  // x: 0 off / 1 A / 2 B, y: sharpening exponent, z: grid cells per repeat, w: output
    light: vec4<f32>, // xyz: direction to the light, w: emission strength
};

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var lut_samp: sampler;
@group(0) @binding(3) var t_base: texture_2d<f32>;
@group(0) @binding(4) var t_mr: texture_2d<f32>;
@group(0) @binding(5) var t_nrm: texture_2d<f32>;
@group(0) @binding(6) var t_emi: texture_2d<f32>;
@group(0) @binding(7) var t_occ: texture_2d<f32>;
@group(0) @binding(8) var g_base: texture_2d<f32>;
@group(0) @binding(9) var g_mr: texture_2d<f32>;
@group(0) @binding(10) var g_emi: texture_2d<f32>;
@group(0) @binding(11) var g_occ: texture_2d<f32>;
@group(0) @binding(12) var l_base: texture_2d<f32>;
@group(0) @binding(13) var l_mr: texture_2d<f32>;
@group(0) @binding(14) var l_emi: texture_2d<f32>;
@group(0) @binding(15) var l_occ: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

struct Hit { uv: vec2<f32>, view: vec3<f32> };

fn plane_hit(frag: vec2<f32>) -> Hit {
    var h: Hit;
    if P.view.x < 0.5 {
        h.uv = frag / P.view.y;
        h.view = vec3<f32>(0.0, 1.0, 0.0);
        return h;
    }
    let ndc = vec2<f32>(frag.x / P.view.z * 2.0 - 1.0, 1.0 - frag.y / P.view.w * 2.0);
    let t = P.cam.z;
    let d = normalize(vec3<f32>(ndc.x * t * P.view.z / P.view.w, ndc.y * t, -1.0));
    let c = cos(P.cam.y);
    let s = sin(P.cam.y);
    let dir = vec3<f32>(d.x, d.y * c + d.z * s, -d.y * s + d.z * c);
    let dist = P.cam.x / max(-dir.y, 1e-4);
    let hit = dir * dist;
    h.uv = vec2<f32>(hit.x, hit.z) / P.view.y;
    h.view = -dir;
    return h;
}

struct Mat { base: vec3<f32>, rough: f32, metal: f32, n: vec3<f32>, emi: vec3<f32>, occ: f32 };

fn decode_n(s: vec2<f32>) -> vec3<f32> {
    let xy = s * 2.0 - 1.0;
    return vec3<f32>(xy, sqrt(max(1.0 - dot(xy, xy), 0.0)));
}

fn mat_off(uv: vec2<f32>) -> Mat {
    let b = P.cam.w;
    var m: Mat;
    m.base = textureSampleBias(t_base, samp, uv, b).rgb;
    let s = textureSampleBias(t_mr, samp, uv, b);
    m.rough = s.r;
    m.metal = s.g;
    m.n = decode_n(textureSampleBias(t_nrm, samp, uv, b).xy);
    m.emi = textureSampleBias(t_emi, samp, uv, b).rgb;
    m.occ = textureSampleBias(t_occ, samp, uv, b).r;
    return m;
}

struct Tri { w: vec3<f32>, ws: vec3<f32>, o0: vec2<f32>, o1: vec2<f32>, o2: vec2<f32> };

// PCG-style 2D hash of a grid corner to an offset in [0, 1).
fn hash2(p: vec2<i32>) -> vec2<f32> {
    var v = bitcast<vec2<u32>>(p) * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2<u32>(16u));
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2<u32>(16u));
    return vec2<f32>(v) * (1.0 / 4294967296.0);
}

// Triangle grid of Heitz and Neyret (2018): the three corners around uv and their weights.
fn tri_grid(uv: vec2<f32>) -> Tri {
    let p = uv * P.mode.z;
    let sk = vec2<f32>(p.x, -0.57735027 * p.x + 1.15470054 * p.y);
    let base = vec2<i32>(floor(sk));
    let f = fract(sk);
    let z = 1.0 - f.x - f.y;
    var t: Tri;
    if z > 0.0 {
        t.w = vec3<f32>(z, f.y, f.x);
        t.o0 = hash2(base);
        t.o1 = hash2(base + vec2<i32>(0, 1));
        t.o2 = hash2(base + vec2<i32>(1, 0));
    } else {
        t.w = vec3<f32>(-z, 1.0 - f.y, 1.0 - f.x);
        t.o0 = hash2(base + vec2<i32>(1, 1));
        t.o1 = hash2(base + vec2<i32>(1, 0));
        t.o2 = hash2(base + vec2<i32>(0, 1));
    }
    if P.mode.x > 3.5 && P.mode.x < 4.5 {
        // Diagnostic: three reads at the same place, to separate read count from cache misses.
        t.o0 = vec2<f32>(0.0);
        t.o1 = vec2<f32>(0.0);
        t.o2 = vec2<f32>(0.0);
    }
    let q = pow(max(t.w, vec3<f32>(0.0)), vec3<f32>(P.mode.y));
    t.ws = q / (q.x + q.y + q.z);
    if P.mode.x > 4.5 {
        // Diagnostic: drop contributions below 1/64 and renormalise.
        let kept = select(vec3<f32>(0.0), t.ws, t.ws >= vec3<f32>(1.0 / 64.0));
        t.ws = kept / (kept.x + kept.y + kept.z);
    }
    return t;
}

fn sample3(t: texture_2d<f32>, uv: vec2<f32>, tr: Tri, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> {
    return textureSampleGrad(t, samp, uv + tr.o0, gx, gy) * tr.ws.x
        + textureSampleGrad(t, samp, uv + tr.o1, gx, gy) * tr.ws.y
        + textureSampleGrad(t, samp, uv + tr.o2, gx, gy) * tr.ws.z;
}

// Normals are mixed as slopes (xy / z) and made unit length afterwards.
fn normal3(uv: vec2<f32>, tr: Tri, gx: vec2<f32>, gy: vec2<f32>) -> vec3<f32> {
    let n0 = decode_n(textureSampleGrad(t_nrm, samp, uv + tr.o0, gx, gy).xy);
    let n1 = decode_n(textureSampleGrad(t_nrm, samp, uv + tr.o1, gx, gy).xy);
    let n2 = decode_n(textureSampleGrad(t_nrm, samp, uv + tr.o2, gx, gy).xy);
    let s = n0.xy / max(n0.z, 1e-3) * tr.ws.x + n1.xy / max(n1.z, 1e-3) * tr.ws.y
        + n2.xy / max(n2.z, 1e-3) * tr.ws.z;
    return normalize(vec3<f32>(s, 1.0));
}

fn sample3s(t: texture_2d<f32>, uv: vec2<f32>, tr: Tri, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> {
    var acc = vec4<f32>(0.0);
    if tr.ws.x > 0.0 { acc += textureSampleGrad(t, samp, uv + tr.o0, gx, gy) * tr.ws.x; }
    if tr.ws.y > 0.0 { acc += textureSampleGrad(t, samp, uv + tr.o1, gx, gy) * tr.ws.y; }
    if tr.ws.z > 0.0 { acc += textureSampleGrad(t, samp, uv + tr.o2, gx, gy) * tr.ws.z; }
    return acc;
}

fn slope(t: texture_2d<f32>, uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec2<f32> {
    let n = decode_n(textureSampleGrad(t, samp, uv, gx, gy).xy);
    return n.xy / max(n.z, 1e-3);
}

fn mat_s(uv: vec2<f32>, tr: Tri, gx: vec2<f32>, gy: vec2<f32>) -> Mat {
    var m: Mat;
    m.base = sample3s(t_base, uv, tr, gx, gy).rgb;
    let s = sample3s(t_mr, uv, tr, gx, gy);
    m.rough = s.r;
    m.metal = s.g;
    var sl = vec2<f32>(0.0);
    if tr.ws.x > 0.0 { sl += slope(t_nrm, uv + tr.o0, gx, gy) * tr.ws.x; }
    if tr.ws.y > 0.0 { sl += slope(t_nrm, uv + tr.o1, gx, gy) * tr.ws.y; }
    if tr.ws.z > 0.0 { sl += slope(t_nrm, uv + tr.o2, gx, gy) * tr.ws.z; }
    m.n = normalize(vec3<f32>(sl, 1.0));
    m.emi = sample3s(t_emi, uv, tr, gx, gy).rgb;
    m.occ = sample3s(t_occ, uv, tr, gx, gy).r;
    return m;
}

// Diagnostic: the plain path with explicit derivatives.
fn mat_grad(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> Mat {
    var m: Mat;
    m.base = textureSampleGrad(t_base, samp, uv, gx, gy).rgb;
    let s = textureSampleGrad(t_mr, samp, uv, gx, gy);
    m.rough = s.r;
    m.metal = s.g;
    m.n = decode_n(textureSampleGrad(t_nrm, samp, uv, gx, gy).xy);
    m.emi = textureSampleGrad(t_emi, samp, uv, gx, gy).rgb;
    m.occ = textureSampleGrad(t_occ, samp, uv, gx, gy).r;
    return m;
}

fn mat_a(uv: vec2<f32>, tr: Tri, gx: vec2<f32>, gy: vec2<f32>) -> Mat {
    var m: Mat;
    m.base = sample3(t_base, uv, tr, gx, gy).rgb;
    let s = sample3(t_mr, uv, tr, gx, gy);
    m.rough = s.r;
    m.metal = s.g;
    m.n = normal3(uv, tr, gx, gy);
    m.emi = sample3(t_emi, uv, tr, gx, gy).rgb;
    m.occ = sample3(t_occ, uv, tr, gx, gy).r;
    return m;
}

// Variance-preserving blend of three reads of a Gaussianised map (Heitz and Neyret 2018).
fn gauss3(g: texture_2d<f32>, uv: vec2<f32>, tr: Tri, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> {
    let a = textureSampleGrad(g, samp, uv + tr.o0, gx, gy) - 0.5;
    let b = textureSampleGrad(g, samp, uv + tr.o1, gx, gy) - 0.5;
    let c = textureSampleGrad(g, samp, uv + tr.o2, gx, gy) - 0.5;
    return (a * tr.w.x + b * tr.w.y + c * tr.w.z) * inverseSqrt(dot(tr.w, tr.w)) + 0.5;
}

fn lut1(l: texture_2d<f32>, x: f32, row: f32) -> vec4<f32> {
    return textureSampleLevel(l, lut_samp, vec2<f32>((clamp(x, 0.0, 1.0) * 255.0 + 0.5) / 256.0, row), 0.0);
}

// Row of the inverse table: the mip level the anisotropic sampler is expected to read.
fn lut_row(gx: vec2<f32>, gy: vec2<f32>) -> f32 {
    let dim = vec2<f32>(textureDimensions(g_base, 0));
    let la = length(gx * dim);
    let lb = length(gy * dim);
    let lod = log2(max(min(la, lb), max(la, lb) / 16.0));
    let rows = f32(textureDimensions(l_base, 0).y);
    return (clamp(lod, 0.0, rows - 1.0) + 0.5) / rows;
}

fn mat_b(uv: vec2<f32>, tr: Tri, gx: vec2<f32>, gy: vec2<f32>) -> Mat {
    let row = lut_row(gx, gy);
    var m: Mat;
    let gb = gauss3(g_base, uv, tr, gx, gy);
    m.base = vec3<f32>(lut1(l_base, gb.r, row).r, lut1(l_base, gb.g, row).g, lut1(l_base, gb.b, row).b);
    let gs = gauss3(g_mr, uv, tr, gx, gy);
    m.rough = lut1(l_mr, gs.r, row).r;
    m.metal = lut1(l_mr, gs.g, row).g;
    m.n = normal3(uv, tr, gx, gy);
    let ge = gauss3(g_emi, uv, tr, gx, gy);
    m.emi = vec3<f32>(lut1(l_emi, ge.r, row).r, lut1(l_emi, ge.g, row).g, lut1(l_emi, ge.b, row).b);
    m.occ = lut1(l_occ, gauss3(g_occ, uv, tr, gx, gy).r, row).r;
    return m;
}

fn shade(m: Mat, view: vec3<f32>) -> vec3<f32> {
    let n = normalize(vec3<f32>(m.n.x, m.n.z, m.n.y));
    let l = normalize(P.light.xyz);
    let v = normalize(view);
    let h = normalize(l + v);
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 1e-3);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    let a = max(m.rough * m.rough, 0.002);
    let a2 = a * a;
    let dd = nh * nh * (a2 - 1.0) + 1.0;
    let d = a2 / (PI * dd * dd);
    let k = a * 0.5;
    let vis = 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
    let f0 = mix(vec3<f32>(0.04), m.base, m.metal);
    let f = f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);
    let diffuse = (1.0 - f) * (1.0 - m.metal) * m.base / PI;
    return (diffuse + d * vis * f) * nl * 3.0 + m.base * m.occ * 0.03 + m.emi * P.light.w;
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let h = plane_hit(pos.xy);
    let k = exp2(P.cam.w);
    let gx = dpdx(h.uv) * k;
    let gy = dpdy(h.uv) * k;
    var m: Mat;
    if HAS_VARIATION && P.mode.x > 0.5 {
        let tr = tri_grid(h.uv);
        if P.mode.x > 4.5 {
            m = mat_s(h.uv, tr, gx, gy);
        } else if P.mode.x > 2.5 && P.mode.x < 3.5 {
            m = mat_grad(h.uv, gx, gy);
        } else if P.mode.x > 1.5 && P.mode.x < 2.5 {
            m = mat_b(h.uv, tr, gx, gy);
        } else {
            m = mat_a(h.uv, tr, gx, gy);
        }
    } else {
        m = mat_off(h.uv);
    }
    var c: vec3<f32>;
    if P.mode.w < 0.5 {
        c = shade(m, h.view);
    } else if P.mode.w < 1.5 {
        c = m.emi;
    } else {
        c = m.base;
    }
    return vec4<f32>(c, 1.0);
}
