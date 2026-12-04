// The ray code of the engine (probe_trace.wgsl), with the rays of the hardware probe.
const FAR: f32 = 1e20;
const STACK_SIZE: u32 = 32u;
struct Node { min: vec3<f32>, first: u32, max: vec3<f32>, count: u32 }
struct Triangle { corner: vec3<f32>, albedo: u32, edge1: vec3<f32>, _p: u32, edge2: vec3<f32>, _p2: u32, emissive: vec3<f32>, _p3: u32 }
struct U { eye: vec4f, right: vec4f, up: vec4f, fwd: vec4f, sun: vec4f, size: vec2u, frame: u32, pad: u32 }
@group(0) @binding(0) var<storage, read> nodes: array<Node>;
@group(0) @binding(1) var<uniform> u: U;
@group(0) @binding(2) var<storage, read> triangles: array<Triangle>;
@group(0) @binding(3) var<storage, read_write> g: array<vec4f>;
@group(0) @binding(4) var<storage, read_write> o: array<vec4f>;
struct Hit { distance: f32, triangle: u32, is_back: bool }
fn box_distance(node: Node, origin: vec3<f32>, inverse: vec3<f32>, limit: f32) -> f32 {
    let a = (node.min - origin) * inverse; let b = (node.max - origin) * inverse;
    let enter = min(a, b); let leave = max(a, b);
    let near = max(max(enter.x, enter.y), max(enter.z, 0.0));
    let far = min(min(leave.x, leave.y), min(leave.z, limit));
    return select(FAR, near, near <= far);
}
fn trace(origin: vec3<f32>, direction: vec3<f32>, limit: f32, any_hit: bool) -> Hit {
    var hit = Hit(limit, 0u, false);
    var found = false;
    let inverse = 1.0 / select(direction, vec3<f32>(1e-12), abs(direction) < vec3<f32>(1e-12));
    var stack: array<u32, STACK_SIZE>;
    var waiting = 0u;
    var index = 0u;
    loop {
        let node = nodes[index];
        if node.count > 0u {
            for (var i = node.first; i < node.first + node.count; i = i + 1u) {
                let t = triangles[i];
                let p = cross(direction, t.edge2);
                let det = dot(t.edge1, p);
                let s = origin - t.corner;
                let uu = dot(s, p) / det;
                let q = cross(s, t.edge1);
                let v = dot(direction, q) / det;
                let distance = dot(t.edge2, q) / det;
                if abs(det) > 1e-12 && uu >= 0.0 && v >= 0.0 && uu + v <= 1.0 && distance > 0.0 && distance < hit.distance {
                    hit = Hit(distance, i, det < 0.0);
                    found = true;
                    if any_hit { return hit; }
                }
            }
        } else {
            let a = box_distance(nodes[node.first], origin, inverse, hit.distance);
            let b = box_distance(nodes[node.first + 1u], origin, inverse, hit.distance);
            let closer = select(node.first + 1u, node.first, a <= b);
            if max(a, b) < FAR && waiting < STACK_SIZE { stack[waiting] = select(node.first, node.first + 1u, a <= b); waiting += 1u; }
            if min(a, b) < FAR { index = closer; continue; }
        }
        if waiting == 0u { break; }
        waiting -= 1u;
        index = stack[waiting];
    }
    if !found { hit.distance = FAR; }
    return hit;
}
fn pcg(v: u32) -> u32 { let s = v*747796405u+2891336453u; let w = ((s >> ((s>>28u)+4u)) ^ s)*277803737u; return (w>>22u)^w; }
struct H { t: f32, n: vec3f }
fn closest(org: vec3f, dir: vec3f) -> H {
  let h = trace(org, dir, 1000.0, false);
  if (h.distance >= FAR) { return H(-1.0, vec3f(0.0)); }
  let t = triangles[h.triangle];
  var n = normalize(cross(t.edge1, t.edge2));
  if (dot(n, dir) > 0.0) { n = -n; }
  return H(h.distance, n);
}
fn visible(org: vec3f, dir: vec3f) -> f32 { return select(0.0, 1.0, trace(org, dir, 1000.0, true).distance >= FAR); }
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
  let h = closest(u.eye.xyz, d);
  g[i*2u] = vec4f(u.eye.xyz + d*h.t + h.n*0.002, h.t);
  g[i*2u+1u] = vec4f(h.n, 0.0);
  o[i] = vec4f(h.n*0.5+0.5, h.t);
}
@compute @workgroup_size(8,8) fn shadow(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let p = g[i*2u]; let n = g[i*2u+1u].xyz;
  if (p.w < 0.0) { return; }
  o[i] = vec4f(vec3f(visible(p.xyz, -u.sun.xyz)*max(dot(n,-u.sun.xyz),0.0)), p.w);
}
@compute @workgroup_size(8,8) fn bounce(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let p = g[i*2u]; let n = g[i*2u+1u].xyz;
  if (p.w < 0.0) { return; }
  let h = closest(p.xyz, cosdir(n, i*9781u+u.frame*6271u));
  o[i] = vec4f(h.n*0.5+0.5, h.t);
}
@compute @workgroup_size(8,8) fn bounce_lit(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let i = id.y*u.size.x+id.x; let p = g[i*2u]; let n = g[i*2u+1u].xyz;
  if (p.w < 0.0) { return; }
  let d = cosdir(n, i*9781u+u.frame*6271u);
  let h = closest(p.xyz, d);
  var l = 0.0;
  if (h.t > 0.0) { l = visible(p.xyz + d*h.t + h.n*0.002, -u.sun.xyz)*max(dot(h.n,-u.sun.xyz),0.0); }
  o[i] = vec4f(vec3f(l), h.t);
}
