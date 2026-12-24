// Reads the light in the air (ADR-0174), for every shader that draws something seen through it.
// lit_air_places.wgsl is put with it. A reader declares `air_volume`, `air_sampler` and `lit_air`
// at bindings of its own.

/// The light in the cells before a place of one part of the texture. Each cell holds the light
/// from the start of its column to its own far end. `place` is from 0 to 1 across the part, and
/// counts slices along it.
fn lit_air_in(origin: vec3<f32>, cells: vec3<f32>, place: vec3<f32>) -> vec4<f32> {
    let across = clamp(place.xy * cells.xy, vec2<f32>(0.5), cells.xy - 0.5);
    let along = clamp(place.z - 0.5, 0.5, cells.z - 0.5);
    let texel = (origin + vec3<f32>(across, along)) / vec3<f32>(textureDimensions(air_volume));
    // Before the end of the first cell there is a part of its light only.
    return textureSampleLevel(air_volume, air_sampler, texel, 0.0) * clamp(place.z, 0.0, 1.0);
}

/// The light that lamps, and what stands in the way of the sun, add to the fog between the eye
/// and a place: at `uv` of the picture, `way` from the eye. Below 0 where shadows keep the sun
/// away, so a reader keeps its sum with the fog at 0 or above.
fn lit_air_before(uv: vec2<f32>, way: vec3<f32>) -> vec3<f32> {
    if lit_air.state.x == 0.0 {
        return vec3<f32>(0.0);
    }
    let distance = max(length(way), 1e-6);
    // The slices grow with the square of their number.
    let slice = LIT_AIR_CELLS.z * sqrt(min(distance / lit_air.state.y, 1.0));
    let origin = vec3<f32>(lit_air.sky_air.x, 0.0, 0.0);
    var light = lit_air_in(origin, LIT_AIR_CELLS, vec3<f32>(uv, slice));
    for (var i = 0u; i < u32(lit_air.state.z); i++) {
        let near = lit_air.patches[i];
        if any(uv < near.place.xy) || any(uv > near.place.zw) || distance <= near.reach.x {
            continue;
        }
        let across = (uv - near.place.xy) / (near.place.zw - near.place.xy);
        let along = min((distance - near.reach.x) / near.reach.y, 1.0) * LIT_AIR_PATCH_CELLS.z;
        light += lit_air_in(lit_air_patch_origin(i), LIT_AIR_PATCH_CELLS, vec3<f32>(across, along));
    }
    let phase = fog_turned(dot(way / distance, fog.sun_direction.xyz));
    let sun = fog.sun_light.xyz * phase * light.a;
    return light.rgb - fog.color_density.xyz * fog.color_density.w * sun;
}
