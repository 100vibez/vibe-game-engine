enable wgpu_ray_query;
// Study program. Not engine code.
struct U {
  eye: vec4f, right: vec4f, up: vec4f, fwd: vec4f,
  peye: vec4f, pright: vec4f, pup: vec4f, pfwd: vec4f,
  sun: vec4f,            // direction of the light, w: irradiance
  sky: vec4f,            // radiance of the sky
  grid0: vec4f,          // first probe, w: spacing
  gridn: vec4u,          // probes along each axis, w: all
  size: vec2u, fsize: vec2u,
  frame: u32, spp: u32, bounces: u32, flag: u32,
  alpha: f32, radius: f32, step: u32, round: u32,
  jmode: u32, spatial: u32, src: u32, part: u32,
}
const PI = 3.14159265;
const PRAYS = 128u;
@group(0) @binding(0) var acc: acceleration_structure;
@group(0) @binding(1) var<uniform> u: U;
@group(0) @binding(2) var<storage, read> pos: array<f32>;
@group(0) @binding(3) var<storage, read> alb: array<u32>;
@group(0) @binding(4) var<storage, read_write> gc: array<vec4f>;
@group(0) @binding(5) var<storage, read_write> gp: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> noisy: array<vec4f>;
@group(0) @binding(7) var<storage, read_write> hc: array<vec4f>;
@group(0) @binding(8) var<storage, read_write> hp: array<vec4f>;
@group(0) @binding(9) var<storage, read_write> fa: array<vec4f>;
@group(0) @binding(10) var<storage, read_write> fb: array<vec4f>;
@group(0) @binding(11) var<storage, read_write> accb: array<vec4f>;
@group(0) @binding(12) var<storage, read_write> rc: array<vec4f>;
@group(0) @binding(13) var<storage, read_write> rp: array<vec4f>;
@group(0) @binding(14) var<storage, read_write> psh: array<vec4f>;   // 9 per probe
@group(0) @binding(15) var<storage, read_write> pdep: array<vec4f>;  // 256 per probe
@group(0) @binding(16) var<storage, read_write> gf: array<vec4f>;
@group(0) @binding(17) var<storage, read_write> fin: array<vec4f>;
@group(0) @binding(18) var<storage, read_write> prays: array<vec4f>; // 2 per ray
@group(0) @binding(19) var<storage, read_write> sph: array<vec4f>;   // screen probes: [place, distance] [normal, -]
@group(0) @binding(20) var<storage, read_write> spr: array<vec4f>;   // 2 for each of the 64 rays of a screen probe
@group(0) @binding(21) var<storage, read_write> spf: array<vec4f>;   // 64 per screen probe: the light of the frame before
@group(0) @binding(22) var<storage, read_write> spsh: array<vec4f>;  // 9 per screen probe
@group(0) @binding(23) var<storage, read_write> spsg: array<vec4f>;  // the same, filtered

