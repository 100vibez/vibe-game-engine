//! The air of the sky without a picture, computed on the processor from its equations, to
//! check the sky that the renderer draws (REQ-RND-054) and the air in front of the surfaces
//! of a scene (REQ-RND-055).
//!
//! The equations are those of Hillaire 2020 ("A Scalable and Production Ready Sky and
//! Atmosphere Rendering Technique", EGSR 2020): single scattering marched along the view, the
//! light scattered more than once from section 5.5, and the transmittance towards the sun.
//! The ground is a sphere of albedo 0.2 lit by the sun and by the sky (Bruneton and Neyret
//! 2008, "Precomputed Atmospheric Scattering", EGSR 2008, equations 14 and 15). The numbers
//! of the air are those of `atmosphere.wgsl`. The transmittance and the light of the sky on
//! the ground are computed for each place and not read from tables, and the light of the sky
//! on the ground with four times as many directions as the renderer takes.

use std::collections::HashMap;
use std::f64::consts::PI;

type Rgb = [f64; 3];

const BOTTOM: f64 = 6360.0;
const TOP: f64 = 6460.0;
const RAYLEIGH: Rgb = [5.802e-3, 13.558e-3, 33.1e-3];
const RAYLEIGH_HEIGHT: f64 = 8.0;
const MIE_SCATTERING: f64 = 0.06;
const MIE_ABSORPTION: f64 = 0.00666;
const MIE_HEIGHT: f64 = 1.2;
const MIE_G: f64 = 0.8;
const OZONE: Rgb = [0.650e-3, 1.881e-3, 0.085e-3];
/// The albedo of the ground.
pub(crate) const GROUND_ALBEDO: f64 = 0.2;
/// The height of the viewer above the ground, in kilometres.
const VIEWER_HEIGHT: f64 = 0.01;
/// The texels of the table of the light scattered more than once, along each side.
const MULTIPLE_SIDE: usize = 32;
const LUMINANCE: Rgb = [0.2126, 0.7152, 0.0722];

fn scale(a: Rgb, s: f64) -> Rgb {
    a.map(|x| x * s)
}

