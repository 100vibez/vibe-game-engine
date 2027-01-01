// Where the thing is that a place of the picture shows (REQ-RND-179). The shader declares `camera`.
//
// The place is counted from the camera and not from the origin of the world. The inverse of the
// whole matrix, in which the place of the camera is, is centimetres wrong in 32 bits where the
// camera is hundreds of metres from the origin, and differently in each frame of temporal smoothing.

/// The way from the camera to what a place of the picture, from -1 to 1, shows at a depth, in
/// metres along the axes of the world. In perspective and in orthographic views.
fn way_to_depth(ndc: vec2<f32>, depth: f32) -> vec3<f32> {
    let lens = camera.projection;
    let z = (lens[3].z - depth * lens[3].w) / (depth * lens[2].w - lens[2].z);
    let w = lens[2].w * z + lens[3].w;
    let across = (ndc * w - lens[2].xy * z - lens[3].xy) / vec2<f32>(lens[0].x, lens[1].y);
    // The view only turns and moves.
    return (vec4<f32>(across, z, 0.0) * camera.view).xyz;
}

/// The same as a place in the world.
fn place_of_depth(ndc: vec2<f32>, depth: f32) -> vec3<f32> {
    return camera.camera_position.xyz + way_to_depth(ndc, depth);
}