fn p3(i: u32) -> vec3f { return vec3f(pos[i*3u], pos[i*3u+1u], pos[i*3u+2u]); }
fn pcg(v: u32) -> u32 { let s = v*747796405u+2891336453u; let w = ((s >> ((s>>28u)+4u)) ^ s)*277803737u; return (w>>22u)^w; }
fn rnd(seed: ptr<function, u32>) -> f32 { *seed = pcg(*seed); return f32(*seed)/4294967296.0; }
fn lum(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
fn unpack(a: u32) -> vec3f { return vec3f(f32(a & 255u), f32((a >> 8u) & 255u), f32((a >> 16u) & 255u))/255.0; }
struct H { t: f32, n: vec3f, tri: u32 }
fn closest(org: vec3f, dir: vec3f) -> H {
  var q: ray_query;
  rayQueryInitialize(&q, acc, RayDesc(0x1u, 0xffu, 0.0005, 1000.0, org, dir));
  while (rayQueryProceed(&q)) {}
  let i = rayQueryGetCommittedIntersection(&q);
  if (i.kind == RAY_QUERY_INTERSECTION_NONE) { return H(-1.0, vec3f(0.0), 0u); }
  let tri = i.instance_custom_data + i.primitive_index;
  let a = p3(tri*3u); let b = p3(tri*3u+1u); let c = p3(tri*3u+2u);
  var n = normalize(cross(b-a, c-a));
  if (dot(n, dir) > 0.0) { n = -n; }
  return H(i.t, n, tri);
}
fn visible(org: vec3f, dir: vec3f, tmax: f32) -> f32 {
  var q: ray_query;
  rayQueryInitialize(&q, acc, RayDesc(0x5u, 0xffu, 0.0005, tmax, org, dir));
  while (rayQueryProceed(&q)) {}
  return select(0.0, 1.0, rayQueryGetCommittedIntersection(&q).kind == RAY_QUERY_INTERSECTION_NONE);
}
fn sphere(seed: ptr<function, u32>) -> vec3f {
  let z = 1.0 - 2.0*rnd(seed); let ph = 2.0*PI*rnd(seed); let r = sqrt(max(0.0, 1.0-z*z));
  return vec3f(r*cos(ph), r*sin(ph), z);
}
fn cosdir(n: vec3f, seed: ptr<function, u32>) -> vec3f { return normalize(n*1.0001 + sphere(seed)); }
fn sunlight(p: vec3f, n: vec3f) -> f32 {
  let c = dot(n, -u.sun.xyz);
  if (c <= 0.0) { return 0.0; }
  return u.sun.w*c*visible(p, -u.sun.xyz, 1000.0);
}
// Probes in a grid (Majercik 2019), measured until they are exact.
fn probe_pos(i: u32) -> vec3f {
  let n = u.gridn.xyz; let c = vec3u(i % n.x, (i/n.x) % n.y, i/(n.x*n.y));
  return u.grid0.xyz + vec3f(c)*u.grid0.w;
}
fn oct(d: vec3f) -> vec2f {
  let a = d/(abs(d.x)+abs(d.y)+abs(d.z));
  var o = a.xy;
  if (a.z < 0.0) { o = (1.0 - abs(a.yx))*select(vec2f(-1.0), vec2f(1.0), a.xy >= vec2f(0.0)); }
  return o*0.5+0.5;
}
fn unoct(e: vec2f) -> vec3f {
  let f = e*2.0-1.0; var d = vec3f(f, 1.0 - abs(f.x) - abs(f.y));
  let t = max(-d.z, 0.0);
  d.x += select(t, -t, d.x >= 0.0); d.y += select(t, -t, d.y >= 0.0);
  return normalize(d);
}
fn sh(d: vec3f) -> array<f32, 9> {
  return array<f32, 9>(0.282095, 0.488603*d.y, 0.488603*d.z, 0.488603*d.x, 1.092548*d.x*d.y, 1.092548*d.y*d.z,
    0.315392*(3.0*d.z*d.z - 1.0), 1.092548*d.x*d.z, 0.546274*(d.x*d.x - d.y*d.y));
}
fn depth_at(pi: u32, d: vec2f) -> vec2f {
  let x = clamp(d*16.0 - 0.5, vec2f(0.0), vec2f(15.0)); let f = floor(x); let fr = x - f;
  let x0 = u32(f.x); let y0 = u32(f.y); let x1 = min(x0+1u, 15u); let y1 = min(y0+1u, 15u);
  let b = pi*256u;
  return mix(mix(pdep[b+y0*16u+x0].xy, pdep[b+y0*16u+x1].xy, fr.x), mix(pdep[b+y1*16u+x0].xy, pdep[b+y1*16u+x1].xy, fr.x), fr.y);
}
// The irradiance that the grid of probes gives a place.
fn grid_irr(p: vec3f, n: vec3f, wo: vec3f) -> vec3f {
  let sp = u.grid0.w;
  let bp = p + (n*0.2 + wo*0.8)*0.3*sp;
  let rel = (p - u.grid0.xyz)/sp; let base = clamp(vec3i(floor(rel)), vec3i(0), vec3i(u.gridn.xyz) - 2);
  let fr = clamp(rel - vec3f(base), vec3f(0.0), vec3f(1.0));
  let y = sh(n); let al = array<f32, 9>(PI, 2.0943951, 2.0943951, 2.0943951, 0.7853982, 0.7853982, 0.7853982, 0.7853982, 0.7853982);
  var e = vec3f(0.0); var ws = 0.0;
  for (var k = 0; k < 8; k++) {
    let o = vec3i(k & 1, (k >> 1) & 1, k >> 2); let c = vec3u(base + o);
    let pi = c.x + c.y*u.gridn.x + c.z*u.gridn.x*u.gridn.y;
    let pp = u.grid0.xyz + vec3f(c)*sp;
    let tr = mix(1.0 - fr, fr, vec3f(o)); var w = tr.x*tr.y*tr.z;
    let tp = normalize(pp - p);
    let wrap = (dot(tp, n) + 1.0)*0.5; w *= wrap*wrap + 0.2;
    let v = bp - pp; let dist = length(v);
    let mm = depth_at(pi, oct(v/dist));
    if (dist > mm.x) { let va = abs(mm.x*mm.x - mm.y); let ch = va/(va + (dist - mm.x)*(dist - mm.x)); w *= max(ch*ch*ch, 0.0); }
    w = max(w, 1e-6);
    if (w < 0.2) { w *= w*w/0.04; }
    var ir = vec3f(0.0);
    for (var j = 0u; j < 9u; j++) { ir += psh[pi*9u+j].rgb*y[j]*al[j]; }
    e += max(ir, vec3f(0.0))*w; ws += w;
  }
  return e/ws;
}

// Radiance that arrives at `org` from `dir`. t and n describe the first hit.
struct P { l: vec3f, t: f32, n: vec3f }
fn path(org: vec3f, dir: vec3f, seed: ptr<function, u32>) -> P {
  var r = P(vec3f(0.0), -1.0, -dir);
  var thr = vec3f(1.0); var o = org; var d = dir;
  for (var b = 0u; b < max(u.bounces, 1u); b++) {
    let h = closest(o, d);
    if (h.t < 0.0) { r.l += thr*u.sky.rgb; break; }
    let p = o + d*h.t + h.n*0.002;
    if (b == 0u) { r.t = h.t; r.n = h.n; }
    let a = unpack(alb[h.tri]);
    r.l += thr*a/PI*sunlight(p, h.n);
    // No bounces asked: the grid of probes says what arrives there after more of them.
    if (u.bounces == 0u) { r.l += thr*a/PI*grid_irr(p, h.n, -d); break; }
    thr *= a; o = p; d = cosdir(h.n, seed);
  }
  return r;
}
fn seed_of(i: u32, k: u32) -> u32 { return pcg(i ^ pcg(u.frame*7919u + k*104729u + 17u)); }

fn gwrite(id: vec2u, size: vec2u) -> array<vec4f, 2> {
  let uv = (vec2f(id)+0.5)/vec2f(size)*2.0-1.0;
  let d = normalize(u.fwd.xyz + uv.x*u.right.xyz - uv.y*u.up.xyz);
  let h = closest(u.eye.xyz, d);
  if (h.t < 0.0) { return array<vec4f, 2>(vec4f(0.0, 0.0, 0.0, -1.0), vec4f(0.0)); }
  return array<vec4f, 2>(vec4f(u.eye.xyz + d*h.t + h.n*0.002, h.t), vec4f(h.n, bitcast<f32>(alb[h.tri] | 0x40000000u)));
}
fn galb(w: f32) -> vec3f { return unpack(bitcast<u32>(w)); }
@compute @workgroup_size(8,8) fn gbuf(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let g = gwrite(id.xy, u.size);
  gc[i*2u] = g[0]; gc[i*2u+1u] = g[1];
}
@compute @workgroup_size(8,8) fn gbuf_full(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.fsize)) { return; }
  let i = id.y*u.fsize.x+id.x; let g = gwrite(id.xy, u.fsize);
  gf[i*2u] = g[0]; gf[i*2u+1u] = g[1];
}
// Irradiance of a place from `spp` paths.
fn gather(p: vec3f, n: vec3f, i: u32) -> vec4f {
  var e = vec3f(0.0); var dist = 0.0;
  for (var s = 0u; s < u.spp; s++) {
    var seed = seed_of(i, s);
    let r = path(p, cosdir(n, &seed), &seed);
    e += r.l*PI; dist += select(r.t, 100.0, r.t < 0.0);
  }
  return vec4f(e, dist)/f32(u.spp);
}
@compute @workgroup_size(8,8) fn trace(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let p = gc[i*2u];
  if (p.w < 0.0) { noisy[i] = vec4f(0.0); return; }
  noisy[i] = gather(p.xyz, gc[i*2u+1u].xyz, i);
}
@compute @workgroup_size(8,8) fn ref_acc(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.fsize)) { return; }
  let i = id.y*u.fsize.x+id.x; let p = gf[i*2u];
  if (p.w < 0.0) { return; }
  let g = gather(p.xyz, gf[i*2u+1u].xyz, i);
  if (u.flag == 1u) { accb[i] = g; } else { accb[i] += g; }
}

