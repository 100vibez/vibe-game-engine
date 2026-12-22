@group(RAY_SCENE_GROUP) @binding(4) var<storage, read> nodes: array<Node>;
@group(RAY_SCENE_GROUP) @binding(5) var<storage, read> triangles: array<Triangle>;

fn bvh_accept(triangle: u32, barycentrics: vec2f, mask: u32) -> bool {
    let t = triangles[triangle];
    return (ray_instances[t.instance].mask & mask) != 0u && accepts(t.instance, t.primitive, barycentrics);
}

fn cast_ray(ray: Ray, any_hit: bool) -> Hit {
    let hit = walk_bvh(ray.origin, ray.direction, ray.minimum, ray.maximum, ray.mask, any_hit, true);
    if hit.distance >= FAR {
        return miss(ray);
    }
    let t = triangles[hit.triangle];
    return make_hit(ray, t.instance, t.primitive, hit.distance, hit.barycentrics);
}

fn nearest(ray: Ray) -> Hit {
    return cast_ray(ray, false);
}

fn occluded(ray: Ray) -> bool {
    return cast_ray(ray, true).instance != NO_HIT;
}