fn times(a: Rgb, b: Rgb) -> Rgb {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

fn plus(a: Rgb, b: Rgb) -> Rgb {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn dot(a: Rgb, b: Rgb) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The luminance of a colour.
pub(crate) fn luminance(c: Rgb) -> f64 {
    dot(c, LUMINANCE)
}

/// The air at a height: scattering of molecules, of aerosols, of all, and extinction.
fn media(height: f64) -> (Rgb, f64, Rgb, Rgb) {
    let h = height.max(0.0);
    let rayleigh = scale(RAYLEIGH, (-h / RAYLEIGH_HEIGHT).exp());
    let density = (-h / MIE_HEIGHT).exp();
    let mie = MIE_SCATTERING * density;
    let ozone = scale(OZONE, (1.0 - (h - 25.0).abs() / 15.0).max(0.0));
    let aerosols = (MIE_SCATTERING + MIE_ABSORPTION) * density;
    let extinction = plus(plus(rayleigh, [aerosols; 3]), ozone);
    (rayleigh, mie, plus(rayleigh, [mie; 3]), extinction)
}

/// Distance from radius `r` along the cosine `mu` to the sphere of `radius`.
fn to_sphere(r: f64, mu: f64, radius: f64, far: bool) -> Option<f64> {
    let b = r * mu;
    let disc = b * b - r * r + radius * radius;
    if disc < 0.0 {
        return None;
    }
    Some(if far {
        -b + disc.sqrt()
    } else {
        -b - disc.sqrt()
    })
}

fn hits_ground(r: f64, mu: f64) -> bool {
    mu < 0.0 && r * r * (mu * mu - 1.0) + BOTTOM * BOTTOM >= 0.0
}

/// The light that is left of the sun at radius `r` with the sun at the cosine `mu`.
fn transmittance(r: f64, mu: f64) -> Rgb {
    if hits_ground(r, mu) {
        return [0.0; 3];
    }
    let way = to_sphere(r, mu, TOP, true).unwrap_or(0.0).max(0.0);
    let steps = 60;
    let mut depth = [0.0; 3];
    for i in 0..steps {
        let t = (i as f64 + 0.5) / steps as f64 * way;
        let height = (r * r + t * t + 2.0 * r * mu * t).sqrt() - BOTTOM;
        depth = plus(depth, media(height).3);
    }
    depth.map(|d| (-d * way / steps as f64).exp())
}

fn rayleigh_phase(c: f64) -> f64 {
    3.0 / (16.0 * PI) * (1.0 + c * c)
}

fn mie_phase(c: f64) -> f64 {
    let g2 = MIE_G * MIE_G;
    let k = 3.0 / (8.0 * PI) * (1.0 - g2) / (2.0 + g2);
    k * (1.0 + c * c) / (1.0 + g2 - 2.0 * MIE_G * c).powf(1.5)
}

/// What a march finds: the light towards its start, and the scattering seen along it.
struct Found {
    light: Rgb,
    transfer: Rgb,
}

/// How a march treats the light.
#[derive(Clone, Copy, PartialEq)]
enum Light {
    /// Every direction scatters alike, only once, and the ground has the sun only: the
    /// march of the table of the light scattered more than once.
    Isotropic,
    /// The phase functions, the light scattered more than once, and the ground with the sun
    /// and the illuminance of the sky that is given.
    Full(Rgb),
}

/// The model, for one sun.
pub(crate) struct Air {
    sun: Rgb,
    multiple: HashMap<(usize, usize), Rgb>,
    sky_on_ground: Rgb,
}

impl Air {
    /// The air with the sun at `elevation` degrees, towards +X.
    pub(crate) fn new(elevation: f64) -> Self {
        let e = elevation.to_radians();
        let mut air = Self {
            sun: [e.cos(), e.sin(), 0.0],
            multiple: HashMap::new(),
            sky_on_ground: [0.0; 3],
        };
        air.sky_on_ground = air.sky_illuminance();
        air
    }

    /// The radiance of the sky from the viewer along `direction`, for a sun that gives a
    /// surface facing it 1 lux on the ground, as `sky_light` scales it.
    pub(crate) fn radiance(&mut self, direction: Rgb) -> Rgb {
        let r = BOTTOM + VIEWER_HEIGHT;
        let through = luminance(transmittance(r, self.sun[1].max(0.035)));
        let place = [0.0, r, 0.0];
        let light = self.march(place, direction, 400, Light::Full(self.sky_on_ground));
        scale(light.light, 1.0 / through)
    }

    /// The air between a viewer `height` km above the ground and a place `distance` km away
    /// along `direction` (REQ-RND-055): the part of the light of the place that passes, and
    /// the light that the air scatters towards the viewer on the way, for a sun that gives a
    /// surface facing it 1 lux on the ground, as [`Self::radiance`] has it.
    pub(crate) fn between(&mut self, height: f64, direction: Rgb, distance: f64) -> (Rgb, Rgb) {
        let place = [0.0, BOTTOM + height, 0.0];
        let c = dot(direction, self.sun);
        let light = Light::Full(self.sky_on_ground);
        let steps = 1000;
        let dt = distance / steps as f64;
        let (mut through, mut scattered_light) = ([1.0; 3], [0.0; 3]);
        for i in 0..steps {
            let at = plus(place, scale(direction, (i as f64 + 0.5) * dt));
            let (scattered, _, extinction) = self.scattered_at(at, c, light);
            let step = extinction.map(|e| (-e * dt).exp());
            let kept = [0, 1, 2].map(|k| (1.0 - step[k]) / extinction[k].max(1e-12));
            scattered_light = plus(scattered_light, times(times(through, scattered), kept));
            through = times(through, step);
        }
        let top = luminance(transmittance(
            BOTTOM + VIEWER_HEIGHT,
            self.sun[1].max(0.035),
        ));
        (through, scale(scattered_light, 1.0 / top))
    }

    /// Equation 15 of Bruneton and Neyret 2008: the light of the sky above a horizontal
    /// surface on the ground, in directions with the density of the cosine.
    fn sky_illuminance(&mut self) -> Rgb {
        let side = 32;
        let place = [0.0, BOTTOM, 0.0];
        let mut sum = [0.0; 3];
        for i in 0..side * side {
            let u = ((i % side) as f64 + 0.5) / side as f64;
            let v = ((i / side) as f64 + 0.5) / side as f64;
            let phi = 2.0 * PI * u;
            let direction = [phi.cos() * v.sqrt(), (1.0 - v).sqrt(), phi.sin() * v.sqrt()];
            let found = self.march(place, direction, 60, Light::Full([0.0; 3]));
            sum = plus(sum, found.light);
        }
        scale(sum, PI / (side * side) as f64)
    }

    fn march(&mut self, place: Rgb, direction: Rgb, steps: usize, light: Light) -> Found {
        let r = dot(place, place).sqrt();
        let mu = dot(place, direction) / r;
        let ground = hits_ground(r, mu);
        let far = if ground {
            to_sphere(r, mu, BOTTOM, false)
        } else {
            to_sphere(r, mu, TOP, true)
        };
        let mut found = Found {
            light: [0.0; 3],
            transfer: [0.0; 3],
        };
        let Some(far) = far.filter(|&far| far > 0.0) else {
            return found;
        };
        let c = dot(direction, self.sun);
        let mut through = [1.0; 3];
        let mut before = 0.0;
        for i in 0..steps {
            let s = (i as f64 + 1.0) / steps as f64;
            let t = far * s * s;
            let dt = t - before;
            let at = plus(place, scale(direction, t - 0.5 * dt));
            before = t;
            let (scattered, scattering, extinction) = self.scattered_at(at, c, light);
            let step = extinction.map(|e| (-e * dt).exp());
            let kept = [0, 1, 2].map(|k| (1.0 - step[k]) / extinction[k].max(1e-12));
            found.light = plus(found.light, times(times(through, scattered), kept));
            found.transfer = plus(found.transfer, times(times(through, scattering), kept));
            through = times(through, step);
        }
        if ground {
            let end = plus(place, scale(direction, far));
            let reflected = times(through, self.reflected_at(end, light));
            found.light = plus(found.light, reflected);
        }
        found
    }

    /// At the place `at` of a march along a direction with the cosine `c` from the sun: the
    /// light scattered towards the viewer per unit of length, the scattering, and the
    /// extinction.
    fn scattered_at(&mut self, at: Rgb, c: f64, light: Light) -> (Rgb, Rgb, Rgb) {
        let length = dot(at, at).sqrt();
        let height = length - BOTTOM;
        let (rayleigh, mie, scattering, extinction) = media(height);
        let mu_sun = dot(at, self.sun) / length;
        let to_sun = transmittance(length, mu_sun);
        let scattered = match light {
            Light::Isotropic => scale(times(scattering, to_sun), 1.0 / (4.0 * PI)),
            Light::Full(_) => {
                let phases = plus(scale(rayleigh, rayleigh_phase(c)), [mie * mie_phase(c); 3]);
                let multiple = self.multiple_scattering(height, mu_sun);
                plus(times(phases, to_sun), times(scattering, multiple))
            }
        };
        (scattered, scattering, extinction)
    }

    /// The radiance of the ground at the place `end`: its albedo over pi times the light
    /// of the sun on it and, unless `light` is isotropic, of the sky.
    fn reflected_at(&self, end: Rgb, light: Light) -> Rgb {
        let length = dot(end, end).sqrt();
        let mu_sun = dot(end, self.sun) / length;
        let mut lit = scale(transmittance(length, mu_sun), mu_sun.max(0.0));
        if let Light::Full(sky) = light {
            lit = plus(lit, sky);
        }
        scale(lit, GROUND_ALBEDO / PI)
    }

    /// The light scattered more than once, read as the renderer reads its table: between the
    /// middles of the four nearest texels.
    fn multiple_scattering(&mut self, height: f64, mu_sun: f64) -> Rgb {
        let n = MULTIPLE_SIDE as f64;
        let x = ((mu_sun * 0.5 + 0.5) * n - 0.5).clamp(0.0, n - 1.0);
        let y = ((height / (TOP - BOTTOM)).clamp(0.0, 1.0) * n - 0.5).clamp(0.0, n - 1.0);
        let (i, j) = (x.floor() as usize, y.floor() as usize);
        let (i1, j1) = (
            (i + 1).min(MULTIPLE_SIDE - 1),
            (j + 1).min(MULTIPLE_SIDE - 1),
        );
        let (fx, fy) = (x - i as f64, y - j as f64);
        let row = |air: &mut Self, j| {
            let a = air.multiple_texel(i, j);
            let b = air.multiple_texel(i1, j);
            plus(scale(a, 1.0 - fx), scale(b, fx))
        };
        let (low, high) = (row(self, j), row(self, j1));
        plus(scale(low, 1.0 - fy), scale(high, fy))
    }

    /// A texel of the table of the light scattered more than once (Hillaire 2020, section
    /// 5.5), with 64 directions as there.
    fn multiple_texel(&mut self, i: usize, j: usize) -> Rgb {
        if let Some(&texel) = self.multiple.get(&(i, j)) {
            return texel;
        }
        let n = MULTIPLE_SIDE as f64;
        let mu_sun = ((i as f64 + 0.5) / n) * 2.0 - 1.0;
        let height = ((j as f64 + 0.5) / n * (TOP - BOTTOM)).max(0.002);
        let sun = [(1.0 - mu_sun * mu_sun).max(0.0).sqrt(), mu_sun, 0.0];
        let mut table = Self {
            sun,
            multiple: HashMap::new(),
            sky_on_ground: [0.0; 3],
        };
        let place = [0.0, BOTTOM + height, 0.0];
        let (mut second, mut transfer) = ([0.0; 3], [0.0; 3]);
        let side = 8;
        for k in 0..side * side {
            let u = ((k % side) as f64 + 0.5) / side as f64;
            let v = ((k / side) as f64 + 0.5) / side as f64;
            let phi = 2.0 * PI * u;
            let cos_theta = 1.0 - 2.0 * v;
            let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
            let direction = [phi.cos() * sin_theta, cos_theta, phi.sin() * sin_theta];
            let found = table.march(place, direction, 20, Light::Isotropic);
            second = plus(second, found.light);
            transfer = plus(transfer, found.transfer);
        }
        let count = (side * side) as f64;
        let texel = [0, 1, 2].map(|k| second[k] / count / (1.0 - transfer[k] / count));
        self.multiple.insert((i, j), texel);
        texel
    }
}