// Where a place was on the screen of the frame before, in pixels.
fn before(p: vec3f) -> vec3f {
  let v = p - u.peye.xyz; let z = dot(v, u.pfwd.xyz);
  let rl = length(u.pright.xyz); let ul = length(u.pup.xyz);
  let x = dot(v, u.pright.xyz)/(rl*rl*z); let y = dot(v, u.pup.xyz)/(ul*ul*z);
  return vec3f((vec2f(x, -y)*0.5+0.5)*vec2f(u.size) - 0.5, z);
}
fn same(p: vec3f, n: vec3f, t: f32, j: u32) -> bool {
  let q = gp[j*2u];
  if (q.w < 0.0) { return false; }
  return dot(n, gp[j*2u+1u].xyz) > 0.9 && abs(dot(q.xyz - p, n)) < 0.01*t + 0.01;
}
@compute @workgroup_size(8,8) fn temporal(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let g = gc[i*2u]; let n = gc[i*2u+1u].xyz;
  if (g.w < 0.0) { hc[i*2u] = vec4f(0.0); hc[i*2u+1u] = vec4f(0.0); fa[i] = vec4f(0.0); return; }
  let c = noisy[i].rgb; let l = lum(c);
  var col = vec3f(0.0); var mom = vec2f(0.0); var len = 0.0; var ws = 0.0;
  let b = before(g.xyz);
  if (b.z > 0.0 && u.frame > 0u) {
    let f = floor(b.xy); let fr = b.xy - f;
    for (var k = 0; k < 4; k++) {
      let o = vec2i(k & 1, k >> 1); let q = vec2i(f) + o;
      if (any(q < vec2i(0)) || any(q >= vec2i(u.size))) { continue; }
      let j = u32(q.y)*u.size.x + u32(q.x);
      if (!same(g.xyz, n, g.w, j)) { continue; }
      let w = select(1.0-fr.x, fr.x, o.x == 1)*select(1.0-fr.y, fr.y, o.y == 1);
      col += hp[j*2u].rgb*w; len += hp[j*2u].w*w; mom += hp[j*2u+1u].xy*w; ws += w;
    }
  }
  var cnt = 1.0;
  if (ws > 0.01) {
    col /= ws; mom /= ws; cnt = len/ws + 1.0;
    let a = max(u.alpha, 1.0/cnt); let am = max(0.2, 1.0/cnt);
    col = mix(col, c, a); mom = mix(mom, vec2f(l, l*l), am);
  } else { col = c; mom = vec2f(l, l*l); }
  var v = max(0.0, mom.y - mom.x*mom.x);
  if (cnt < 4.0) {
    // Too little history: the variance comes from the neighbours (Schied 2017, section 4.2).
    var s = vec2f(0.0); var w = 0.0;
    for (var y = -3; y <= 3; y++) { for (var x = -3; x <= 3; x++) {
      let q = vec2i(id.xy) + vec2i(x, y);
      if (any(q < vec2i(0)) || any(q >= vec2i(u.size))) { continue; }
      let j = u32(q.y)*u.size.x + u32(q.x); let gq = gc[j*2u];
      if (gq.w < 0.0 || dot(n, gc[j*2u+1u].xyz) < 0.9 || abs(dot(gq.xyz - g.xyz, n)) > 0.01*g.w + 0.01) { continue; }
      let lq = lum(noisy[j].rgb); s += vec2f(lq, lq*lq); w += 1.0;
    } }
    s /= max(w, 1.0); v = max(0.0, s.y - s.x*s.x)*4.0/cnt;
  }
  hc[i*2u] = vec4f(col, min(cnt, 255.0)); hc[i*2u+1u] = vec4f(mom, 0.0, 0.0);
  fa[i] = vec4f(col, v);
}
fn frd(i: u32) -> vec4f { if (u.flag == 0u) { return fa[i]; } return fb[i]; }
// One step of the wavelet filter of Schied 2017, section 4.3.
@compute @workgroup_size(8,8) fn atrous(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let g = gc[i*2u]; let n = gc[i*2u+1u].xyz;
  var out = frd(i);
  if (g.w >= 0.0) {
    let k = array<f32, 3>(3.0/8.0, 1.0/4.0, 1.0/16.0);
    var gv = 0.0; var gw = 0.0;
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
      let q = clamp(vec2i(id.xy) + vec2i(x, y), vec2i(0), vec2i(u.size) - 1);
      let w = f32((2 - abs(x))*(2 - abs(y)));
      gv += frd(u32(q.y)*u.size.x + u32(q.x)).a*w; gw += w;
    } }
    let sl = 4.0*sqrt(max(gv/gw, 0.0)) + 1e-5; let lc = lum(out.rgb);
    var s = vec4f(0.0); var ws = 0.0; var ws2 = 0.0;
    for (var y = -2; y <= 2; y++) { for (var x = -2; x <= 2; x++) {
      let q = vec2i(id.xy) + vec2i(x, y)*i32(u.step);
      if (any(q < vec2i(0)) || any(q >= vec2i(u.size))) { continue; }
      let j = u32(q.y)*u.size.x + u32(q.x); let gq = gc[j*2u];
      if (gq.w < 0.0) { continue; }
      let c = frd(j);
      let wn = pow(max(0.0, dot(n, gc[j*2u+1u].xyz)), 128.0);
      let wz = exp(-abs(dot(gq.xyz - g.xyz, n))/(0.005*g.w + 0.005));
      let wl = exp(-abs(lum(c.rgb) - lc)/sl);
      let w = k[abs(x)]*k[abs(y)]*wn*wz*select(wl, 1.0, x == 0 && y == 0);
      s += vec4f(c.rgb*w, c.a*w*w); ws += w;
    } }
    out = vec4f(s.rgb/ws, s.a/(ws*ws));
  }
  if (u.flag == 0u) { fb[i] = out; } else { fa[i] = out; }
  if (u.step == 1u) { hc[i*2u] = vec4f(out.rgb, hc[i*2u].w); }
}

