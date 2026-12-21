//! Scratch measurement for the #765 study. Not part of the engine.
//! Usage: texrep <quality|timing> <textures dir> <output dir>

mod gpu;
mod metrics;
mod prep;

use gpu::{Gpu, Map, Params, Set};
use metrics::Pic;
use prep::Img;
use std::fmt::Write as _;
use std::path::Path;

const GRID: f32 = 3.464_101_6; // 2 sqrt(3) cells per repeat, as Deliot and Heitz (2019)

fn rock(g: &Gpu, dir: &Path) -> Set {
    let l = |n: &str, srgb| prep::load(&dir.join(format!("Rock051_1K-PNG_{n}.png")), srgb);
    let rough = l("Roughness", false);
    let metal = l("Metalness", false);
    let mut mr = rough.clone();
    for (p, m) in mr.px.iter_mut().zip(&metal.px) {
        *p = [p[0], m[0], 0.0, 1.0];
    }
    build(g, [(l("Color", true), true, 3), (mr, false, 2), (l("NormalGL", false), false, 0),
        (l("Color", true), true, 3), (l("AmbientOcclusion", false), false, 1)])
}

fn wood(g: &Gpu, dir: &Path) -> Set {
    let l = |n: &str, srgb| prep::load(&dir.join(format!("Wood051_1K-PNG_{n}.png")), srgb);
    let mut mr = l("Roughness", false);
    for p in mr.px.iter_mut() {
        *p = [p[0], 0.0, 0.0, 1.0];
    }
    let (w, h) = (mr.w, mr.h);
    build(g, [(l("Color", true), true, 3), (mr, false, 2), (l("NormalGL", false), false, 0),
        (l("Color", true), true, 3), (prep::solid(w, h, [1.0; 4]), false, 1)])
}

/// 64 by 64 repeat with a 24 by 24 light square (linear 0.8) on dark grey (0.2), as emission.
fn square_img() -> Img {
    let mut img = prep::solid(64, 64, [0.2, 0.2, 0.2, 1.0]);
    for y in 20..44 {
        for x in 20..44 {
            img.px[y * 64 + x] = [0.8, 0.8, 0.8, 1.0];
        }
    }
    img
}

fn flat_maps(emission: Img) -> [(Img, bool, usize); 5] {
    [(prep::solid(64, 64, [0.0, 0.0, 0.0, 1.0]), false, 3), (prep::solid(64, 64, [0.5, 0.0, 0.0, 1.0]), false, 2),
        (prep::solid(64, 64, [0.5, 0.5, 1.0, 1.0]), false, 0), (emission, false, 3),
        (prep::solid(64, 64, [1.0; 4]), false, 1)]
}

fn build(g: &Gpu, maps: [(Img, bool, usize); 5]) -> Set {
    let mut set = Set { maps: vec![], gauss: vec![], luts: vec![] };
    for (img, srgb, ch) in maps {
        let (m, extra) = g.prepare(img, srgb, ch);
        set.maps.push(m);
        if let Some((gm, lm)) = extra {
            set.gauss.push(gm);
            set.luts.push(lm);
        }
    }
    set
}

/// Emission map whose every mip level is one distinct colour.
fn mip_colour(g: &Gpu) -> Map {
    let colours = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0, 0.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0],
        [1.0, 1.0, 1.0]];
    let levels: Vec<Vec<u8>> = colours
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let n = (64usize >> i).max(1).pow(2);
            (0..n).flat_map(|_| [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]).collect()
        })
        .collect();
    g.upload(&levels, 64, 64, wgpu::TextureFormat::Rgba8Unorm, 4)
}

fn ortho(px: f32, w: f32, h: f32, var: f32, gamma: f32, out: f32, bias: f32) -> Params {
    Params { view: [0.0, px, w, h], cam: [0.0, 0.0, 0.0, bias], mode: [var, gamma, GRID, out], light: [0.3, 1.0, 0.2, 1.0] }
}

fn persp(w: f32, h: f32, var: f32, gamma: f32, out: f32, bias: f32) -> Params {
    let pitch = 40f32.to_radians();
    let tan = 30f32.to_radians().tan();
    Params {
        view: [1.0, 2.0, w, h],
        cam: [1.7, pitch, tan, bias],
        mode: [var, gamma, GRID, out],
        light: [0.5, 0.6, -0.4, 0.05],
    }
}

