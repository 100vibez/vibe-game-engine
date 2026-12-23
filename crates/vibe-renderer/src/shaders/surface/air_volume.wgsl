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
    // From the camera, or from the plane of an orthographic camera along its view.
    let distance = length(position - eye_of(position)) * 0.001;
    return sample_air(air_volume, air_sampler, uv, distance);
}
