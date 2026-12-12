// Draws a line around the pixels that have a depth, outside of them.

@group(0) @binding(0) var shape: texture_depth_2d;
// Red, green, blue, and the width of the line in pixels.
@group(0) @binding(1) var<uniform> line: vec4<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // One triangle that covers the picture.
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u)) * 4.0 - 1.0;
    return vec4<f32>(corner, 0.0, 1.0);
}

fn is_in_shape(at: vec2<i32>) -> bool {
    let size = vec2<i32>(textureDimensions(shape));
    if any(at < vec2<i32>(0)) || any(at >= size) {
        return false;
    }
    return textureLoad(shape, at, 0) < 1.0;
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let here = vec2<i32>(position.xy);
    if is_in_shape(here) {
        discard;
    }
    let width = i32(line.w);
    for (var y = -width; y <= width; y++) {
        for (var x = -width; x <= width; x++) {
            let step = vec2<i32>(x, y);
            if dot(step, step) <= width * width && is_in_shape(here + step) {
                return vec4<f32>(line.rgb, 1.0);
            }
        }
    }
    discard;
}
