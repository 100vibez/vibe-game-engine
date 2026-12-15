// The table of the sky seen from the ground (Hillaire 2020, section 5.3; ADR-0074): the sky
// without a picture by latitude and longitude around the viewer, with more rows near the
// horizon. The background reads it; `sky_maps.wgsl` draws it.
//
// The longitude is the angle between a direction and the sun, both seen from above: the sky
// is the same on both sides of the sun, so 0 to 180 degrees, with more columns towards the
// sun. The latitude is split at the horizon of the ground, which lies `HORIZON_DIP` below the
// horizontal; each half is mapped by the square root of the angle from it, so that rows are
// closest together at the horizon. Rows and columns lie at the middles of the texels.

// Texels of the table; `TABLE_SIZE` in `sky/maps.rs` is the same.
const TABLE_SIZE: vec2<f32> = vec2<f32>(192.0, 108.0);
// The angle of the horizon of the ground below the horizontal, seen from the viewer of the
// sky 10 m above a ground of radius 6360 km: asin(sqrt(2 R h + h^2) / (R + h)).
const HORIZON_DIP: f32 = 0.0017733;
const TABLE_HALF_PI: f32 = 1.57079633;

/// The direction towards the sun seen from above, or +X for a sun at the zenith.
fn sun_azimuth(sun: vec3<f32>) -> vec2<f32> {
    let flat = sun.xz;
    if dot(flat, flat) < 1e-12 {
        return vec2<f32>(1.0, 0.0);
    }
    return normalize(flat);
}

/// The place in the table, from 0 to 1, that holds `direction` (of length 1) for the sun
/// `sun`.
fn table_place_of(direction: vec3<f32>, sun: vec3<f32>) -> vec2<f32> {
    var cos_longitude = 1.0;
    let flat = direction.xz;
    if dot(flat, flat) > 1e-12 {
        cos_longitude = dot(normalize(flat), sun_azimuth(sun));
    }
    let u = sqrt(clamp(0.5 - 0.5 * cos_longitude, 0.0, 1.0));
    // The angle above the horizon of the ground, negative below it.
    let above = asin(clamp(direction.y, -1.0, 1.0)) + HORIZON_DIP;
    var v: f32;
    if above >= 0.0 {
        v = 0.5 - 0.5 * sqrt(above / (TABLE_HALF_PI + HORIZON_DIP));
    } else {
        v = 0.5 + 0.5 * sqrt(-above / (TABLE_HALF_PI - HORIZON_DIP));
    }
    let unit = vec2<f32>(u, clamp(v, 0.0, 1.0));
    return (vec2<f32>(0.5) + unit * (TABLE_SIZE - vec2<f32>(1.0))) / TABLE_SIZE;
}

/// The direction that the texel at `place` (from 0 to 1, at the middle of a texel) holds,
/// for the sun `sun`.
fn table_direction_of(place: vec2<f32>, sun: vec3<f32>) -> vec3<f32> {
    let unit = (place * TABLE_SIZE - vec2<f32>(0.5)) / (TABLE_SIZE - vec2<f32>(1.0));
    let cos_longitude = 1.0 - 2.0 * unit.x * unit.x;
    let sin_longitude = sqrt(max(1.0 - cos_longitude * cos_longitude, 0.0));
    let c = 1.0 - 2.0 * unit.y;
    var above: f32;
    if c >= 0.0 {
        above = c * c * (TABLE_HALF_PI + HORIZON_DIP);
    } else {
        above = -c * c * (TABLE_HALF_PI - HORIZON_DIP);
    }
    let elevation = above - HORIZON_DIP;
    let towards = sun_azimuth(sun);
    let side = vec2<f32>(-towards.y, towards.x);
    let flat = (towards * cos_longitude + side * sin_longitude) * cos(elevation);
    return vec3<f32>(flat.x, sin(elevation), flat.y);
}
