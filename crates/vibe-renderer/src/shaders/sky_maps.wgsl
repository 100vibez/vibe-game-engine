// Draws the sky into the faces of cube maps, and the tables of the air.
//
// The sky without a picture is that of `atmosphere.wgsl`, which is put before this file with
// `sky_table.wgsl`. `cube_filter.wgsl` is put after it: the vertex shader, the faces, and the
// filters of the maps for the light on surfaces.

@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(4) var transmittance_table: texture_2d<f32>;
@group(0) @binding(5) var multiple_table: texture_2d<f32>;
@group(0) @binding(6) var table_sampler: sampler;
@group(0) @binding(7) var ground_table: texture_2d<f32>;

/// The light of the sky from a direction.
@fragment
fn fs_sky(in: VertexOutput) -> @location(0) vec4<f32> {
    let direction = direction_at(in.place, in.slot);
    var light = vec3<f32>(1.0);
    if params.kind == 0u {
        light = vec3<f32>(0.0);
        if params.sun.w > 0.0 {
            light = sky_light(direction, params.sun);
        }
    } else if params.kind == 2u {
        // The middle of the picture is straight ahead, at -Z.
        let turn = atan2(direction.x, -direction.z) + params.rotation;
        let uv = vec2<f32>(turn / (2.0 * PI) + 0.5, acos(direction.y) / PI);
        light = textureSampleLevel(picture, map_sampler, uv, 0.0).rgb;
        let luminance = dot(light, LUMINANCE);
        if params.sun_limit > 0.0 && luminance > params.sun_limit {
            light *= params.sun_limit / luminance;
        }
    }
    // Not more than the maps can hold.
    return vec4<f32>(min(light * params.intensity, vec3<f32>(65504.0)), 1.0);
}

/// The table of the sky seen from the ground (`sky_table.wgsl`), for the sky without a
/// picture and with a sun: the same light as `fs_sky` gives its direction.
@fragment
fn fs_table(in: VertexOutput) -> @location(0) vec4<f32> {
    let towards = normalize(params.sun.xyz);
    let direction = table_direction_of(table_place(in.place), towards);
    let light = sky_light(direction, params.sun) * params.intensity;
    return vec4<f32>(min(light, vec3<f32>(65504.0)), 1.0);
}

/// The place in a table that a fragment fills: from 0 to 1, with 0 at the top left.
fn table_place(place: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(place.x * 0.5 + 0.5, 0.5 - place.y * 0.5);
}

/// The table of the transmittance.
@fragment
fn fs_transmittance(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(transmittance_texel(table_place(in.place)), 1.0);
}

/// The table of the light that is scattered more than once.
@fragment
fn fs_multiple(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(multiple_texel(table_place(in.place)), 1.0);
}

/// The table of the light of the sky on the ground.
@fragment
fn fs_ground(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(ground_texel(table_place(in.place)), 1.0);
}

