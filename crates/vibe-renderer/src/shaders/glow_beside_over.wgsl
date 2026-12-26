// Lays what is seen through over the small picture of the solid bodies beside the picture
// (REQ-RND-111, ADR-0193). Two draws over the whole small picture: the first covers what is behind,
// the second adds the light above white.

// The light, and how much of what is behind it is covered (a).
@group(0) @binding(0) var light_samples: texture_multisampled_2d<f32>;
// How bright the picture shows it (r).
@group(0) @binding(1) var brightness_samples: texture_multisampled_2d<f32>;
// Factor for the light from the automatic exposure (x)
@group(0) @binding(2) var<uniform> exposure: vec4<f32>;

@vertex
fn vs_over(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i32(index & 1u) * 4 - 1), f32(i32(index >> 1u) * 4 - 1), 0.0, 1.0);
}

@fragment
fn fs_cover(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    var cover = 0.0;
    for (var i = 0; i < 4; i++) {
        cover += textureLoad(light_samples, vec2<i32>(position.xy), i).a * 0.25;
    }
    return vec4<f32>(0.0, 0.0, 0.0, cover);
}

// In each sample, as the rim of a body is as bright as its middle and only covers less.
@fragment
fn fs_add(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let light = textureLoad(light_samples, vec2<i32>(position.xy), i).rgb;
        let shown = textureLoad(brightness_samples, vec2<i32>(position.xy), i).r;
        let above_white = max(shown - 1.0 / exposure.x, 0.0);
        sum += vec4<f32>(light * (above_white / max(shown, 0.000001)), above_white) * 0.25;
    }
    return sum;
}
