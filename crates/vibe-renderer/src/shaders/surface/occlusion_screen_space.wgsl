// Ambient occlusion, measured on the picture. One version of the slot `occlusion`.
// Defines `screen_occlusion_at`, which the shared part calls.

@group(6) @binding(1) var screen_occlusion: texture_2d<f32>;

/// Part of the light from the surroundings that reaches a pixel.
fn screen_occlusion_at(pixel: vec2<i32>) -> f32 {
    let last = vec2<i32>(textureDimensions(screen_occlusion)) - vec2<i32>(1);
    return textureLoad(screen_occlusion, min(pixel, last), 0).r;
}
