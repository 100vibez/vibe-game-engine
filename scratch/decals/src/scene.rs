//! The scenes, the camera, the decal sets and their GPU rows.

use glam::{Mat4, Vec3, Vec4};

/// An axis-aligned box of the scene: centre and half size.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuBox {
    pub center: [f32; 4],
    pub half: [f32; 4],
}

pub fn gbox(center: Vec3, size: Vec3) -> GpuBox {
    GpuBox { center: center.extend(0.0).into(), half: (size * 0.5).extend(0.0).into() }
}

/// The row of a decal that the surface shader (B) and the box pass (A) read: 144 bytes.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuDecal {
    /// Rows of world to box.
    pub r: [[f32; 4]; 3],
    /// Box x in the world, w = cosine where the angle fade reaches zero.
    pub ax: [f32; 4],
    /// Box +y in the world, w = cosine up to which the angle fade is full.
    pub ay: [f32; 4],
    /// Box z in the world, w = opacity.
    pub az: [f32; 4],
    pub color: [f32; 4],
    /// Fade along the axis, fade across, normal scale, roughness factor.
    pub params: [f32; 4],
    /// Layer, channel mask, order, metallic factor bits.
    pub misc: [u32; 4],
}

/// Rows of box to world, for the boxes that candidate A draws: 48 bytes.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuBoxToWorld {
    pub r: [[f32; 4]; 3],
}

pub const ALL_CHANNELS: u32 = 15;

#[derive(Clone, Copy)]
pub struct Decal {
    pub center: Vec3,
    /// Unit axes of the box in the world: x, +y (back towards where the projection starts), z.
    pub axes: [Vec3; 3],
    pub size: Vec3,
    pub layer: u32,
    pub mask: u32,
    pub opacity: f32,
    pub order: u32,
}

impl Decal {
    pub fn box_to_world(&self) -> Mat4 {
        let [x, y, z] = self.axes;
        Mat4::from_cols(
            (x * self.size.x).extend(0.0),
            (y * self.size.y).extend(0.0),
            (z * self.size.z).extend(0.0),
            self.center.extend(1.0),
        )
    }

    pub fn radius(&self) -> f32 {
        0.5 * self.size.length()
    }

    pub fn gpu(&self) -> GpuDecal {
        let inv = self.box_to_world().inverse();
        let row = |i| -> [f32; 4] { inv.row(i).into() };
        let [x, y, z] = self.axes;
        let (full, zero) = (60f32.to_radians().cos(), 80f32.to_radians().cos());
        GpuDecal {
            r: [row(0), row(1), row(2)],
            ax: x.extend(zero).into(),
            ay: y.extend(full).into(),
            az: z.extend(self.opacity).into(),
            color: [1.0; 4],
            params: [0.1, 0.05, 1.0, 1.0],
            misc: [self.layer, self.mask, self.order, 0f32.to_bits()],
        }
    }

    pub fn gpu_box(&self) -> GpuBoxToWorld {
        let m = self.box_to_world();
        let row = |i| -> [f32; 4] { m.row(i).into() };
        GpuBoxToWorld { r: [row(0), row(1), row(2)] }
    }
}

pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

impl Camera {
    pub fn view(&self) -> Mat4 {
        Mat4::look_at_rh(self.eye, self.target, Vec3::Y)
    }
    pub fn proj(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh(self.fov_y, aspect, self.near, self.far)
    }
    pub fn forward(&self) -> Vec3 {
        (self.target - self.eye).normalize()
    }
}

/// The level: a corridor 10 m wide and 64 m long with walls 4 m high and crates.
pub fn corridor() -> (Vec<GpuBox>, Camera) {
    let mut b = vec![
        gbox(Vec3::new(0.0, -0.05, -30.0), Vec3::new(10.0, 0.1, 64.0)),
        gbox(Vec3::new(-5.1, 2.0, -30.0), Vec3::new(0.2, 4.0, 64.0)),
        gbox(Vec3::new(5.1, 2.0, -30.0), Vec3::new(0.2, 4.0, 64.0)),
        gbox(Vec3::new(0.0, 2.0, -62.1), Vec3::new(10.4, 4.0, 0.2)),
    ];
    for (x, z, s) in [(-3.0, -6.0, 1.0), (2.5, -10.0, 1.0), (-2.0, -16.0, 1.2), (3.0, -22.0, 1.5), (-3.2, -30.0, 1.0)] {
        b.push(gbox(Vec3::new(x, s * 0.5, z), Vec3::splat(s)));
    }
    let cam = Camera { eye: Vec3::new(0.0, 1.7, 0.0), target: Vec3::new(0.0, 1.2, -20.0), fov_y: 60f32.to_radians(), near: 0.1, far: 100.0 };
    (b, cam)
}

