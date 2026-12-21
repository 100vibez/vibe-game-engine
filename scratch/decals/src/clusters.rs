//! Sorts decals into the blocks of the view, as the engine sorts lamps: 16 columns, 9 rows,
//! 24 slices that grow with the distance, lists made on the CPU.

use crate::scene::{frustum, in_frustum, Camera, Decal};
use glam::{Mat4, Vec3, Vec4Swizzles};

pub const COLUMNS: u32 = 16;
pub const ROWS: u32 = 9;
pub const SLICES: u32 = 24;
pub const FIRST: f32 = 0.5;
pub const CLUSTERS: usize = (COLUMNS * ROWS * SLICES) as usize;

pub fn slices_per_log(far: f32) -> f32 {
    (SLICES - 1) as f32 / (far / FIRST).ln()
}

fn slice(z: f32, spl: f32) -> u32 {
    if z < FIRST {
        return 0;
    }
    (1 + ((z / FIRST).ln() * spl) as u32).min(SLICES - 1)
}

/// The decals in view, in their order, and the lists: for each block its first entry and
/// count, then the entries (indices into the decals in view).
pub struct Binned {
    pub visible: Vec<Decal>,
    pub lists: Vec<u32>,
    pub entries: usize,
}

pub fn bin(decals: &[Decal], cam: &Camera, aspect: f32) -> Binned {
    let view = cam.view();
    let proj = cam.proj(aspect);
    let planes = frustum(proj * view);
    let mut visible: Vec<Decal> =
        decals.iter().filter(|d| in_frustum(&planes, d.center, d.radius())).copied().collect();
    visible.sort_by_key(|d| d.order);
    let spl = slices_per_log(cam.far);
    let mut cells: Vec<Vec<u32>> = vec![Vec::new(); CLUSTERS];
    for (i, d) in visible.iter().enumerate() {
        let (c0, c1, r0, r1, s0, s1) = extent(d, &view, &proj, cam, spl);
        for s in s0..=s1 {
            for r in r0..=r1 {
                for c in c0..=c1 {
                    cells[((s * ROWS + r) * COLUMNS + c) as usize].push(i as u32);
                }
            }
        }
    }
    let mut lists = vec![0u32; 2 * CLUSTERS];
    let mut entries = 0;
    for (k, cell) in cells.iter().enumerate() {
        lists[2 * k] = (2 * CLUSTERS + entries) as u32;
        lists[2 * k + 1] = cell.len() as u32;
        entries += cell.len();
    }
    for cell in &cells {
        lists.extend_from_slice(cell);
    }
    Binned { visible, lists, entries }
}

/// Columns, rows and slices that a decal's bounding sphere may touch.
fn extent(d: &Decal, view: &Mat4, proj: &Mat4, cam: &Camera, spl: f32) -> (u32, u32, u32, u32, u32, u32) {
    let c = view.transform_point3(d.center);
    let r = d.radius();
    let (zmin, zmax) = (-c.z - r, -c.z + r);
    let (s0, s1) = (slice(zmin.max(cam.near), spl), slice(zmax, spl));
    if zmin <= cam.near {
        return (0, COLUMNS - 1, 0, ROWS - 1, s0, s1);
    }
    let (mut lo, mut hi) = (glam::Vec2::splat(f32::MAX), glam::Vec2::splat(f32::MIN));
    for i in 0..8 {
        let o = Vec3::new(
            if i & 1 == 0 { -r } else { r },
            if i & 2 == 0 { -r } else { r },
            if i & 4 == 0 { -r } else { r },
        );
        let p = *proj * (c + o).extend(1.0);
        let ndc = p.xy() / p.w;
        lo = lo.min(ndc);
        hi = hi.max(ndc);
    }
    let col = |x: f32| (((x + 1.0) * 0.5 * COLUMNS as f32).floor().clamp(0.0, (COLUMNS - 1) as f32)) as u32;
    let row = |y: f32| (((1.0 - y) * 0.5 * ROWS as f32).floor().clamp(0.0, (ROWS - 1) as f32)) as u32;
    (col(lo.x), col(hi.x), row(hi.y), row(lo.y), s0, s1)
}
