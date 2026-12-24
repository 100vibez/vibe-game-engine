// Both the main surface and level water sample the same camera-space integral.
fn sample_air(volume: texture_3d<f32>, linear_sampler: sampler, size: vec3f, uv: vec2f, distance: f32) -> Air {
    // The air is at the origin of a texture that can hold more (lit_air.wgsl).
    let whole = vec3<f32>(textureDimensions(volume));
    let last = air_slice_distance(u32(size.z) - 1u, u32(size.z));
    let within = min(distance, last);
    // Each half of the volume is read between the middles of its own texels only.
    let columns = size.x * 0.5;
    let x = clamp(uv.x, 0.5 / columns, 1.0 - 0.5 / columns) * columns;
    let y = clamp(uv.y, 0.5 / size.y, 1.0 - 0.5 / size.y);
    let z = air_slice_place(within) * size.z / whole.z;
    let row = y * size.y / whole.y;
    let light_place = vec3<f32>(x / whole.x, row, z);
    let light = textureSampleLevel(volume, linear_sampler, light_place, 0.0).rgb * within;
    let depth_place = vec3<f32>((x + columns) / whole.x, row, z);
    let per_km = textureSampleLevel(volume, linear_sampler, depth_place, 0.0).rgb;
    if distance <= last {
        return Air(exp(-per_km * distance), light);
    }
    // Beyond the last slice, the air goes on as a uniform one with the light and the optical
    // depth per kilometre of the way up to there, so that it keeps getting hazier towards the
    // horizon and meets the slices without a step.
    let kept = vec3<f32>(1.0) - exp(-per_km * last);
    let further = (vec3<f32>(1.0) - exp(-per_km * distance)) / max(kept, vec3<f32>(1e-6));
    return Air(exp(-per_km * distance), light * further);
}
