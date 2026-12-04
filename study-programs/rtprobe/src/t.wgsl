enable wgpu_ray_query;
struct U { eye: vec4f, right: vec4f, up: vec4f, fwd: vec4f, sun: vec4f, size: vec2u, frame: u32, pad: u32 }
@group(0) @binding(0) var acc: acceleration_structure;
@group(0) @binding(1) var<uniform> u: U;
@group(0) @binding(2) var<storage, read> pos: array<f32>;
@group(0) @binding(3) var<storage, read_write> g: array<vec4f>;   // 2 per pixel: position+hit, normal
@group(0) @binding(4) var<storage, read_write> o: array<vec4f>;   // per pixel: result
fn p3(i: u32) -> vec3f { return vec3f(pos[i*3u], pos[i*3u+1u], pos[i*3u+2u]); }
fn pcg(v: u32) -> u32 { let s = v*747796405u+2891336453u; let w = ((s >> ((s>>28u)+4u)) ^ s)*277803737u; return (w>>22u)^w; }
struct H { t: f32, n: vec3f, tri: u32 }
fn closest(org: vec3f, dir: vec3f, tmin: f32) -> H {
  var q: ray_query;
  rayQueryInitialize(&q, acc, RayDesc(0x1u, 0xffu, tmin, 1000.0, org, dir));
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
  rayQueryInitialize(&q, acc, RayDesc(0x5u, 0xffu, 0.001, tmax, org, dir));
  while (rayQueryProceed(&q)) {}
  return select(0.0, 1.0, rayQueryGetCommittedIntersection(&q).kind == RAY_QUERY_INTERSECTION_NONE);
}
fn cosdir(n: vec3f, seed: u32) -> vec3f {
  let a = pcg(seed); let b = pcg(a);
  let z = 1.0 - 2.0*f32(a)/4294967296.0; let ph = 6.2831853*f32(b)/4294967296.0;
  let r = sqrt(max(0.0, 1.0-z*z));
  return normalize(n*1.0001 + vec3f(r*cos(ph), r*sin(ph), z));
}
@compute @workgroup_size(8,8) fn primary(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x;
  let uv = (vec2f(id.xy)+0.5)/vec2f(u.size)*2.0-1.0;
  let d = normalize(u.fwd.xyz + uv.x*u.right.xyz - uv.y*u.up.xyz);
  let h = closest(u.eye.xyz, d, 0.001);
  g[i*2u] = vec4f(u.eye.xyz + d*h.t + h.n*0.002, h.t);
  g[i*2u+1u] = vec4f(h.n, 0.0);
  o[i] = vec4f(h.n*0.5+0.5, h.t);
}
@compute @workgroup_size(8,8) fn shadow(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let p = g[i*2u]; let n = g[i*2u+1u].xyz;
  if (p.w < 0.0) { return; }
  o[i] = vec4f(vec3f(visible(p.xyz, -u.sun.xyz, 1000.0)*max(dot(n,-u.sun.xyz),0.0)), p.w);
}
@compute @workgroup_size(8,8) fn bounce(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let p = g[i*2u]; let n = g[i*2u+1u].xyz;
  if (p.w < 0.0) { return; }
  let h = closest(p.xyz, cosdir(n, i*9781u+u.frame*6271u), 0.001);
  o[i] = vec4f(h.n*0.5+0.5, h.t);
}
@compute @workgroup_size(8,8) fn bounce_lit(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let p = g[i*2u]; let n = g[i*2u+1u].xyz;
  if (p.w < 0.0) { return; }
  let d = cosdir(n, i*9781u+u.frame*6271u);
  let h = closest(p.xyz, d, 0.001);
  var l = 0.0;
  if (h.t > 0.0) { l = visible(p.xyz + d*h.t + h.n*0.002, -u.sun.xyz, 1000.0)*max(dot(h.n,-u.sun.xyz),0.0); }
  o[i] = vec4f(vec3f(l), h.t);
}
