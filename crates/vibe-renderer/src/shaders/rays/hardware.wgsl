@group(RAY_SCENE_GROUP) @binding(4) var ray_tlas: acceleration_structure;

// The API leaves triangle intersections exactly at the positive endpoints unspecified.
fn query_ray(ray: Ray, flags: u32) -> Hit {
    var query: ray_query;
    rayQueryInitialize(&query, ray_tlas, RayDesc(flags, ray.mask, ray.minimum, ray.maximum, ray.origin, ray.direction));
    while (rayQueryProceed(&query)) {
        let candidate = rayQueryGetCandidateIntersection(&query);
        if candidate.t > 0.0 && candidate.t >= ray.minimum && candidate.t <= ray.maximum && accepts(candidate.instance_custom_data, candidate.primitive_index, candidate.barycentrics) {
            rayQueryConfirmIntersection(&query);
        }
    }
    let hit = rayQueryGetCommittedIntersection(&query);
    if hit.kind == RAY_QUERY_INTERSECTION_NONE {
        return miss(ray);
    }
    return make_hit(ray, hit.instance_custom_data, hit.primitive_index, hit.t, hit.barycentrics);
}

fn cast_ray(ray: Ray, any_hit: bool) -> Hit {
    let flags = select(0u, RAY_FLAG_TERMINATE_ON_FIRST_HIT, any_hit);
    var hit = query_ray(ray, flags);
    // An opaque hit at zero could have hidden a valid intersection further along the ray.
    // Retry with opaque triangles as candidates too, so the origin hit is rejected before
    // confirmation. Ordinary opaque rays keep the fast path.
    if hit.instance != NO_HIT && (hit.distance <= 0.0 || hit.distance < ray.minimum || hit.distance > ray.maximum) {
        hit = query_ray(ray, flags | RAY_FLAG_FORCE_NO_OPAQUE);
    }
    return hit;
}

fn nearest(ray: Ray) -> Hit {
    return cast_ray(ray, false);
}

fn occluded(ray: Ray) -> bool {
    return cast_ray(ray, true).instance != NO_HIT;
}
