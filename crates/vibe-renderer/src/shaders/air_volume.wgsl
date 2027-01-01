// The air between the camera and the surfaces of the scene, in a volume fitted to the view
// (Hillaire 2020, section 5.4): for each place of the volume, the light that the air scatters
// towards the camera on the way from the camera to that place, and the part of the light from
// the place that the air lets through.
//
// The air is that of `atmosphere.wgsl`, which is put before this file, read from the same
// tables as the sky. ADR-0072 gives the layout of the volume and why it holds values per
// kilometre.

struct AirParams {
    // The place of the picture that a column of the volume goes through is turned into a
    // column with this matrix. It gives the way from the camera, see `way_from_picture`.
    way_from_picture: mat4x4<f32>,
    // The place of the camera in the world, in metres (xyz).
    camera: vec4<f32>,
    // Direction towards the sun (xyz), and the illuminance that it gives on the ground,
    // perpendicular to it, times the exposure of the camera and the intensity of the sky (w).
    // 0 when the sky has no air: the volume then holds no light and lets everything through.
    sun: vec4<f32>,
    // Columns, rows and slices of the volume, and steps of the march for each slice.
    size: vec4<u32>,
}

@group(0) @binding(0) var<uniform> params: AirParams;
@group(0) @binding(1) var transmittance_table: texture_2d<f32>;
@group(0) @binding(2) var multiple_table: texture_2d<f32>;
@group(0) @binding(3) var ground_table: texture_2d<f32>;
@group(0) @binding(4) var table_sampler: sampler;
// In-scattered light per kilometre (rgb) in the left half, optical depth per kilometre (rgb)
// in the right half.
@group(0) @binding(5) var volume: texture_storage_3d<rgba16float, write>;

// `AIR_RANGE` and `air_slice_distance` are in air_range.wgsl, which is put after this file.

/// The air at a height, also below the ground of the sky, where it goes on getting denser
/// as above it. The columns of the volume that point below the horizon pass under the floor
/// of a scene, and a place on the floor is read between such a column and one above it: with
/// air that changes alike on both sides of the ground, the reading stays right.
fn air_at(height: f32) -> Media {
    if height >= 0.0 {
        return media_at(height);
    }
    let rayleigh = RAYLEIGH * exp(-height / RAYLEIGH_HEIGHT);
    let density = exp(-height / MIE_HEIGHT);
    let mie = MIE_SCATTERING * density;
    let extinction = rayleigh + vec3<f32>((MIE_SCATTERING + MIE_ABSORPTION) * density);
    return Media(rayleigh, mie, rayleigh + vec3<f32>(mie), extinction);
}

/// A column of the volume: where it starts and the direction it goes in.
struct Column {
    start: vec3<f32>,
    direction: vec3<f32>,
}

/// The column of the view through the middle of a texel of the volume. In perspective it
/// starts at the camera. In an orthographic view the columns are parallel, along the view, and
/// each starts on the plane of the camera, so that it holds the air between that plane and the
/// surfaces behind it (REQ-RND-055).
fn column_of(texel: vec2<u32>) -> Column {
    let size = vec2<f32>(params.size.xy);
    let uv = (vec2<f32>(texel) + 0.5) / size;
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let near = params.way_from_picture * vec4<f32>(ndc, 0.0, 1.0);
    let far = params.way_from_picture * vec4<f32>(ndc, 1.0, 1.0);
    let first = near.xyz / near.w;
    let direction = normalize(far.xyz / far.w - first);
    let start = first - direction * dot(first, direction);
    return Column(params.camera.xyz + start, direction);
}

/// The factor that turns the light of a sun of 1 at the top of the air into the light of the
/// sun of the scene, as `sky_light` has it.
fn sun_scale(towards: vec3<f32>) -> f32 {
    let r = BOTTOM + VIEWER_HEIGHT;
    let through = dot(sun_transmittance(r, max(towards.y, 0.035)), LUMINANCE);
    return params.sun.w / max(through, 1e-4);
}

@compute @workgroup_size(8, 8, 1)
fn fill(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = params.size;
    if id.x >= size.x || id.y >= size.y {
        return;
    }
    let column = column_of(id.xy);
    let direction = column.direction;
    let has_air = params.sun.w > 0.0;
    let sun = select(vec3<f32>(0.0, 1.0, 0.0), normalize(params.sun.xyz), has_air);
    let scale = select(0.0, sun_scale(sun), has_air);
    // The start of the column above the ground at y = 0, in kilometres.
    let start = vec3<f32>(0.0, BOTTOM + max(column.start.y * 0.001, 0.0), 0.0);
    let c = dot(direction, sun);
    let phases = vec2<f32>(rayleigh_phase(c), mie_phase(c));
    var light = vec3<f32>(0.0);
    var depth = vec3<f32>(0.0);
    var before = 0.0;
    let steps = max(size.w, 1u);
    for (var slice = 0u; slice < size.z; slice = slice + 1u) {
        let end = air_slice_distance(slice, size.z);
        let dt = (end - before) / f32(steps);
        for (var k = 0u; k < steps; k = k + 1u) {
            let at = start + direction * (before + (f32(k) + 0.5) * dt);
            let height = length(at) - BOTTOM;
            let media = air_at(height);
            let mu_sun = dot(at, sun) / length(at);
            let to_sun = sun_transmittance(max(length(at), BOTTOM), mu_sun);
            var scattered = (media.rayleigh * phases.x + media.mie * phases.y) * to_sun;
            scattered += media.scattering * multiple_scattering(max(height, 0.0), mu_sun);
            // Integrated over the step, as in Hillaire 2020, section 5.3.
            let step = exp(-media.extinction * dt);
            let kept = (vec3<f32>(1.0) - step) / max(media.extinction, vec3<f32>(1e-7));
            light += exp(-depth) * scattered * kept;
            depth += media.extinction * dt;
        }
        before = end;
        let per_km = 1.0 / end;
        let place = vec3<u32>(id.x, id.y, slice);
        let lit = min(light * scale * per_km, vec3<f32>(65504.0));
        textureStore(volume, place, vec4<f32>(lit, 1.0));
        let passing = select(vec3<f32>(0.0), depth * per_km, has_air);
        textureStore(volume, place + vec3<u32>(size.x, 0u, 0u), vec4<f32>(passing, 1.0));
    }
}