/// The fixture of the steps: a crate on a floor, seen from above at an angle.
pub fn steps() -> (Vec<GpuBox>, Camera, Decal) {
    let b = vec![
        gbox(Vec3::new(0.0, -0.05, 0.0), Vec3::new(20.0, 0.1, 20.0)),
        gbox(Vec3::new(0.0, 0.5, 0.0), Vec3::splat(1.0)),
    ];
    let cam = Camera { eye: Vec3::new(2.6, 3.2, 2.6), target: Vec3::new(0.0, 0.3, 0.0), fov_y: 50f32.to_radians(), near: 0.1, far: 100.0 };
    let d = Decal {
        center: Vec3::new(0.0, 0.75, 0.0),
        axes: [Vec3::X, Vec3::Y, Vec3::Z],
        size: Vec3::new(3.0, 2.0, 3.0),
        layer: 3,
        mask: ALL_CHANNELS,
        opacity: 1.0,
        order: 0,
    };
    (b, cam, d)
}

/// A small deterministic generator.
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

fn on_floor(c: Vec3, size: Vec3, layer: u32, order: u32) -> Decal {
    Decal { center: c, axes: [Vec3::X, Vec3::Y, Vec3::Z], size, layer, mask: ALL_CHANNELS, opacity: 1.0, order }
}

/// On a wall whose face looks along `out` (±x): box +y = out, box x along the wall (z), box z up... (−y).
fn on_wall(c: Vec3, out: f32, along: f32, height: f32, layer: u32, order: u32) -> Decal {
    let y = Vec3::new(out, 0.0, 0.0);
    let z = Vec3::NEG_Y;
    let x = y.cross(z).normalize();
    Decal { center: c, axes: [x, y, z], size: Vec3::new(along, 0.6, height), layer, mask: ALL_CHANNELS, opacity: 1.0, order }
}

/// 100 decals in view, placed as a level places them: dirt at the base of the walls, stains,
/// wear along the walk, cracks.
pub fn level_set() -> Vec<Decal> {
    let mut v = Vec::new();
    let mut rng = Rng::new(7);
    for i in 0..19 {
        let z = -2.0 - 3.0 * i as f32;
        v.push(on_wall(Vec3::new(-5.0, 0.4, z), 1.0, 2.8, 0.8, 0, 0));
        v.push(on_wall(Vec3::new(5.0, 0.4, z - 1.5), -1.0, 2.8, 0.8, 0, 0));
    }
    for _ in 0..22 {
        let c = Vec3::new(rng.range(-4.0, 4.0), 0.0, rng.range(-50.0, -3.0));
        let s = rng.range(1.0, 2.0);
        v.push(on_floor(c, Vec3::new(s, 0.5, s), 1, 1));
    }
    for i in 0..20 {
        let c = Vec3::new(rng.range(-0.8, 0.8), 0.0, -3.0 - 2.6 * i as f32);
        v.push(on_floor(c, Vec3::new(1.2, 0.5, 3.0), 2, 2));
    }
    for i in 0..20 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let c = Vec3::new(5.0 * side, rng.range(1.5, 3.0), rng.range(-55.0, -4.0));
        v.push(on_wall(c, -side, 1.0, 1.0, 2, 3));
    }
    v
}

/// 1,000 decals in view, at random on the floor and the walls, 0.5 to 1.5 m.
pub fn thousand_set() -> Vec<Decal> {
    let mut rng = Rng::new(11);
    (0..1000)
        .map(|i| {
            let s = rng.range(0.5, 1.5);
            let layer = i % 3;
            if i % 5 < 3 {
                let c = Vec3::new(rng.range(-4.5, 4.5), 0.0, rng.range(-55.0, -3.0));
                on_floor(c, Vec3::new(s, 0.5, s), layer, (i % 4) as u32)
            } else {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let c = Vec3::new(5.0 * side, rng.range(0.3, 3.7), rng.range(-55.0, -3.0));
                on_wall(c, -side, s, s, layer, (i % 4) as u32)
            }
        })
        .collect()
}

/// 9,900 decals behind the camera, outside its view.
pub fn behind_set() -> Vec<Decal> {
    let mut rng = Rng::new(13);
    (0..9900)
        .map(|_| {
            let c = Vec3::new(rng.range(-4.5, 4.5), 0.0, rng.range(3.0, 200.0));
            let s = rng.range(0.5, 2.0);
            on_floor(c, Vec3::new(s, 0.5, s), 1, 1)
        })
        .collect()
}

/// The six planes of a view, as (normal, distance), inside where dot >= 0.
pub fn frustum(view_proj: Mat4) -> [Vec4; 6] {
    let r = |i| view_proj.row(i);
    let planes = [r(3) + r(0), r(3) - r(0), r(3) + r(1), r(3) - r(1), r(2), r(3) - r(2)];
    planes.map(|p| p / p.truncate().length())
}

pub fn in_frustum(planes: &[Vec4; 6], c: Vec3, radius: f32) -> bool {
    planes.iter().all(|p| p.truncate().dot(c) + p.w >= -radius)
}
