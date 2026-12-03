// Smooths ambient occlusion in one direction, without mixing surfaces at
// different distances. Runs once for rows and once for columns.

// The samples are turned by the same angles in every block of 4x4 pixels. Pixels
// up to two steps away, with half of the weight for the last one, are exactly one
// block wide, so the pattern disappears and little else is lost.
const KERNEL: i32 = 2;
// Relative difference in distance at which a surface hardly counts.
const DISTANCE_SIGMA: f32 = 0.1;

// One step along a row or a column.
@group(0) @binding(0) var<uniform> direction: vec4<i32>;
// Occlusion (x) and distance (y).
@group(0) @binding(1) var occlusion_texture: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec2<f32> {
    let pixel = vec2<i32>(position.xy);
    let size = vec2<i32>(textureDimensions(occlusion_texture));
    let center = textureLoad(occlusion_texture, pixel, 0).xy;

    var sum = center.x;
    var weights = 1.0;
    for (var i = 1; i <= KERNEL; i = i + 1) {
        let near = select(1.0, 0.5, i == KERNEL);
        for (var side = -1; side <= 1; side = side + 2) {
            let other = pixel + direction.xy * i * side;
            if any(other < vec2<i32>(0)) || any(other >= size) {
                continue;
            }
            let value = textureLoad(occlusion_texture, other, 0).xy;
            let difference = (value.y - center.y) / (center.y * DISTANCE_SIGMA);
            let weight = near * exp(-0.5 * difference * difference);
            sum += value.x * weight;
            weights += weight;
        }
    }
    return vec2<f32>(sum / weights, center.y);
}
