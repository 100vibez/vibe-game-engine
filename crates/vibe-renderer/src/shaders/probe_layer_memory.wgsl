// What a pixel of a probe keeps of the light of a layer (ADR-0213). Added to the shaders that declare
// `layer_memory`.

// 20 bytes, since there is one for each pixel, probe and layer. The average needs whole numbers of
// 32 bits: a new measurement moves it by little.
struct LayerPixel {
    red: f32,
    green: f32,
    blue: f32,
    // What was measured last, and how often it was measured.
    last_red_green: u32,
    last_blue_times: u32,
}

struct LayerLight {
    average: vec3<f32>,
    last: vec3<f32>,
    times: f32,
}

/// Where the light of a layer is kept, for `place` in the memory of the light at rest.
fn in_layer(layer: u32, place: u32) -> u32 {
    return layer * probe_grids.old_states * 64u + place;
}

fn layer_light(at: u32) -> LayerLight {
    let pixel = layer_memory[at];
    let last = vec4<f32>(unpack2x16float(pixel.last_red_green), unpack2x16float(pixel.last_blue_times));
    return LayerLight(vec3<f32>(pixel.red, pixel.green, pixel.blue), last.rgb, last.a);
}

fn keep_layer_light(at: u32, light: LayerLight) {
    let most = vec3<f32>(65504.0);
    let last = vec4<f32>(clamp(light.last, -most, most), light.times);
    let average = light.average;
    layer_memory[at] =
        LayerPixel(average.r, average.g, average.b, pack2x16float(last.rg), pack2x16float(last.ba));
}
