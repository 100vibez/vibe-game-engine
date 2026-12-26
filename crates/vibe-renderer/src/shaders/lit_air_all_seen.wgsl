// Without the depth of the surfaces all of the air counts as seen. In place of lit_air_seen.wgsl.

fn seen_until(column: vec2<u32>) -> f32 {
    return 1e30;
}

fn surface_in(column: vec2<u32>) -> f32 {
    return 1e30;
}
