// The sky of a clear day, from the light of the sun that is scattered by the air.
//
// Source: Hillaire 2020, "A Scalable and Production Ready Sky and Atmosphere Rendering
// Technique" (Computer Graphics Forum 39(4), EGSR 2020): a table of the transmittance, a table
// of the light that is scattered more than once, and a march along each ray of the view. The
// table of the transmittance is laid out as in Bruneton and Neyret 2008, "Precomputed
// Atmospheric Scattering" (EGSR 2008). The ground below the horizon is lit by the sun and by
// the sky, as in Bruneton and Neyret 2008, equations 14 and 15, from a third table: the light
// of the sky on the ground.
//
// Lengths are in kilometres. The light is that of a sun with an illuminance of 1 at the top of
// the air; `sky_light` scales it to the sun of the scene.

const BOTTOM: f32 = 6360.0;
const TOP: f32 = 6460.0;
// Scattering of the molecules for red, green and blue, per kilometre, and its scale height.
const RAYLEIGH: vec3<f32> = vec3<f32>(5.802e-3, 13.558e-3, 33.1e-3);
const RAYLEIGH_HEIGHT: f32 = 8.0;
// Scattering and absorption of aerosols, per kilometre, and their scale height. Hillaire uses
// 3.996e-3 for the air of a very clean day (an optical depth of 0.005). A clear day has about
// 0.08: with the sun at 60 degrees, the sky then gives a horizontal surface 0.17 of the
// illuminance that the sun gives it, as the clear-sky model of the European Solar Radiation
// Atlas does for a Linke turbidity of 3 to 3.5 (Rigollier et al. 2000; tabulated in the annex
// to CIBSE Guide A, 2015, table 8 and figure 8).
const MIE_SCATTERING: f32 = 0.06;
const MIE_ABSORPTION: f32 = 0.00666;
const MIE_HEIGHT: f32 = 1.2;
const MIE_G: f32 = 0.8;
// Absorption of ozone, in a layer around 25 km that is 30 km thick.
const OZONE: vec3<f32> = vec3<f32>(0.650e-3, 1.881e-3, 0.085e-3);
// Light that the ground reflects, as the tables of CIBSE assume.
const GROUND_ALBEDO: f32 = 0.2;
// Height of the viewer above the ground.
const VIEWER_HEIGHT: f32 = 0.01;
const ATMOSPHERE_PI: f32 = 3.14159265359;
const LUMINANCE: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);

struct Media {
    rayleigh: vec3<f32>,
    mie: f32,
    // Of all kinds
    scattering: vec3<f32>,
    extinction: vec3<f32>,
}

fn media_at(height: f32) -> Media {
    let h = max(height, 0.0);
    let rayleigh = RAYLEIGH * exp(-h / RAYLEIGH_HEIGHT);
    let density = exp(-h / MIE_HEIGHT);
    let mie = MIE_SCATTERING * density;
    let ozone = OZONE * max(0.0, 1.0 - abs(h - 25.0) / 15.0);
    let extinction = rayleigh + vec3<f32>((MIE_SCATTERING + MIE_ABSORPTION) * density) + ozone;
    return Media(rayleigh, mie, rayleigh + vec3<f32>(mie), extinction);
}

/// Distance along a ray from a place at radius `r` with the cosine `mu` from the zenith to
/// the sphere of `radius`, or -1 when the ray does not reach it.
fn distance_to_sphere(r: f32, mu: f32, radius: f32, far: bool) -> f32 {
    let b = r * mu;
    let disc = b * b - r * r + radius * radius;
    if disc < 0.0 {
        return -1.0;
    }
    let root = sqrt(disc);
    return select(-b - root, -b + root, far);
}

fn hits_ground(r: f32, mu: f32) -> bool {
    return mu < 0.0 && r * r * (mu * mu - 1.0) + BOTTOM * BOTTOM >= 0.0;
}

/// The place in the table of the transmittance for a radius and a cosine (Bruneton 2017).
fn transmittance_place(r: f32, mu: f32) -> vec2<f32> {
    let h = sqrt(TOP * TOP - BOTTOM * BOTTOM);
    let rho = sqrt(max(r * r - BOTTOM * BOTTOM, 0.0));
    let d = max(distance_to_sphere(r, mu, TOP, true), 0.0);
    let d_min = TOP - r;
    let d_max = rho + h;
    return vec2<f32>((d - d_min) / (d_max - d_min), rho / h);
}

/// The radius and the cosine of a place in the table of the transmittance.
fn transmittance_ray(place: vec2<f32>) -> vec2<f32> {
    let h = sqrt(TOP * TOP - BOTTOM * BOTTOM);
    let rho = h * place.y;
    let r = sqrt(rho * rho + BOTTOM * BOTTOM);
    let d_min = TOP - r;
    let d_max = rho + h;
    let d = d_min + place.x * (d_max - d_min);
    var mu = 1.0;
    if d > 0.0 {
        mu = clamp((h * h - rho * rho - d * d) / (2.0 * r * d), -1.0, 1.0);
    }
    return vec2<f32>(r, mu);
}

