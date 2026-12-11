// Ambient occlusion: none. One version of the slot `occlusion`.

/// Part of the light from the surroundings that reaches a pixel: all of it.
fn screen_occlusion_at(pixel: vec2<i32>) -> f32 {
    return 1.0;
}
