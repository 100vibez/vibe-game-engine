// The clear coat in the row of an object (REQ-RND-152). It shares one number with the mark of
// a pane, since the row has no room left: 1 for a pane, and above it the coat and its roughness
// in 255 steps each (`ModelUniformPbr::set_coat`). The number stays below 2^17, which a float
// holds exactly. `level_change.wgsl` reads what is above it.

/// How much of a clear coat a material has (x), and the roughness of the coat (y).
fn row_coat(packed: f32) -> vec2<f32> {
    let steps = u32(packed) >> 1u;
    return vec2<f32>(f32(steps & 255u), f32((steps >> 8u) & 255u)) / 255.0;
}

/// The bit of `TextureFlags::HAS_CLEAR_COAT`.
const HAS_CLEAR_COAT_TEXTURE: u32 = 64u;

/// The coat with the factors that the picture in the slot of the occlusion has for it.
fn coat_with_picture(coat: vec2<f32>, picture: vec3<f32>, flags: u32) -> vec2<f32> {
    return select(coat, coat * picture.yz, (flags & HAS_CLEAR_COAT_TEXTURE) != 0u);
}

/// Whether the object is a pane that covers all of the pixel.
fn row_is_pane(packed: f32) -> bool {
    return (u32(packed) & 1u) != 0u;
}

/// The coat, with the roughness that the curvature of the surface adds (ADR-0098).
fn widened_coat(coat: vec2<f32>, curvature: f32) -> vec2<f32> {
    return vec2<f32>(coat.x, widened_roughness(coat.y, curvature));
}