/// The part of the light that is left after the way from a place to the top of the air.
fn transmittance_of(r: f32, mu: f32) -> vec3<f32> {
    let way = max(distance_to_sphere(r, mu, TOP, true), 0.0);
    let steps = 40;
    var depth = vec3<f32>(0.0);
    for (var i = 0; i < steps; i = i + 1) {
        let t = (f32(i) + 0.5) / f32(steps) * way;
        let height = sqrt(r * r + t * t + 2.0 * r * mu * t) - BOTTOM;
        depth += media_at(height).extinction;
    }
    return exp(-depth * way / f32(steps));
}

/// The table of the transmittance, read for a place and a direction towards the sun.
fn sun_transmittance(r: f32, mu: f32) -> vec3<f32> {
    if hits_ground(r, mu) {
        return vec3<f32>(0.0);
    }
    let place = transmittance_place(r, mu);
    return textureSampleLevel(transmittance_table, table_sampler, place, 0.0).rgb;
}

fn rayleigh_phase(c: f32) -> f32 {
    return 3.0 / (16.0 * ATMOSPHERE_PI) * (1.0 + c * c);
}

/// Cornette and Shanks, as Hillaire uses it.
fn mie_phase(c: f32) -> f32 {
    let g2 = MIE_G * MIE_G;
    let k = 3.0 / (8.0 * ATMOSPHERE_PI) * (1.0 - g2) / (2.0 + g2);
    return k * (1.0 + c * c) / pow(1.0 + g2 - 2.0 * MIE_G * c, 1.5);
}

/// Light that is scattered more than once, for a height and the cosine of the sun from the
/// zenith there.
fn multiple_scattering(height: f32, mu_sun: f32) -> vec3<f32> {
    let place = vec2<f32>(mu_sun * 0.5 + 0.5, clamp(height / (TOP - BOTTOM), 0.0, 1.0));
    return textureSampleLevel(multiple_table, table_sampler, place, 0.0).rgb;
}

/// The illuminance that the sky gives the ground, for the cosine of the sun from the zenith
/// there: the table that `ground_texel` draws.
fn sky_on_ground(mu_sun: f32) -> vec3<f32> {
    let place = vec2<f32>(mu_sun * 0.5 + 0.5, 0.5);
    return textureSampleLevel(ground_table, table_sampler, place, 0.0).rgb;
}

/// What a march along a ray finds: the light that reaches its start, and the part of the
/// light that is scattered towards it per unit of light that arrives everywhere.
struct March {
    light: vec3<f32>,
    transfer: vec3<f32>,
}

/// Marches from a place along `direction` with the sun at `sun`. With `isotropic`, every
/// direction scatters alike and the light that is scattered more than once is left out, as
/// the table of it needs (Hillaire 2020, section 5.5); the ground is then lit by the sun
/// only. Otherwise the ground is lit by the sun and by the sky.
fn march(place: vec3<f32>, direction: vec3<f32>, sun: vec3<f32>, steps: i32, isotropic: bool) -> March {
    let r = length(place);
    let mu = dot(place, direction) / r;
    let ground = hits_ground(r, mu);
    var far = distance_to_sphere(r, mu, TOP, true);
    if ground {
        far = distance_to_sphere(r, mu, BOTTOM, false);
    }
    var result = March(vec3<f32>(0.0), vec3<f32>(0.0));
    if far <= 0.0 {
        return result;
    }
    let c = dot(direction, sun);
    let phases = vec2<f32>(rayleigh_phase(c), mie_phase(c));
    var through = vec3<f32>(1.0);
    var before = 0.0;
    for (var i = 0; i < steps; i = i + 1) {
        // Closer together near the start, where the air is dense.
        let s = (f32(i) + 1.0) / f32(steps);
        let t = far * s * s;
        let dt = t - before;
        let at = place + direction * (t - 0.5 * dt);
        before = t;
        let height = length(at) - BOTTOM;
        let media = media_at(height);
        let up = normalize(at);
        let mu_sun = dot(up, sun);
        let to_sun = sun_transmittance(length(at), mu_sun);
        var scattered = media.scattering * to_sun / (4.0 * ATMOSPHERE_PI);
        if !isotropic {
            scattered = (media.rayleigh * phases.x + media.mie * phases.y) * to_sun;
            scattered += media.scattering * multiple_scattering(height, mu_sun);
        }
        // Integrated over the step, as in Hillaire 2020, section 5.3.
        let step = exp(-media.extinction * dt);
        let kept = (vec3<f32>(1.0) - step) / max(media.extinction, vec3<f32>(1e-7));
        result.light += through * scattered * kept;
        result.transfer += through * media.scattering * kept;
        through *= step;
    }
    if ground {
        let end = place + direction * far;
        let up = normalize(end);
        let mu_sun = dot(up, sun);
        var lit = sun_transmittance(length(end), mu_sun) * max(mu_sun, 0.0);
        if !isotropic {
            lit += sky_on_ground(mu_sun);
        }
        result.light += through * lit * GROUND_ALBEDO / ATMOSPHERE_PI;
    }
    return result;
}

