// How far a column of the light in the air is seen, from `lit_air_find_seen.wgsl`.

@group(0) @binding(14) var air_seen: texture_2d<f32>;

/// Metres along a column to the farthest surface in it.
fn surface_in(column: vec2<u32>) -> f32 {
    return textureLoad(air_seen, vec2<i32>(column), 0).r;
}

/// Metres along a column beyond which nothing reads it. Readers mix a column with those beside
/// it, so the farthest of all nine counts.
fn seen_until(column: vec2<u32>) -> f32 {
    let last = vec2<i32>(LIT_AIR_CELLS.xy) - 1;
    var farthest = 0.0;
    for (var i = 0; i < 9; i++) {
        let beside = vec2<i32>(column) + vec2<i32>(i % 3, i / 3) - 1;
        farthest = max(farthest, textureLoad(air_seen, clamp(beside, vec2<i32>(0), last), 0).r);
    }
    // More than the rounding of a depth far from the camera.
    return farthest * 1.01;
}