// ReSTIR GI (Ouyang 2021). A reservoir: [sample point, W] [its normal, M] [radiance, far].
fn phat(p: vec3f, n: vec3f, xs: vec3f, lo: vec3f, far: f32) -> f32 {
  let d = select(normalize(xs - p), xs, far > 0.5);
  return lum(lo)*max(dot(n, d), 0.0);
}
@compute @workgroup_size(8,8) fn restir_time(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let g = gc[i*2u]; let n = gc[i*2u+1u].xyz;
  if (g.w < 0.0) { rc[i*3u] = vec4f(0.0); rc[i*3u+1u] = vec4f(0.0); rc[i*3u+2u] = vec4f(0.0); return; }
  var seed = seed_of(i, 0u);
  let d = cosdir(n, &seed); let r = path(g.xyz, d, &seed);
  let far = select(0.0, 1.0, r.t < 0.0);
  var xs = select(g.xyz + d*r.t, d, far > 0.5); var ns = r.n; var lo = r.l; var isfar = far;
  var wsum = PI*lum(r.l); var m = 1.0;
  let b = before(g.xyz); let q = vec2i(round(b.xy));
  if (b.z > 0.0 && u.frame > 0u && all(q >= vec2i(0)) && all(q < vec2i(u.size))) {
    let j = u32(q.y)*u.size.x + u32(q.x);
    if (same(g.xyz, n, g.w, j)) {
      let a = rp[j*3u]; let bb = rp[j*3u+1u]; let c = rp[j*3u+2u];
      let mq = min(bb.w, 30.0);
      let w = phat(g.xyz, n, a.xyz, c.rgb, c.a)*a.w*mq;
      wsum += w; m += mq;
      if (rnd(&seed)*wsum < w) { xs = a.xyz; ns = bb.xyz; lo = c.rgb; isfar = c.a; }
    }
  }
  let ph = phat(g.xyz, n, xs, lo, isfar);
  let bigw = select(0.0, wsum/(m*ph), ph > 0.0);
  rc[i*3u] = vec4f(xs, bigw); rc[i*3u+1u] = vec4f(ns, m); rc[i*3u+2u] = vec4f(lo, isfar);
}
@compute @workgroup_size(8,8) fn restir_space(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let g = gc[i*2u]; let n = gc[i*2u+1u].xyz;
  if (g.w < 0.0) { noisy[i] = vec4f(0.0); return; }
  var seed = seed_of(i, 1u);
  let a0 = rc[i*3u]; let b0 = rc[i*3u+1u]; let c0 = rc[i*3u+2u];
  var xs = a0.xyz; var lo = c0.rgb; var isfar = c0.a; var own = true;
  var wsum = phat(g.xyz, n, xs, lo, isfar)*a0.w*b0.w; var m = b0.w;
  for (var k = 0u; k < u.spatial; k++) {
    let ang = 2.0*PI*rnd(&seed); let rad = u.radius*sqrt(rnd(&seed));
    let q = vec2i(id.xy) + vec2i(vec2f(cos(ang), sin(ang))*rad);
    if (any(q < vec2i(0)) || any(q >= vec2i(u.size))) { continue; }
    let j = u32(q.y)*u.size.x + u32(q.x);
    if (j == i) { continue; }
    let gq = gc[j*2u];
    if (gq.w < 0.0 || dot(n, gc[j*2u+1u].xyz) < 0.906 || abs(gq.w - g.w) > 0.05*g.w) { continue; }
    let a = rc[j*3u]; let bb = rc[j*3u+1u]; let c = rc[j*3u+2u];
    var jac = 1.0;
    if (c.a < 0.5) {
      let vq = gq.xyz - a.xyz; let vr = g.xyz - a.xyz;
      let cq = dot(bb.xyz, normalize(vq)); let cr = dot(bb.xyz, normalize(vr));
      if (cq <= 1e-3 || cr <= 0.0) { continue; }
      jac = (cr/cq)*dot(vq, vq)/dot(vr, vr);
      if (jac > 2.0 || jac < 0.1) { continue; }
    }
    var ph = phat(g.xyz, n, a.xyz, c.rgb, c.a);
    if (u.jmode == 1u) { ph *= jac; } else if (u.jmode == 2u) { ph /= jac; }
    let w = ph*a.w*bb.w;
    wsum += w; m += bb.w;
    if (rnd(&seed)*wsum < w) { xs = a.xyz; lo = c.rgb; isfar = c.a; own = false; }
  }
  if (!own) {
    // The neighbour's sample may be hidden from here.
    let d = select(xs - g.xyz, xs*1000.0, isfar > 0.5); let len = length(d);
    if (visible(g.xyz, d/len, len - 0.01) < 0.5) { xs = a0.xyz; lo = c0.rgb; isfar = c0.a; wsum = phat(g.xyz, n, xs, lo, isfar)*a0.w*b0.w; m = b0.w; }
  }
  let ph = phat(g.xyz, n, xs, lo, isfar);
  let bigw = select(0.0, wsum/(m*ph), ph > 0.0);
  let d = select(normalize(xs - g.xyz), xs, isfar > 0.5);
  noisy[i] = vec4f(lo*max(dot(n, d), 0.0)*bigw, select(length(xs - g.xyz), 100.0, isfar > 0.5));
}