/// The radiance of the sky in a direction, for a sun of 1 at the top of the air.
fn sky_radiance(direction: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let place = vec3<f32>(0.0, BOTTOM + VIEWER_HEIGHT, 0.0);
    return march(place, direction, sun, 40, false).light;
}

/// The radiance of the sky for the sun of the scene. `sun.w` is the illuminance that the sun
/// gives on the ground, perpendicular to it. The air has already taken a part of the light
/// of the sun, so the sun at the top of the air is that much brighter. Below 2 degrees, the
/// part is that of the sun at 2 degrees, so that a sun at or under the horizon keeps a sky.
fn sky_light(direction: vec3<f32>, sun: vec4<f32>) -> vec3<f32> {
    let towards = normalize(sun.xyz);
    let r = BOTTOM + VIEWER_HEIGHT;
    let through = dot(sun_transmittance(r, max(towards.y, 0.035)), LUMINANCE);
    return sky_radiance(direction, towards) * sun.w / max(through, 1e-4);
}

/// A place of the table of the transmittance, for its fragment shader.
fn transmittance_texel(place: vec2<f32>) -> vec3<f32> {
    let ray = transmittance_ray(place);
    return transmittance_of(ray.x, ray.y);
}

/// A place of the table of the light that is scattered more than once (Hillaire 2020,
/// section 5.5): the light of the second order in all 64 directions, and the series of all
/// higher orders as 1 / (1 - f).
fn multiple_texel(place: vec2<f32>) -> vec3<f32> {
    let mu_sun = place.x * 2.0 - 1.0;
    let height = max(place.y * (TOP - BOTTOM), 0.002);
    let sun = vec3<f32>(sqrt(max(1.0 - mu_sun * mu_sun, 0.0)), mu_sun, 0.0);
    let start = vec3<f32>(0.0, BOTTOM + height, 0.0);
    var second = vec3<f32>(0.0);
    var transfer = vec3<f32>(0.0);
    let side = 8;
    for (var i = 0; i < side * side; i = i + 1) {
        let u = (f32(i % side) + 0.5) / f32(side);
        let v = (f32(i / side) + 0.5) / f32(side);
        let phi = 2.0 * ATMOSPHERE_PI * u;
        let cos_theta = 1.0 - 2.0 * v;
        let sin_theta = sqrt(max(1.0 - cos_theta * cos_theta, 0.0));
        let direction = vec3<f32>(cos(phi) * sin_theta, cos_theta, sin(phi) * sin_theta);
        let found = march(start, direction, sun, 20, true);
        second += found.light;
        transfer += found.transfer;
    }
    let count = f32(side * side);
    // The phase function of 1 / 4 pi times the whole sphere of 4 pi: each direction counts by
    // its average.
    let f = transfer / count;
    return second / count / (vec3<f32>(1.0) - f);
}

/// A place of the table of the light of the sky on the ground (Bruneton and Neyret 2008,
/// equation 15): the illuminance that the sky above gives a horizontal surface on the
/// ground, for a sun of 1 at the top of the air. It reads the other two tables.
fn ground_texel(place: vec2<f32>) -> vec3<f32> {
    let mu_sun = place.x * 2.0 - 1.0;
    let sun = vec3<f32>(sqrt(max(1.0 - mu_sun * mu_sun, 0.0)), mu_sun, 0.0);
    let start = vec3<f32>(0.0, BOTTOM, 0.0);
    var sum = vec3<f32>(0.0);
    // Directions with the density of the cosine, so that the illuminance is pi times the
    // average of their light.
    let side = 16;
    for (var i = 0; i < side * side; i = i + 1) {
        let u = (f32(i % side) + 0.5) / f32(side);
        let v = (f32(i / side) + 0.5) / f32(side);
        let phi = 2.0 * ATMOSPHERE_PI * u;
        let sin_theta = sqrt(v);
        let direction = vec3<f32>(cos(phi) * sin_theta, sqrt(1.0 - v), sin(phi) * sin_theta);
        sum += march(start, direction, sun, 40, false).light;
    }
    return sum * ATMOSPHERE_PI / f32(side * side);
}
