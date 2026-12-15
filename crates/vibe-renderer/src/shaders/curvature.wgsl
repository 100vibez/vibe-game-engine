// Roughness that is widened where the surface bends from one pixel to the next (ADR-0098,
// REQ-RND-057). A highlight on a curved surface can be narrower than a pixel, and then it
// sparkles. Tokuyoshi and Kaplanyan (2019) take the change of the geometric normal between
// neighbouring pixels as a variance of directions inside the pixel, and add it to the square
// of alpha, up to a limit. A material turns it on; it is off by default, because it makes
// smooth curved surfaces a little blurrier than they are.

// The most that is added to the square of alpha: the square of 0.2.
const CURVATURE_LIMIT: f32 = 0.04;

// What the curvature at this pixel adds to the square of alpha. `normal` is the geometric
// normal, before the normal map. `strength` is sigma squared of the material, 0 when it is
// off. Called in uniform control flow, because of the derivatives.
fn curvature_spread(normal: vec3<f32>, strength: f32) -> f32 {
    let across = dpdx(normal);
    let down = dpdy(normal);
    let variance = strength * (dot(across, across) + dot(down, down));
    return min(2.0 * variance, CURVATURE_LIMIT);
}

// The roughness with `added` in the square of alpha. Without anything added it is the same
// value, bit for bit.
fn widened_roughness(roughness: f32, added: f32) -> f32 {
    if added <= 0.0 {
        return roughness;
    }
    let square = roughness * roughness;
    return min(sqrt(sqrt(square * square + added)), 1.0);
}
