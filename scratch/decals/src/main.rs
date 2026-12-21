//! Prototype for the decal study (#818): time, coverage, memory and the steps in depth of two
//! candidates. Not part of the engine.
//!
//! `decals timing W H OUT`, `decals coverage W H OUT`, `decals steps OUT`, `decals cpu OUT`.

mod clusters;
mod gpu;
mod scene;
mod textures;

use clusters::{bin, Binned};
use gpu::{Gpu, Targets};
use scene::{Decal, GpuBoxToWorld, GpuDecal};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

const STORAGE: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE;

/// A decal set on the GPU, for both candidates.
struct Set {
    in_view: usize,
    entries: usize,
    group: wgpu::BindGroup,
    boxes: wgpu::BindGroup,
    count: u32,
}

fn upload_set(g: &Gpu, camera: &wgpu::Buffer, t: &Targets, binned: &Binned, drawn: Option<&[Decal]>) -> Set {
    let rows: Vec<GpuDecal> = binned.visible.iter().map(Decal::gpu).collect();
    let decals = g.buffer(&rows, STORAGE);
    let lists = g.buffer(&binned.lists, STORAGE);
    let group = g.decal_group(&decals, &lists);
    // Candidate A draws the decals in view, or all of `drawn` when given (no culling).
    let a: &[Decal] = drawn.unwrap_or(&binned.visible);
    let a_rows: Vec<GpuDecal> = a.iter().map(Decal::gpu).collect();
    let a_boxes: Vec<GpuBoxToWorld> = a.iter().map(Decal::gpu_box).collect();
    let boxes = g.box_group(camera, &g.buffer(&a_rows, STORAGE), &g.buffer(&a_boxes, STORAGE), t);
    Set { in_view: binned.visible.len(), entries: binned.entries, group, boxes, count: a.len() as u32 }
}

struct Mode {
    name: &'static str,
    gbuffer: usize,
    set: usize,
    /// Candidate A: (fixed derivatives).
    boxes: Option<bool>,
}

const MODES: [Mode; 8] = [
    Mode { name: "surfaces without decal code", gbuffer: 0, set: 0, boxes: None },
    Mode { name: "B, decal code, empty lists", gbuffer: 1, set: 0, boxes: None },
    Mode { name: "B, level set (100 in view, 9,900 behind)", gbuffer: 1, set: 1, boxes: None },
    Mode { name: "B, 1,000 in view", gbuffer: 1, set: 2, boxes: None },
    Mode { name: "A quad derivatives, level set", gbuffer: 0, set: 1, boxes: Some(false) },
    Mode { name: "A neighbour derivatives, level set", gbuffer: 0, set: 1, boxes: Some(true) },
    Mode { name: "A neighbour derivatives, 1,000 in view", gbuffer: 0, set: 2, boxes: Some(true) },
    Mode { name: "A, level set, all 10,000 boxes drawn", gbuffer: 0, set: 3, boxes: Some(true) },
];

fn corridor_sets(g: &Gpu, camera: &wgpu::Buffer, t: &Targets, cam: &scene::Camera) -> Vec<Set> {
    let aspect = t.w as f32 / t.h as f32;
    let mut level = scene::level_set();
    level.extend(scene::behind_set());
    let empty = bin(&[], cam, aspect);
    let lvl = bin(&level, cam, aspect);
    let thousand = bin(&scene::thousand_set(), cam, aspect);
    vec![
        upload_set(g, camera, t, &empty, None),
        upload_set(g, camera, t, &lvl, None),
        upload_set(g, camera, t, &thousand, None),
        upload_set(g, camera, t, &lvl, Some(&level)),
    ]
}

fn stats(v: &mut [f64]) -> (f64, f64, f64) {
    v.sort_by(|a, b| a.total_cmp(b));
    let q = |f: f64| v[((v.len() - 1) as f64 * f).round() as usize];
    (q(0.5), q(0.1), q(0.9))
}

