enable wgpu_ray_query;
struct U { size: vec2u, mode: u32, pad: u32 }
@group(0) @binding(0) var acc: acceleration_structure;
@group(0) @binding(1) var<uniform> u: U;
@group(0) @binding(2) var<storage, read_write> o: array<vec4f>;
// mode 0: no candidate is confirmed. 1: all are. 2: those with barycentrics.x > 0.5. 3: the ray forces opaque.
@compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= u.size)) { return; }
  let uv = (vec2f(id.xy)+0.5)/vec2f(u.size)*2.0-1.0;
  let d = normalize(vec3f(uv.x*1.2, -uv.y*0.675, 1.0));
  var q: ray_query;
  let flags = select(0u, 1u, u.mode == 3u);
  rayQueryInitialize(&q, acc, RayDesc(flags, 0xffu, 0.001, 1000.0, vec3f(0.0), d));
  var ct = -1.0; var cb = -1.0;
  while (rayQueryProceed(&q)) {
    let c = rayQueryGetCandidateIntersection(&q);
    ct = c.t; cb = c.barycentrics.x;
    if (u.mode == 1u || (u.mode == 2u && c.barycentrics.x > 0.5)) { rayQueryConfirmIntersection(&q); }
  }
  let i = rayQueryGetCommittedIntersection(&q);
  o[id.y*u.size.x+id.x] = vec4f(select(1.0, 0.0, i.kind == RAY_QUERY_INTERSECTION_NONE), i.t, ct, cb);
}
