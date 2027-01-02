// A side of a reflection probe from its picture of twice the size: each texel is the mean of
// the four that lie in it, so an edge inside a texel counts by the part that it covers.

@group(0) @binding(0) var large: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let place = vec2<f32>(f32(i32(index) / 2) * 4.0 - 1.0, f32(i32(index) % 2) * 4.0 - 1.0);
    return vec4<f32>(place, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let first = vec2<i32>(at.xy) * 2;
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 4; i = i + 1) {
        sum += textureLoad(large, first + vec2<i32>(i & 1, i >> 1), 0);
    }
    return sum * 0.25;
}
