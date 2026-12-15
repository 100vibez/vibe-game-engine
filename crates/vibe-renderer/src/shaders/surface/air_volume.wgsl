// The air between the camera and a surface, read from the volume that the pass of the air
// fills (ADR-0072). One version of the slot `air`. Defines `air_between`, which the shared
// part calls. `air_slice_place` and `air_slice_distance` are in air_range.wgsl.

@group(6) @binding(10) var air_volume: texture_3d<f32>;
@group(6) @binding(11) var air_sampler: sampler;

/// The air between the camera and a place of the world.
fn air_between(position: vec3<f32>) -> Air {
    let clip = camera.view_proj * vec4<f32>(position, 1.0);
    let ndc = clip.xy / max(clip.w, 1e-6);
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let size = vec3<f32>(textureDimensions(air_volume));
    // From the camera, or from the plane of an orthographic camera along its view.
    let distance = length(position - eye_of(position)) * 0.001;
    let last = air_slice_distance(u32(size.z) - 1u, u32(size.z));
    let within = min(distance, last);
    // Each half of the volume is read between the middles of its own texels only.
    let columns = size.x * 0.5;
    let x = clamp(uv.x, 0.5 / columns, 1.0 - 0.5 / columns) * columns;
    let y = clamp(uv.y, 0.5 / size.y, 1.0 - 0.5 / size.y);
    let z = air_slice_place(within);
    let light_place = vec3<f32>(x / size.x, y, z);
    let light = textureSampleLevel(air_volume, air_sampler, light_place, 0.0).rgb * within;
    let depth_place = vec3<f32>((x + columns) / size.x, y, z);
    let per_km = textureSampleLevel(air_volume, air_sampler, depth_place, 0.0).rgb;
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
