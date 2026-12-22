// The batch entry points use the same functions as inline lighting consumers.
@group(1) @binding(0) var<storage, read> queries: array<Ray>;
@group(1) @binding(1) var<storage, read_write> hits: array<Hit>;

@compute @workgroup_size(64)
fn nearest_batch(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&queries) { return; }
    hits[id.x] = nearest(queries[id.x]);
}

@compute @workgroup_size(64)
fn any_batch(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&queries) { return; }
    hits[id.x] = cast_ray(queries[id.x], true);
}
