// Shared software BVH traversal, used by the existing probes and the exact rays.
// The consumer supplies nodes, triangles and bvh_accept (the candidate policy).
const FAR: f32 = 1e20;
const STACK_SIZE: u32 = 32u;

struct Node {
    min: vec3<f32>,
    first: u32,
    max: vec3<f32>,
    count: u32,
}

struct Triangle {
    corner: vec3<f32>,
    albedo: u32,
    edge1: vec3<f32>,
    instance: u32,
    edge2: vec3<f32>,
    primitive: u32,
    emissive: vec3<f32>,
    glow: u32,
}

struct BvhHit {
    distance: f32,
    triangle: u32,
    is_back: bool,
    barycentrics: vec2f,
}

/// Distance to a box, or FAR if the ray misses it.
fn box_distance(node: Node, origin: vec3<f32>, inverse: vec3<f32>, limit: f32) -> f32 {
    let a = (node.min - origin) * inverse;
    let b = (node.max - origin) * inverse;
    let enter = min(a, b);
    let leave = max(a, b);
    let near = max(max(enter.x, enter.y), max(enter.z, 0.0));
    let far = min(min(leave.x, leave.y), min(leave.z, limit));
    return select(FAR, near, near <= far);
}

/// What a ray hits first. With `any_hit`, it stops at the first triangle that it finds.
///
/// Probes keep their original interval: a probe lying on a face sees it (ADR-0107).
/// Exact surface queries exclude both interval endpoints.
fn walk_bvh(origin: vec3<f32>, direction: vec3<f32>, minimum: f32, limit: f32, mask: u32, any_hit: bool, surface_query: bool) -> BvhHit {
    return walk_bvh_from(0u, origin, direction, minimum, limit, mask, any_hit, surface_query);
}

/// The same in one of several trees that share the buffers: `root` is its first box.
fn walk_bvh_from(root: u32, origin: vec3<f32>, direction: vec3<f32>, minimum: f32, limit: f32, mask: u32, any_hit: bool, surface_query: bool) -> BvhHit {
    var hit = BvhHit(limit, 0u, false, vec2f(0.0));
    if nodes[root].first == 0xffffffffu {
        hit.distance = FAR;
        return hit;
    }
    var found = false;
    let inverse = 1.0 / select(direction, vec3<f32>(1e-12), abs(direction) < vec3<f32>(1e-12));
    var stack: array<u32, STACK_SIZE>;
    var waiting = 0u;
    var index = root;
    loop {
        let node = nodes[index];
        if node.count > 0u {
            for (var i = node.first; i < node.first + node.count; i = i + 1u) {
                // Möller and Trumbore 1997
                let t = triangles[i];
                let p = cross(direction, t.edge2);
                let det = dot(t.edge1, p);
                let s = origin - t.corner;
                let u = dot(s, p) / det;
                let q = cross(s, t.edge1);
                let v = dot(direction, q) / det;
                let distance = dot(t.edge2, q) / det;
                if abs(det) > 1e-12 && u >= 0.0 && v >= 0.0 && u + v <= 1.0
                    && select(distance >= minimum, distance > minimum, surface_query) && distance < hit.distance
                    && bvh_accept(i, vec2f(u, v), mask) {
                    hit = BvhHit(distance, i, det < 0.0, vec2f(u, v));
                    found = true;
                    if any_hit {
                        return hit;
                    }
                }
            }
        } else {
            // The closer box first, so that the other one is often not needed.
            let a = box_distance(nodes[node.first], origin, inverse, hit.distance);
            let b = box_distance(nodes[node.first + 1u], origin, inverse, hit.distance);
            let closer = select(node.first + 1u, node.first, a <= b);
            if max(a, b) < FAR && waiting < STACK_SIZE {
                stack[waiting] = select(node.first, node.first + 1u, a <= b);
                waiting += 1u;
            }
            if min(a, b) < FAR {
                index = closer;
                continue;
            }
        }
        if waiting == 0u {
            break;
        }
        waiting -= 1u;
        index = stack[waiting];
    }
    if !found {
        hit.distance = FAR;
    }
    return hit;
}