fn timing(g: &Gpu, w: u32, h: u32, out: &Path) {
    let (boxes, cam) = scene::corridor();
    let camera = g.camera(&cam, w, h);
    let scene = g.scene_group(&camera, &boxes);
    let t = g.targets(w, h);
    let sets = corridor_sets(g, &camera, &t, &cam);
    let n = MODES.len() as u32;
    let qs = g.device.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: 6 * n });
    let size = 8 * 6 * n as u64;
    let resolve = g.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let read = g.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let period = g.queue.get_timestamp_period() as f64 * 1e-6;
    let (warm, frames) = (40, 400);
    // Per mode: surfaces, copies, boxes; and the added time against mode 0 in the same frame.
    let mut pass: Vec<[Vec<f64>; 3]> = (0..n).map(|_| [vec![], vec![], vec![]]).collect();
    let mut added: Vec<Vec<f64>> = vec![vec![]; n as usize];
    for frame in 0..warm + frames {
        let mut enc = g.device.create_command_encoder(&Default::default());
        for k in 0..n {
            let m = ((frame + k) % n) as usize;
            let mode = &MODES[m];
            let base = 6 * m as u32;
            let set = &sets[mode.set];
            g.gbuffer_pass(&mut enc, &t, mode.gbuffer, &scene, &set.group, Some((&qs, base)));
            if let Some(fixed) = mode.boxes {
                enc.write_timestamp(&qs, base + 2);
                g.copy_targets(&mut enc, &t);
                enc.write_timestamp(&qs, base + 3);
                g.box_pass(&mut enc, &t, fixed, &set.boxes, set.count, Some((&qs, base + 4)));
            }
        }
        enc.resolve_query_set(&qs, 0..6 * n, &resolve, 0);
        enc.copy_buffer_to_buffer(&resolve, 0, &read, 0, size);
        g.queue.submit([enc.finish()]);
        let data = g.read(&read);
        if frame < warm {
            continue;
        }
        let ts: &[u64] = bytemuck::cast_slice(&data);
        let span = |i: usize| ts[i + 1].wrapping_sub(ts[i]) as f64 * period;
        let plain = span(0);
        for (m, mode) in MODES.iter().enumerate() {
            let b = 6 * m;
            let s = span(b);
            pass[m][0].push(s);
            let mut extra = s - plain;
            if mode.boxes.is_some() {
                let (c, x) = (span(b + 2), span(b + 4));
                pass[m][1].push(c);
                pass[m][2].push(x);
                extra = c + x;
            }
            added[m].push(extra);
        }
    }
    let mut s = format!("{w} x {h}, {warm} frames of warm-up, {frames} measured, modes in rotated order, ms\n");
    s += "mode | in view | surfaces pass median | copies median | boxes median | added median (p10, p90)\n";
    for (m, mode) in MODES.iter().enumerate() {
        let (sm, _, _) = stats(&mut pass[m][0]);
        let (cm, xm) = if mode.boxes.is_some() { (stats(&mut pass[m][1]).0, stats(&mut pass[m][2]).0) } else { (f64::NAN, f64::NAN) };
        let (am, a10, a90) = stats(&mut added[m]);
        let _ = writeln!(s, "{} | {} | {sm:.3} | {cm:.3} | {xm:.3} | {am:+.3} ({a10:+.3}, {a90:+.3})", mode.name, sets[mode.set].in_view);
    }
    println!("{s}");
    std::fs::write(out.join(format!("timing-{w}x{h}.txt")), s).expect("write");
}

fn half(bits: u16) -> f32 {
    let (s, e, m) = ((bits >> 15) as u32, ((bits >> 10) & 0x1f) as u32, (bits & 0x3ff) as u32);
    let v = if e == 0 { m as f32 / 1024.0 * 2f32.powi(-14) } else { (1.0 + m as f32 / 1024.0) * 2f32.powi(e as i32 - 15) };
    if s == 1 { -v } else { v }
}

fn emissive(g: &Gpu, t: &Targets) -> Vec<[f32; 4]> {
    let raw = g.read_texture(&t.g[3].0, 8);
    raw.chunks_exact(8)
        .map(|c| {
            let h = |i: usize| half(u16::from_le_bytes([c[2 * i], c[2 * i + 1]]));
            [h(0), h(1), h(2), h(3)]
        })
        .collect()
}

fn picture(g: &Gpu, t: &Targets) -> Vec<u8> {
    g.read_texture(&t.picture.0, 4)
}

fn save(t: &Targets, px: &[u8], path: PathBuf) {
    image::save_buffer(path, px, t.w, t.h, image::ExtendedColorType::Rgba8).expect("save");
}

