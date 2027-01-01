// Where a place of the world is drawn (REQ-RND-179). place_of_depth.wgsl goes the other way.
//
// The place is counted from the camera before it goes through a matrix. Through the whole matrix of
// the camera it keeps its place on the screen, but hundreds of metres from the origin its depth is
// centimetres wrong in 32 bits. Passes that compare depths must all draw with this.

/// The place in the picture of a lens, for a camera at `eye` that looks along `view`.
fn clip_of_place(lens: mat4x4<f32>, view: mat4x4<f32>, eye: vec3<f32>, place: vec3<f32>) -> vec4<f32> {
    let seen = view * vec4<f32>(place - eye, 0.0);
    return lens * vec4<f32>(seen.xyz, 1.0);
}