/// The candidates: name, variation mode, sharpening exponent.
const CANDS: [(&str, f32, f32); 7] = [("off", 0.0, 1.0), ("A g1", 1.0, 1.0), ("A g3", 1.0, 3.0), ("A g8", 1.0, 8.0), ("B", 2.0, 1.0), ("A g3 skip", 5.0, 3.0), ("A g8 skip", 5.0, 8.0)];

fn stats(log: &mut String, label: &str, pics: &[(&str, Pic)], w: usize, shift: usize) {
    let off = &pics[0].1;
    writeln!(log, "## {label} (shift {shift} px)").ok();
    writeln!(log, "cand | Dx | Dy | mean RGB | sd RGB | dmean max | sd ratio min | W1 max").ok();
    for (name, p) in pics {
        let dx = metrics::repeat_diff(p, w, w, shift, 0);
        let dy = metrics::repeat_diff(p, w, w, shift, 1);
        let (mut dm, mut sr, mut wd) = (0.0f64, f64::MAX, 0.0f64);
        let mut ms = String::new();
        let mut ss = String::new();
        for c in 0..3 {
            let (m, s) = metrics::mean_sd(p, c);
            let (m0, s0) = metrics::mean_sd(off, c);
            dm = dm.max((m - m0).abs());
            sr = sr.min(if s0 > 0.0 { s / s0 } else { 1.0 });
            wd = wd.max(metrics::w1(p, off, c));
            write!(ms, "{m:.4} ").ok();
            write!(ss, "{s:.4} ").ok();
        }
        writeln!(log, "{name} | {dx:.4} | {dy:.4} | {ms}| {ss}| {dm:.4} | {sr:.3} | {wd:.4}").ok();
    }
}

fn quality(g: &Gpu, dir: &Path, out: &Path) -> String {
    let mut log = String::new();
    let n = 1024.0;
    let sq = build(g, flat_maps(square_img()));
    let pics: Vec<(&str, Pic)> =
        CANDS.iter().map(|&(name, v, gm)| (name, g.render_f32(&sq, ortho(64.0, n, n, v, gm, 1.0, 0.0), v == 0.0))).collect();
    let (lo, hi) = metrics::min_max(&pics[0].1);
    writeln!(log, "square off: min {lo:.5} max {hi:.5} (texels 0.2, 0.8)").ok();
    stats(&mut log, "square, emission, 64 px per repeat", &pics, 1024, 64);
    let crop = |p: &Pic| -> Pic { (0..256).flat_map(|y| p[y * 1024..y * 1024 + 256].to_vec()).collect() };
    let crops: Vec<Pic> = [0usize, 2, 4, 6].iter().map(|&i| crop(&pics[i].1)).collect();
    metrics::save_png(&out.join("square-off-a3-b-a8s.png"), &crops.iter().collect::<Vec<_>>(), 256, 256, false);

    for (label, set) in [("rock", rock(g, dir)), ("wood", wood(g, dir))] {
        let pics: Vec<(&str, Pic)> = CANDS
            .iter()
            .map(|&(name, v, gm)| (name, g.render_f32(&set, ortho(256.0, n, n, v, gm, 2.0, 0.0), v == 0.0)))
            .collect();
        stats(&mut log, &format!("{label}, base colour, 256 px per repeat"), &pics, 1024, 256);
        let lit: Vec<Pic> =
            [0usize, 2, 4, 6].iter().map(|&i| g.render_f32(&set, persp(640.0, 360.0, CANDS[i].1, CANDS[i].2, 0.0, 0.0), i == 0)).collect();
        metrics::save_png(&out.join(format!("{label}-off-a3-b-a8s.png")), &lit.iter().collect::<Vec<_>>(), 640, 360, true);
        let mem = |v: &[Map]| v.iter().map(|m| m.bytes).sum::<u64>();
        writeln!(log, "{label} bytes: maps {} gauss {} luts {}", mem(&set.maps), mem(&set.gauss), mem(&set.luts)).ok();
    }

    // Boundaries: every mip level one colour, so any difference from off is a change of level.
    let mut mc = build(g, flat_maps(square_img()));
    mc.maps[3] = mip_colour(g);
    writeln!(log, "## boundaries: off vs A g3, per-level colours (max diff, pixels > 1/255)").ok();
    for (px, bias) in [(64.0, 0.0), (64.0, -1.0), (8.0, 0.0), (8.0, -1.0)] {
        let a = g.render_f32(&mc, ortho(px, n, n, 0.0, 1.0, 1.0, bias), true);
        let b = g.render_f32(&mc, ortho(px, n, n, 1.0, 3.0, 1.0, bias), false);
        let (d, c) = metrics::max_diff(&a, &b, 1.0 / 255.0);
        writeln!(log, "ortho {px} px/repeat bias {bias}: {d:.5} {c}").ok();
    }
    for bias in [0.0, -1.0] {
        let a = g.render_f32(&mc, persp(n, n, 0.0, 1.0, 1.0, bias), true);
        let b = g.render_f32(&mc, persp(n, n, 1.0, 3.0, 1.0, bias), false);
        let (d, c) = metrics::max_diff(&a, &b, 1.0 / 255.0);
        writeln!(log, "perspective bias {bias}: {d:.5} {c} of {}", a.len()).ok();
        if bias == 0.0 {
            metrics::save_png(&out.join("mip-levels-off-a3.png"), &[&a, &b], 1024, 1024, false);
        }
    }
    log
}