@compute @workgroup_size(64) fn probe_trace(@builtin(global_invocation_id) id: vec3u) {
  let k = id.x; let pi = k/PRAYS;
  if (pi >= u.gridn.w) { return; }
  var seed = pcg(k ^ pcg(u.round*7919u + 3u));
  let d = sphere(&seed); let r = path(probe_pos(pi), d, &seed);
  prays[k*2u] = vec4f(d, select(r.t, 1000.0, r.t < 0.0)); prays[k*2u+1u] = vec4f(r.l, 0.0);
}
@compute @workgroup_size(64) fn probe_light(@builtin(global_invocation_id) id: vec3u) {
  let pi = id.x;
  if (pi >= u.gridn.w) { return; }
  var c: array<vec3f, 9>;
  for (var r = 0u; r < PRAYS; r++) {
    let k = pi*PRAYS + r; let y = sh(prays[k*2u].xyz); let l = prays[k*2u+1u].rgb;
    for (var j = 0; j < 9; j++) { c[j] += l*y[j]; }
  }
  for (var j = 0u; j < 9u; j++) {
    let v = c[j]*4.0*PI/f32(PRAYS);
    psh[pi*9u+j] = vec4f(mix(psh[pi*9u+j].rgb, v, 1.0/f32(u.round + 1u)), 0.0);
  }
}
@compute @workgroup_size(64) fn probe_depth(@builtin(global_invocation_id) id: vec3u) {
  let pi = id.x/256u; let tx = id.x % 256u;
  if (pi >= u.gridn.w) { return; }
  let d = unoct((vec2f(f32(tx % 16u), f32(tx/16u)) + 0.5)/16.0);
  var s = vec2f(0.0); var ws = 0.0;
  let far = u.grid0.w*1.8;
  for (var r = 0u; r < PRAYS; r++) {
    let k = pi*PRAYS + r; let q = prays[k*2u];
    let w = pow(max(0.0, dot(d, q.xyz)), 50.0); let t = min(q.w, far);
    s += vec2f(t, t*t)*w; ws += w;
  }
  if (ws > 1e-4) { pdep[id.x] = vec4f(mix(pdep[id.x].xy, s/ws, 1.0/f32(u.round + 1u)), 0.0, 0.0); }
}
@compute @workgroup_size(8,8) fn probe_shade(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let g = gc[i*2u]; let n = gc[i*2u+1u].xyz;
  if (g.w < 0.0) { fa[i] = vec4f(0.0); return; }
  fa[i] = vec4f(grid_irr(g.xyz, n, normalize(u.eye.xyz - g.xyz)), 0.0);
}

fn src(i: u32) -> vec3f {
  if (u.src == 0u) { return noisy[i].rgb; }
  if (u.src == 1u) { return fa[i].rgb; }
  return fb[i].rgb;
}
// The finished picture: part 0 everything, part 1 the indirect light alone.
@compute @workgroup_size(8,8) fn compose(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.fsize)) { return; }
  let i = id.y*u.fsize.x+id.x; let g = gf[i*2u]; let n = gf[i*2u+1u].xyz;
  if (g.w < 0.0) { fin[i] = vec4f(u.sky.rgb, 0.0); return; }
  var e = vec3f(0.0);
  if (u.src == 3u) { e = accb[i].rgb/f32(u.round); }
  else if (all(u.size == u.fsize)) { e = src(i); }
  else {
    let x = (vec2f(id.xy) + 0.5)*vec2f(u.size)/vec2f(u.fsize) - 0.5; let f = floor(x); let fr = x - f;
    var ws = 0.0; var best = 1e9; var be = vec3f(0.0);
    for (var k = 0; k < 4; k++) {
      let o = vec2i(k & 1, k >> 1); let q = clamp(vec2i(f) + o, vec2i(0), vec2i(u.size) - 1);
      let j = u32(q.y)*u.size.x + u32(q.x); let gq = gc[j*2u];
      if (gq.w < 0.0) { continue; }
      let pd = abs(dot(gq.xyz - g.xyz, n)); let nd = max(dot(n, gc[j*2u+1u].xyz), 0.0);
      let w = select(1.0-fr.x, fr.x, o.x == 1)*select(1.0-fr.y, fr.y, o.y == 1)*pow(nd, 32.0)*exp(-pd/(0.005*g.w + 0.005));
      e += src(j)*w; ws += w;
      let cost = pd + (1.0 - nd);
      if (cost < best) { best = cost; be = src(j); }
    }
    if (ws > 1e-4) { e /= ws; } else { e = be; }
  }
  let a = galb(gf[i*2u+1u].w);
  var c = a*e/PI;
  if (u.part == 0u) { c += a/PI*sunlight(g.xyz, n); }
  fin[i] = vec4f(c, 1.0);
}