/// Draws one way into the targets and lights it.
fn draw(g: &Gpu, t: &Targets, camera: &wgpu::Buffer, scene: &(wgpu::BindGroup, u32), mode: usize, set: &Set, boxes: Option<bool>) {
    let mut enc = g.device.create_command_encoder(&Default::default());
    g.gbuffer_pass(&mut enc, t, mode, scene, &set.group, None);
    if let Some(fixed) = boxes {
        g.copy_targets(&mut enc, t);
        g.box_pass(&mut enc, t, fixed, &set.boxes, set.count, None);
    }
    g.shade_pass(&mut enc, t, &g.shade_group(camera, t));
    g.queue.submit([enc.finish()]);
}

fn differs(a: &[u8], b: &[u8], i: usize) -> bool {
    (0..3).any(|c| (a[4 * i + c] as i32 - b[4 * i + c] as i32).abs() > 8)
}

fn coverage(g: &Gpu, w: u32, h: u32, out: &Path) {
    let (boxes, cam) = scene::corridor();
    let camera = g.camera(&cam, w, h);
    let scene = g.scene_group(&camera, &boxes);
    let t = g.targets(w, h);
    let sets = corridor_sets(g, &camera, &t, &cam);
    let mut s = format!("{w} x {h}: coverage of the decal sets, from the counts of mode 3\n");
    s += "set | in view | list entries | pixels with a decal (% of surface pixels) | decals per covered pixel (mean, max) | list length per surface pixel (mean, max)\n";
    for (k, name) in [(1, "level set"), (2, "1,000 in view")] {
        draw(g, &t, &camera, &scene, 3, &sets[k], None);
        let e = emissive(g, &t);
        draw(g, &t, &camera, &scene, 0, &sets[k], None);
        let depth_any = e.len();
        let covered: Vec<f32> = e.iter().map(|p| p[0]).filter(|h| *h > 0.0).collect();
        let lists: Vec<f32> = e.iter().map(|p| p[1]).collect();
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
        let max = |v: &[f32]| v.iter().copied().fold(0.0, f32::max);
        let _ = writeln!(
            s,
            "{name} | {} | {} | {:.1} | {:.2}, {} | {:.2}, {}",
            sets[k].in_view,
            sets[k].entries,
            100.0 * covered.len() as f32 / depth_any as f32,
            mean(&covered),
            max(&covered),
            mean(&lists),
            max(&lists)
        );
    }
    // Pictures: without decals, B and A with the level set, and the pixels where B and A differ.
    draw(g, &t, &camera, &scene, 0, &sets[0], None);
    let none = picture(g, &t);
    save(&t, &none, out.join(format!("corridor-none-{w}.png")));
    draw(g, &t, &camera, &scene, 1, &sets[1], None);
    let b = picture(g, &t);
    save(&t, &b, out.join(format!("corridor-b-{w}.png")));
    draw(g, &t, &camera, &scene, 0, &sets[1], Some(true));
    let a = picture(g, &t);
    save(&t, &a, out.join(format!("corridor-a-{w}.png")));
    let n = (w * h) as usize;
    let ab = (0..n).filter(|&i| differs(&a, &b, i)).count();
    let changed = (0..n).filter(|&i| differs(&none, &b, i)).count();
    let _ = writeln!(s, "level set: {changed} pixels changed by B against no decals; A and B differ in {ab} pixels ({:.2}% of those)", 100.0 * ab as f64 / changed.max(1) as f64);
    println!("{s}");
    std::fs::write(out.join(format!("coverage-{w}x{h}.txt")), s).expect("write");
}