fn timing(g: &Gpu, dir: &Path) -> String {
    let set = rock(g, dir);
    let format = wgpu::TextureFormat::Rgba16Float;
    let (plain, full) = (g.pipeline(true, format), g.pipeline(false, format));
    let modes = [("off plain", 0.0, true), ("off flag", 0.0, false), ("A g3", 1.0, false), ("B", 2.0, false), ("diag grad x1", 3.0, false), ("diag A no offset", 4.0, false), ("A g3 skip", 5.0, false), ("A g8 skip", 5.0, false)];
    let mut log = String::new();
    let period = g.queue.get_timestamp_period() as f64;
    for (w, h) in [(1920u32, 1080u32), (3840, 2160)] {
        for scene in ["perspective", "ortho 1 texel/px"] {
            let target = g.target(w, h, format);
            let view = target.create_view(&Default::default());
            let groups: Vec<_> = modes
                .iter()
                .enumerate()
                .map(|(i, &(_, v, _))| {
                    let p = if scene == "perspective" {
                        persp(w as f32, h as f32, v, if i == 7 { 8.0 } else { 3.0 }, 0.0, 0.0)
                    } else {
                        ortho(1024.0, w as f32, h as f32, v, if i == 7 { 8.0 } else { 3.0 }, 0.0, 0.0)
                    };
                    g.set_params(i as u64, p);
                    g.bind(&set, i as u64)
                })
                .collect();
            let qs = g.device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("stamps"),
                ty: wgpu::QueryType::Timestamp,
                count: 16,
            });
            let resolve = g.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("resolve"),
                size: 128,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let read = g.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("read"),
                size: 128,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut times: Vec<Vec<f64>> = vec![vec![]; modes.len()];
            for round in 0..440usize {
                let mut enc = g.device.create_command_encoder(&Default::default());
                for k in 0..modes.len() {
                    let i = (k + round) % modes.len();
                    let pipe = if modes[i].2 { &plain } else { &full };
                    g.pass(&mut enc, &view, pipe, &groups[i], Some((&qs, 2 * i as u32)));
                }
                enc.resolve_query_set(&qs, 0..16, &resolve, 0);
                enc.copy_buffer_to_buffer(&resolve, 0, &read, 0, 128);
                g.queue.submit([enc.finish()]);
                let data = g.read(&read);
                let t: &[u64] = bytemuck::cast_slice(&data);
                if round >= 40 {
                    for i in 0..modes.len() {
                        times[i].push((t[2 * i + 1] - t[2 * i]) as f64 * period / 1e6);
                    }
                }
            }
            writeln!(log, "## {w}x{h} {scene}: ms median [p10 p90], paired median minus off plain").ok();
            for (i, (name, _, _)) in modes.iter().enumerate() {
                let d: Vec<f64> = times[i].iter().zip(&times[0]).map(|(a, b)| a - b).collect();
                writeln!(log, "{name} | {:.4} [{:.4} {:.4}] | {:+.4}", pct(&times[i], 0.5), pct(&times[i], 0.1),
                    pct(&times[i], 0.9), pct(&d, 0.5)).ok();
            }
        }
    }
    log
}

fn pct(v: &[f64], q: f64) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[((s.len() - 1) as f64 * q).round() as usize]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (what, dir, out) = (args[1].as_str(), Path::new(&args[2]), Path::new(&args[3]));
    std::fs::create_dir_all(out).expect("output dir");
    let g = Gpu::new();
    let log = match what {
        "quality" => quality(&g, dir, out),
        "timing" => timing(&g, dir),
        _ => panic!("quality or timing"),
    };
    print!("{log}");
    std::fs::write(out.join(format!("{what}.txt")), log).expect("log written");
}