// ---------------------------------------------------------------------------------------------
// A denoiser built on a recurrent blur (after Zhdan 2020, written from the slides).
// hc: [colour, frames] [stabilised colour, hit distance].
fn screen(p: vec3f) -> vec3f {
  let v = p - u.eye.xyz; let z = dot(v, u.fwd.xyz);
  let rl = length(u.right.xyz); let ul = length(u.up.xyz);
  let x = dot(v, u.right.xyz)/(rl*rl*z); let y = dot(v, u.up.xyz)/(ul*ul*z);
  return vec3f((vec2f(x, -y)*0.5+0.5)*vec2f(u.size) - 0.5, z);
}
fn footprint(t: f32) -> f32 { return 2.0*length(u.up.xyz)*t/f32(u.size.y); }
@compute @workgroup_size(8,8) fn rtemporal(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let g = gc[i*2u]; let n = gc[i*2u+1u].xyz;
  if (g.w < 0.0) { hc[i*2u] = vec4f(0.0); hc[i*2u+1u] = vec4f(0.0); fa[i] = vec4f(0.0); noisy[i] = vec4f(0.0); return; }
  let c = fb[i];
  var col = vec3f(0.0); var st = vec3f(0.0); var hd = 0.0; var len = 0.0; var ws = 0.0;
  let b = before(g.xyz);
  if (b.z > 0.0 && u.frame > 0u) {
    let f = floor(b.xy); let fr = b.xy - f;
    for (var k = 0; k < 4; k++) {
      let o = vec2i(k & 1, k >> 1); let q = vec2i(f) + o;
      if (any(q < vec2i(0)) || any(q >= vec2i(u.size))) { continue; }
      let j = u32(q.y)*u.size.x + u32(q.x);
      if (!same(g.xyz, n, g.w, j)) { continue; }
      let w = select(1.0-fr.x, fr.x, o.x == 1)*select(1.0-fr.y, fr.y, o.y == 1);
      col += hp[j*2u].rgb*w; len += hp[j*2u].w*w; st += hp[j*2u+1u].rgb*w; hd += hp[j*2u+1u].w*w; ws += w;
    }
  }
  var cnt = 1.0; var out = c; var valid = 0.0;
  if (ws > 0.01) {
    cnt = min(len/ws + 1.0, 1.0/u.alpha);
    out = mix(vec4f(col, hd)/ws, c, 1.0/cnt); st /= ws; valid = 1.0;
  }
  hc[i*2u] = vec4f(out.rgb, cnt); hc[i*2u+1u] = vec4f(0.0, 0.0, 0.0, out.a);
  fa[i] = out; noisy[i] = vec4f(st, valid);
}
// step 0: before the accumulation (noisy to fb). 1: fa to fb. 2: fb to fa, and into the history.
@compute @workgroup_size(8,8) fn rblur(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let g = gc[i*2u]; let n = gc[i*2u+1u].xyz;
  var c = vec4f(0.0);
  if (u.step == 0u) { c = noisy[i]; } else if (u.step == 1u) { c = fa[i]; } else { c = fb[i]; }
  if (g.w >= 0.0) {
    let cnt = select(hc[i*2u].w, 0.0, u.step == 0u);
    var hit = c.a/(c.a + g.w);
    if ((u.round & 128u) != 0u) { hit = 1.0; }
    var px = u.radius*mix(0.25, 1.0, hit);
    if (u.step == 0u) { px *= 0.3; } else { px *= max(1.0/(1.0 + cnt), u.alpha*8.0*f32((u.round >> 4u) & 7u)*0.25); if (u.step == 2u) { px *= 0.5; } }
    px = max(px, 1.5);
    if ((u.round & 1u) != 0u && u.step == 0u) { px = 0.0; }
    if ((u.round & 256u) != 0u) { px = 0.0; }
    let rad = px*footprint(g.w);
    let t1 = normalize(cross(n, select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 1.0, 0.0), abs(n.x) > 0.7))); let t2 = cross(n, t1);
    var seed = seed_of(i, 20u + u.step);
    let rot = 2.0*PI*rnd(&seed);
    let taps = select(8u, 16u, cnt < 4.0 && u.step > 0u);
    var s = c; var ws = 1.0;
    for (var k = 0u; k < taps; k++) {
      let r = sqrt((f32(k) + 0.5)/f32(taps)); let an = f32(k)*2.3999632 + rot;
      let sp = screen(g.xyz + (t1*cos(an) + t2*sin(an))*r*rad);
      let q = vec2i(round(sp.xy));
      if (sp.z <= 0.0 || any(q < vec2i(0)) || any(q >= vec2i(u.size))) { continue; }
      let j = u32(q.y)*u.size.x + u32(q.x); let gq = gc[j*2u];
      if (gq.w < 0.0 || j == i || px == 0.0) { continue; }
      let w = pow(max(0.0, dot(n, gc[j*2u+1u].xyz)), 8.0)*exp(-abs(dot(gq.xyz - g.xyz, n))/(0.005*g.w + 0.005));
      var cq = vec4f(0.0);
      if (u.step == 0u) { cq = noisy[j]; } else if (u.step == 1u) { cq = fa[j]; } else { cq = fb[j]; }
      s += cq*w; ws += w;
    }
    c = s/ws;
  }
  if (u.step == 2u) { fa[i] = c; hc[i*2u] = vec4f(c.rgb, hc[i*2u].w); } else { fb[i] = c; }
}
// The last step: holds the picture still without adding to the history that the blur feeds on.
@compute @workgroup_size(8,8) fn rstab(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let g = gc[i*2u];
  var out = fa[i].rgb;
  if (g.w >= 0.0 && noisy[i].a > 0.5) {
    var m = vec3f(0.0); var m2 = vec3f(0.0); var w = 0.0;
    for (var y = -2; y <= 2; y++) { for (var x = -2; x <= 2; x++) {
      let q = vec2i(id.xy) + vec2i(x, y)*2;
      if (any(q < vec2i(0)) || any(q >= vec2i(u.size))) { continue; }
      let j = u32(q.y)*u.size.x + u32(q.x);
      if (gc[j*2u].w < 0.0) { continue; }
      let v = fa[j].rgb; m += v; m2 += v*v; w += 1.0;
    } }
    m /= w; let sd = sqrt(max(m2/w - m*m, vec3f(0.0))) + 0.05*m;
    let h = clamp(noisy[i].rgb, m - 3.0*sd, m + 3.0*sd);
    let cnt = hc[i*2u].w;
    out = mix(h, out, max(0.1, 1.0/cnt));
  }
  if ((u.round & 2u) != 0u) { out = fa[i].rgb; }
  if ((u.round & 8u) != 0u) { out = vec3f(hc[i*2u].w/32.0); }
  hc[i*2u+1u] = vec4f(out, hc[i*2u+1u].w);
  fb[i] = vec4f(out, 0.0);
}