fn steps(g: &Gpu, out: &Path) {
    let (w, h) = (1920, 1080);
    let (boxes, cam, decal) = scene::steps();
    let camera = g.camera(&cam, w, h);
    let scene = g.scene_group(&camera, &boxes);
    let t = g.targets(w, h);
    let binned = bin(&[decal], &cam, w as f32 / h as f32);
    let set = upload_set(g, &camera, &t, &binned, None);
    draw(g, &t, &camera, &scene, 4, &set, None);
    let mask = emissive(g, &t);
    draw(g, &t, &camera, &scene, 2, &set, None);
    let reference = picture(g, &t);
    save(&t, &reference, out.join("steps-reference.png"));
    let (wi, hi) = (w as i32, h as i32);
    let at = |x: i32, y: i32| mask[(y.clamp(0, hi - 1) * wi + x.clamp(0, wi - 1)) as usize];
    let inside: Vec<bool> = mask.iter().map(|p| p[0] > 0.5).collect();
    let band: Vec<bool> = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            let d = at(x, y)[1];
            inside[i as usize] && (0..9).any(|k| (at(x + k % 3 - 1, y + k / 3 - 1)[1] - d).abs() > 0.2)
        })
        .collect();
    let (n_in, n_band) = (inside.iter().filter(|v| **v).count(), band.iter().filter(|v| **v).count());
    let mut s = format!("steps, {w} x {h}: {n_in} pixels in the box, {n_band} within one pixel of a step in depth\n");
    s += "way | differ in the box (%) | differ at the steps (%)\n";
    for (name, mode, boxes, file) in [
        ("B (lists of the blocks)", 1, None, "steps-b.png"),
        ("A, quad derivatives", 0, Some(false), "steps-a-quad.png"),
        ("A, neighbour derivatives", 0, Some(true), "steps-a-neighbour.png"),
    ] {
        draw(g, &t, &camera, &scene, mode, &set, boxes);
        let p = picture(g, &t);
        save(&t, &p, out.join(file));
        let d_in = (0..inside.len()).filter(|&i| inside[i] && differs(&p, &reference, i)).count();
        let d_band = (0..band.len()).filter(|&i| band[i] && differs(&p, &reference, i)).count();
        let _ = writeln!(s, "{name} | {d_in} ({:.2}) | {d_band} ({:.2})", 100.0 * d_in as f64 / n_in as f64, 100.0 * d_band as f64 / n_band.max(1) as f64);
    }
    println!("{s}");
    std::fs::write(out.join("steps.txt"), s).expect("write");
}

fn cpu(out: &Path) {
    let (_, cam) = scene::corridor();
    let aspect = 16.0 / 9.0;
    let mut level = scene::level_set();
    level.extend(scene::behind_set());
    let thousand = scene::thousand_set();
    let mut s = String::from("CPU: culling and sorting into the blocks, median of 51 runs, one thread\n");
    s += "set | total | in view | list entries | list bytes | rows bytes (144 per decal in view) | ms\n";
    for (name, set) in [("level set", &level), ("1,000 in view", &thousand), ("level set without the 9,900 behind", &scene::level_set())] {
        let mut times = vec![];
        let mut last = None;
        for _ in 0..51 {
            let start = Instant::now();
            let b = bin(set, &cam, aspect);
            times.push(start.elapsed().as_secs_f64() * 1e3);
            last = Some(b);
        }
        let b = last.expect("ran");
        let (med, _, _) = stats(&mut times);
        let list_bytes = 4 * b.lists.len();
        let _ = writeln!(s, "{name} | {} | {} | {} | {list_bytes} | {} | {med:.3}", set.len(), b.visible.len(), b.entries, 144 * b.visible.len());
    }
    let _ = writeln!(s, "sizes: GpuDecal {} bytes, GpuBoxToWorld {} bytes", std::mem::size_of::<GpuDecal>(), std::mem::size_of::<GpuBoxToWorld>());
    for (w, h) in [(1920u64, 1080u64), (3840, 2160)] {
        let _ = writeln!(s, "copies of normals, reflectance and base colour that A reads at {w} x {h}: {:.1} MB", (w * h * (8 + 4 + 4)) as f64 / 1e6);
    }
    println!("{s}");
    std::fs::write(out.join("cpu.txt"), s).expect("write");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let assets = PathBuf::from(std::env::var("ASSETS").unwrap_or_else(|_| "../../assets/textures".into()));
    let arg = |i: usize| args.get(i).cloned().unwrap_or_default();
    match arg(1).as_str() {
        "cpu" => cpu(Path::new(&arg(2))),
        cmd => {
            let g = Gpu::new(&assets);
            let _ = writeln!(String::new(), "decal maps: {} bytes", g.decal_bytes);
            eprintln!("decal maps (4 layers of 512^2, three arrays, mips): {} bytes", g.decal_bytes);
            match cmd {
                "timing" => timing(&g, arg(2).parse().expect("w"), arg(3).parse().expect("h"), Path::new(&arg(4))),
                "coverage" => coverage(&g, arg(2).parse().expect("w"), arg(3).parse().expect("h"), Path::new(&arg(4))),
                "steps" => steps(&g, Path::new(&arg(2))),
                _ => eprintln!("usage: decals timing|coverage W H OUT, decals steps OUT, decals cpu OUT"),
            }
        }
    }
}