// ---------------------------------------------------------------------------------------------
// Probes on the screen (after Wright 2021 and 2022, written from the talks). u.spatial: pixels between them.
fn sp_dims() -> vec2u { return (u.fsize + u.spatial - 1u)/u.spatial; }
fn sp_jit() -> vec2u { let h = pcg(u.frame*2654435761u + 11u); return vec2u(h % u.spatial, (h >> 8u) % u.spatial); }
@compute @workgroup_size(64) fn sp_place(@builtin(global_invocation_id) id: vec3u) {
  let d = sp_dims(); let k = id.x;
  if (k >= d.x*d.y) { return; }
  let px = min(vec2u(k % d.x, k/d.x)*u.spatial + sp_jit(), u.fsize - 1u);
  let i = px.y*u.fsize.x + px.x;
  sph[k*2u] = gf[i*2u]; sph[k*2u+1u] = vec4f(gf[i*2u+1u].xyz, 0.0);
}
fn texdir(tx: u32, j: vec2f) -> vec3f { return unoct((vec2f(f32(tx % 8u), f32(tx/8u)) + j)/8.0); }
fn l1(d: vec3f) -> f32 { let a = abs(d.x) + abs(d.y) + abs(d.z); return a*a*a; }
// 64 rays for each probe. They prefer the directions that were bright in the frame before (spf).
// spr: [direction, distance] [radiance, weight].
@compute @workgroup_size(64) fn sp_trace(@builtin(global_invocation_id) id: vec3u) {
  let d = sp_dims(); let k = id.x/64u; let r = id.x % 64u;
  if (k >= d.x*d.y) { return; }
  let h = sph[k*2u]; let n = sph[k*2u+1u].xyz;
  if (h.w < 0.0) { spr[id.x*2u] = vec4f(0.0); spr[id.x*2u+1u] = vec4f(0.0); return; }
  var om: array<f32, 64>; var gd: array<f32, 64>;
  var oall = 0.0; var oin = 0.0; var gsum = 0.0;
  for (var t = 0u; t < 64u; t++) {
    let dir = texdir(t, vec2f(0.5)); let o = l1(dir); let c = dot(dir, n);
    oall += o;
    if (c < -0.2) { om[t] = 0.0; gd[t] = 0.0; continue; }
    om[t] = o; oin += o;
    gd[t] = lum(spf[k*64u + t].rgb)*max(c, 0.05)*o; gsum += gd[t];
  }
  var seed = seed_of(id.x, 5u);
  let guided = select(0.0, 0.7, gsum > 0.0 && (u.round & 4u) == 0u);
  let xi = (f32(r) + rnd(&seed))/64.0;
  var acc = 0.0; var tx = 63u; var p = 0.0;
  for (var t = 0u; t < 64u; t++) {
    let pt = (1.0 - guided)*om[t]/oin + guided*gd[t]/max(gsum, 1e-20);
    if (pt <= 0.0) { continue; }
    acc += pt; tx = t; p = pt;
    if (xi < acc) { break; }
  }
  let dir = texdir(tx, vec2f(rnd(&seed), rnd(&seed)));
  let pr = path(h.xyz, dir, &seed);
  let w = om[tx]*4.0*PI/oall/(64.0*p);
  spr[id.x*2u] = vec4f(dir, select(pr.t, 1000.0, pr.t < 0.0)); spr[id.x*2u+1u] = vec4f(pr.l, w);
}
// The light of a probe as nine numbers for each colour, and what the next frame should prefer.
@compute @workgroup_size(64) fn sp_sh(@builtin(global_invocation_id) id: vec3u) {
  let d = sp_dims(); let k = id.x;
  if (k >= d.x*d.y) { return; }
  var c: array<vec3f, 9>;
  for (var r = 0u; r < 64u; r++) {
    let a = spr[(k*64u + r)*2u]; let b = spr[(k*64u + r)*2u+1u];
    if (b.w <= 0.0) { continue; }
    let y = sh(a.xyz);
    for (var j = 0; j < 9; j++) { c[j] += b.rgb*y[j]*b.w; }
    let e = clamp(vec2u(oct(a.xyz)*8.0), vec2u(0u), vec2u(7u)); let t = k*64u + e.y*8u + e.x;
    spf[t] = vec4f(mix(spf[t].rgb, b.rgb, 0.3), 0.0);
  }
  for (var j = 0u; j < 9u; j++) { spsh[k*9u+j] = vec4f(c[j], 0.0); }
}
// Each probe takes part of the light of its eight neighbours that lie in the same plane.
@compute @workgroup_size(64) fn sp_filter(@builtin(global_invocation_id) id: vec3u) {
  let d = sp_dims(); let k = id.x;
  if (k >= d.x*d.y) { return; }
  let h = sph[k*2u]; let n = sph[k*2u+1u].xyz;
  var s: array<vec3f, 9>; var ws = 0.0;
  let c = vec2i(i32(k % d.x), i32(k/d.x));
  if (h.w >= 0.0) {
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
      let q = c + vec2i(x, y);
      if (any(q < vec2i(0)) || any(q >= vec2i(d))) { continue; }
      let nk = u32(q.y)*d.x + u32(q.x); let hn = sph[nk*2u];
      if (hn.w < 0.0) { continue; }
      let pd = max(abs(dot(hn.xyz - h.xyz, n)), abs(dot(hn.xyz - h.xyz, sph[nk*2u+1u].xyz)));
      var w = exp(-pd/(0.005*h.w + 0.005))*pow(max(dot(n, sph[nk*2u+1u].xyz), 0.0), 8.0);
      if (x == 0 && y == 0) { w = 1.0; }
      for (var j = 0u; j < 9u; j++) { s[j] += spsh[nk*9u+j].rgb*w; }
      ws += w;
    } }
  }
  for (var j = 0u; j < 9u; j++) { spsg[k*9u+j] = vec4f(s[j]/max(ws, 1e-6), 0.0); }
}
fn sp_irr(k: u32, n: vec3f) -> vec3f {
  let y = sh(n); let al = array<f32, 9>(PI, 2.0943951, 2.0943951, 2.0943951, 0.7853982, 0.7853982, 0.7853982, 0.7853982, 0.7853982);
  var ir = vec3f(0.0);
  for (var j = 0u; j < 9u; j++) { ir += spsg[k*9u+j].rgb*y[j]*al[j]; }
  return max(ir, vec3f(0.0));
}
// Each pixel reads the four probes around a place that jumps from frame to frame, and casts short rays.
@compute @workgroup_size(8,8) fn sp_gather(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let g = gc[i*2u]; let n = gc[i*2u+1u].xyz;
  if (g.w < 0.0) { noisy[i] = vec4f(0.0); return; }
  var seed = seed_of(i, 6u); let d = sp_dims(); let sp = f32(u.spatial);
  let jp = vec2f(id.xy) + 0.5 + (vec2f(rnd(&seed), rnd(&seed)) - 0.5)*sp;
  let x = (jp - vec2f(sp_jit()) - 0.5)/sp; let f = floor(x); let fr = x - f;
  var e = vec3f(0.0); var ws = 0.0; var best = 1e9; var bk = 0u;
  for (var k = 0; k < 4; k++) {
    let o = vec2i(k & 1, k >> 1); let q = clamp(vec2i(f) + o, vec2i(0), vec2i(d) - 1);
    let pk = u32(q.y)*d.x + u32(q.x); let hk = sph[pk*2u];
    if (hk.w < 0.0) { continue; }
    let pd = max(abs(dot(hk.xyz - g.xyz, n)), abs(dot(hk.xyz - g.xyz, sph[pk*2u+1u].xyz)));
    let w = select(1.0-fr.x, fr.x, o.x == 1)*select(1.0-fr.y, fr.y, o.y == 1)*exp(-pd/(0.005*g.w + 0.005));
    e += sp_irr(pk, n)*w; ws += w;
    let cost = pd + distance(hk.xyz, g.xyz)*0.1;
    if (cost < best) { best = cost; bk = pk; }
  }
  if (ws > 1e-3) { e /= ws; } else if (best < 1e8) { e = sp_irr(bk, n); }
  var ao = 0.0; let len = sp*footprint(g.w);
  for (var k = 0; k < 4; k++) { ao += visible(g.xyz, cosdir(n, &seed), len)*0.25; }
  noisy[i] = vec4f(e, ao);
}
fn manybounce(ao: f32, alb: vec3f) -> vec3f {
  let a = 2.0404*alb - 0.3324; let b = -4.7951*alb + 0.6417; let c = 2.7552*alb + 0.6903;
  return max(vec3f(ao), ((ao*a + b)*ao + c)*ao);
}
// The filter over time of the probes on the screen: history is dropped by depth and normal only.
@compute @workgroup_size(8,8) fn sp_temporal(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let g = gc[i*2u]; let n = gc[i*2u+1u].xyz;
  if (g.w < 0.0) { hc[i*2u] = vec4f(0.0); hc[i*2u+1u] = vec4f(0.0); fb[i] = vec4f(0.0); return; }
  let c = noisy[i];
  var col = vec4f(0.0); var len = 0.0; var ws = 0.0;
  let b = before(g.xyz);
  if (b.z > 0.0 && u.frame > 0u) {
    let f = floor(b.xy); let fr = b.xy - f;
    for (var k = 0; k < 4; k++) {
      let o = vec2i(k & 1, k >> 1); let q = vec2i(f) + o;
      if (any(q < vec2i(0)) || any(q >= vec2i(u.size))) { continue; }
      let j = u32(q.y)*u.size.x + u32(q.x);
      if (!same(g.xyz, n, g.w, j)) { continue; }
      let w = select(1.0-fr.x, fr.x, o.x == 1)*select(1.0-fr.y, fr.y, o.y == 1);
      col += vec4f(hp[j*2u].rgb, hp[j*2u+1u].x)*w; len += hp[j*2u].w*w; ws += w;
    }
  }
  var cnt = 1.0; var out = c;
  if (ws > 0.01) { cnt = min(len/ws + 1.0, 1.0/u.alpha); out = mix(col/ws, c, 1.0/cnt); }
  hc[i*2u] = vec4f(out.rgb, cnt); hc[i*2u+1u] = vec4f(out.a, 0.0, 0.0, 0.0);
  let occ = select(vec3f(1.0), manybounce(out.a, galb(gc[i*2u+1u].w)), u.flag == 1u);
  fb[i] = vec4f(out.rgb*occ, 0.0);
}
