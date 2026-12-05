//! Study program for issue #178: ways to gather indirect light with rays, and denoisers.
//! Not engine code.
mod gpu;
mod scene;
#[allow(dead_code)]
#[path = "/Users/gpan/Developer/Projects/vibe-game-engine-178/tools/reference/src/flip.rs"]
mod flip;

use glam::*;
use gpu::*;

type Pic = Vec<[f32; 4]>;

fn lum(p: &[f32; 4]) -> f32 {
    0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
}

/// Brightness of the test as a part of the reference, and the mean difference as a part of the light.
fn diff(r: &Pic, t: &Pic) -> (f64, f64) {
    let (mut light, mut tl, mut d) = (0.0f64, 0.0f64, 0.0f64);
    for (a, b) in r.iter().zip(t).filter(|(a, _)| a[3] > 0.5) {
        for k in 0..3 {
            light += a[k] as f64;
            tl += b[k] as f64;
            d += (a[k] - b[k]).abs() as f64;
        }
    }
    (tl / light, d / light)
}

/// The same difference after averaging blocks of 16 x 16 pixels, which removes most of the noise.
fn block_diff(r: &Pic, t: &Pic, w: usize) -> f64 {
    let h = r.len() / w;
    let (bw, bh) = (w / 16, h / 16);
    let fold = |p: &Pic| {
        let mut o = vec![[0.0f32; 4]; bw * bh];
        for y in 0..bh * 16 {
            for x in 0..bw * 16 {
                let s = p[y * w + x];
                let d = &mut o[(y / 16) * bw + x / 16];
                for k in 0..3 {
                    d[k] += s[k] / 256.0;
                }
                d[3] = 1.0;
            }
        }
        o
    };
    diff(&fold(r), &fold(t)).1
}

fn flip_of(r: &Pic, t: &Pic, w: usize) -> f32 {
    let pic = |p: &Pic| flip::Picture { width: w, pixels: p.iter().map(|c| [c[0], c[1], c[2]]).collect() };
    let mut l: Vec<f32> = r.iter().filter(|p| p[3] > 0.5).map(lum).collect();
    let mean = l.iter().sum::<f32>() / l.len() as f32;
    l.retain(|v| *v > 0.01 * mean);
    l.sort_by(f32::total_cmp);
    let e = flip::Exposures::from_light(*l.last().unwrap(), l[l.len() / 2]);
    let f = flip::hdr(&pic(r), &pic(t), e);
    let (mut s, mut n) = (0.0, 0.0);
    for (v, p) in f.iter().zip(r) {
        if p[3] > 0.5 {
            s += *v;
            n += 1.0;
        }
    }
    s / n
}

/// How much a still picture changes from frame to frame: the average deviation of a pixel, as a part of the light.
fn flicker(frames: &[Vec<f32>]) -> f64 {
    let n = frames.len() as f64;
    let (mut dev, mut light) = (0.0f64, 0.0f64);
    for i in 0..frames[0].len() {
        let m = frames.iter().map(|f| f[i] as f64).sum::<f64>() / n;
        let v = frames.iter().map(|f| (f[i] as f64 - m).powi(2)).sum::<f64>() / n;
        dev += v.sqrt();
        light += m;
    }
    dev / light
}

fn save(p: &Pic, size: [u32; 2], expo: f32, path: &str) {
    let enc = |v: f32| {
        let c = (v * expo).clamp(0.0, 1.0);
        ((if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8
    };
    let mut img = image::RgbImage::new(size[0], size[1]);
    for (i, px) in img.pixels_mut().enumerate() {
        *px = image::Rgb([enc(p[i][0]), enc(p[i][1]), enc(p[i][2])]);
    }
    img.save(path).unwrap();
}

fn mean_light(p: &Pic) -> f32 {
    p.iter().map(lum).sum::<f32>() / p.len() as f32
}

fn average(a: &Pic, b: &Pic) -> Pic {
    a.iter().zip(b).map(|(x, y)| [(x[0] + y[0]) * 0.5, (x[1] + y[1]) * 0.5, (x[2] + y[2]) * 0.5, x[3]]).collect()
}

/// The reference for a view: all light, and the indirect light alone. Also says how noisy it still is.
/// Kept in a file, because it takes minutes.
fn reference(g: &mut Gpu, cam: Cam, sun: Vec4, rounds: u32, key: &str) -> (Pic, Pic, f64) {
    let file = format!("{}/cache-{key}-{rounds}.bin", g.out);
    let n = (g.full[0] * g.full[1]) as usize;
    if let Ok(b) = std::fs::read(&file) {
        if b.len() == n * 32 + 8 {
            let v: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(&b[8..]);
            return (v[..n].to_vec(), v[n..].to_vec(), f64::from_le_bytes(b[..8].try_into().unwrap()));
        }
    }
    eprintln!("reference {key}: {rounds} rounds");
    g.reference(cam, sun, rounds, 100_000);
    let (a0, a1) = (g.picture(0), g.picture(1));
    g.reference(cam, sun, rounds, 200_000);
    let (b0, b1) = (g.picture(0), g.picture(1));
    let noise = diff(&a1, &b1).1 / 2.0;
    let (rf, ri) = (average(&a0, &b0), average(&a1, &b1));
    let mut b = noise.to_le_bytes().to_vec();
    b.extend_from_slice(bytemuck::cast_slice(&rf));
    b.extend_from_slice(bytemuck::cast_slice(&ri));
    std::fs::write(&file, b).unwrap();
    (rf, ri, noise)
}

/// The pixels where the indirect light of the reference changes fastest: the edges of its shadows, and corners.
fn edges(ri: &Pic, w: usize) -> Vec<bool> {
    let h = ri.len() / w;
    let l: Vec<f32> = ri.iter().map(lum).collect();
    let mut s = vec![0.0f32; l.len()];
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            let mut a = 0.0;
            for dy in 0..5 {
                for dx in 0..5 {
                    a += l[(y + dy - 2) * w + x + dx - 2];
                }
            }
            s[y * w + x] = a / 25.0;
        }
    }
    let mut gr = vec![0.0f32; l.len()];
    for y in 3..h - 3 {
        for x in 3..w - 3 {
            let i = y * w + x;
            let (gx, gy) = (s[i + 2] - s[i - 2], s[i + 2 * w] - s[i - 2 * w]);
            gr[i] = (gx * gx + gy * gy).sqrt() / (s[i] + 1e-4);
        }
    }
    let mut sorted: Vec<f32> = gr.iter().zip(ri).filter(|(_, p)| p[3] > 0.5).map(|(g, _)| *g).collect();
    sorted.sort_by(f32::total_cmp);
    let limit = sorted[sorted.len() * 9 / 10];
    gr.iter().zip(ri).map(|(g, p)| p[3] > 0.5 && *g >= limit).collect()
}

fn masked_diff(r: &Pic, t: &Pic, mask: &[bool]) -> f64 {
    let (mut light, mut d) = (0.0f64, 0.0f64);
    for ((a, b), _) in r.iter().zip(t).zip(mask).filter(|(_, m)| **m) {
        for k in 0..3 {
            light += a[k] as f64;
            d += (a[k] - b[k]).abs() as f64;
        }
    }
    d / light
}

/// Averages of blocks of 16 x 16 pixels.
fn blocks(l: &[f32], w: usize) -> Vec<f32> {
    let h = l.len() / w;
    let (bw, bh) = (w / 16, h / 16);
    let mut o = vec![0.0f32; bw * bh];
    for y in 0..bh * 16 {
        for x in 0..bw * 16 {
            o[(y / 16) * bw + x / 16] += l[y * w + x] / 256.0;
        }
    }
    o
}

const fn cfg(name: &'static str, gather: Gather, denoise: Denoise, half: bool) -> Cfg {
    Cfg { name, gather, denoise, half, spatial: 2 }
}
const CFGS: [Cfg; 10] = [
    cfg("probes in a grid, settled", Gather::Probes, Denoise::None, false),
    cfg("rays + SVGF", Gather::Pixel, Denoise::Svgf(0.2), false),
    cfg("ReSTIR GI + SVGF", Gather::Restir, Denoise::Svgf(0.2), false),
    cfg("ReSTIR GI at half size + SVGF", Gather::Restir, Denoise::Svgf(0.2), true),
    cfg("rays + recurrent blur", Gather::Pixel, Denoise::Recurrent, false),
    cfg("ReSTIR GI + recurrent blur", Gather::Restir, Denoise::Recurrent, false),
    cfg("ReSTIR GI at half size + recurrent blur", Gather::Restir, Denoise::Recurrent, true),
    cfg("probes on the screen, 16 px", Gather::Screen(16), Denoise::None, false),
    cfg("probes on the screen, 16 px, short rays", Gather::Screen(16), Denoise::Temporal, false),
    cfg("probes on the screen, 8 px, short rays", Gather::Screen(8), Denoise::Temporal, false),
];

struct View {
    name: &'static str,
    cam: Cam,
    sun: Vec4,
    sun2: Vec4,
    rounds: u32,
}

fn slug(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect()
}

fn still(g: &mut Gpu, v: &View, out: &str, log: &mut String) {
    let (rf, ri, noise) = reference(g, v.cam, v.sun, v.rounds, v.name);
    let w = g.full[0] as usize;
    let expo = 0.22 / mean_light(&rf);
    save(&rf, g.full, expo, &format!("{out}/{}-reference.png", v.name));
    save(&ri, g.full, expo * 2.0, &format!("{out}/{}-reference-indirect.png", v.name));
    let mask = edges(&ri, w);
    let part = mean_light(&ri) / mean_light(&rf);
    *log += &format!("\n## Still: {}\nnoise left in the reference (indirect) {:.2}%; indirect light is {:.0}% of all light\n", v.name, noise * 100.0, part * 100.0);
    *log += "| candidate | ind f1 | ind f8 | ind f64 | bright | patches | edges | all | FLIP all | flicker | patch flicker |\n|---|---|---|---|---|---|---|---|---|---|---|\n";
    for cfg in CFGS {
        let mut row = format!("| {} |", cfg.name);
        let (mut lums, mut blums) = (vec![], vec![]);
        for f in 0..64 {
            g.frame(cfg, v.cam, v.cam, v.sun, f);
            if [0, 7].contains(&f) {
                row += &format!(" {:.2}% |", diff(&ri, &g.picture(1)).1 * 100.0);
            }
            if f >= 48 {
                let l: Vec<f32> = g.picture(1).iter().map(lum).collect();
                blums.push(blocks(&l, w));
                lums.push(l);
            }
        }
        let (p, pf) = (g.picture(1), g.picture(0));
        let d = diff(&ri, &p);
        save(&p, g.full, expo * 2.0, &format!("{out}/{}-{}.png", v.name, slug(cfg.name)));
        save(&pf, g.full, expo, &format!("{out}/{}-{}-full.png", v.name, slug(cfg.name)));
        row += &format!(
            " {:.2}% | {:.1}% | {:.2}% | {:.2}% | {:.2}% | {:.4} | {:.2}% | {:.3}% |\n",
            d.1 * 100.0,
            d.0 * 100.0,
            block_diff(&ri, &p, w) * 100.0,
            masked_diff(&ri, &p, &mask) * 100.0,
            diff(&rf, &pf).1 * 100.0,
            flip_of(&rf, &pf, w),
            flicker(&lums) * 100.0,
            flicker(&blums) * 100.0
        );
        print!("{row}");
        *log += &row;
    }
}

fn moving(g: &mut Gpu, v: &View, log: &mut String) {
    let fwd = (v.cam.target - v.cam.eye).normalize();
    let side = fwd.cross(Vec3::Y).normalize();
    // 2 m/s to the side at 60 frames per second, and a slow turn.
    let cams: Vec<Cam> = (0..=60)
        .map(|i| {
            let t = i as f32;
            let e = v.cam.eye + side * 0.033 * t;
            let dir = Quat::from_rotation_y((0.25 * t).to_radians()) * fwd;
            Cam { eye: e, target: e + dir, fov: v.cam.fov }
        })
        .collect();
    let r30 = reference(g, cams[30], v.sun, v.rounds / 2, &format!("{}-m30", v.name));
    let r60 = reference(g, cams[60], v.sun, v.rounds / 2, &format!("{}-m60", v.name));
    *log += &format!("\n## Moving camera: {}\n| candidate | ind at 0.5 s | ind at 1 s | all at 1 s | FLIP all at 1 s |\n|---|---|---|---|---|\n", v.name);
    for cfg in CFGS.iter().filter(|c| c.gather != Gather::Probes) {
        let mut row = format!("| {} |", cfg.name);
        for f in 0..32 {
            g.frame(*cfg, cams[0], cams[0], v.sun, f);
        }
        for i in 1..=60 {
            g.frame(*cfg, cams[i], cams[i - 1], v.sun, 31 + i as u32);
            if i == 30 {
                row += &format!(" {:.2}% |", diff(&r30.1, &g.picture(1)).1 * 100.0);
            }
            if i == 60 {
                row += &format!(" {:.2}% |", diff(&r60.1, &g.picture(1)).1 * 100.0);
                let p = g.picture(0);
                row += &format!(" {:.2}% | {:.4} |\n", diff(&r60.0, &p).1 * 100.0, flip_of(&r60.0, &p, g.full[0] as usize));
            }
        }
        print!("{row}");
        *log += &row;
    }
}

fn light_change(g: &mut Gpu, v: &View, log: &mut String) {
    let (_, ri, _) = reference(g, v.cam, v.sun2, v.rounds / 2, &format!("{}-sun2", v.name));
    let (_, old, _) = reference(g, v.cam, v.sun, v.rounds / 2, &format!("{}-sun1", v.name));
    *log += &format!("\n## The sun jumps: {}\nold light against the new one: {:.1}%\n| candidate | +1 | +2 | +4 | +8 | +16 | +32 | +64 |\n|---|---|---|---|---|---|---|---|\n", v.name, diff(&ri, &old).1 * 100.0);
    for cfg in CFGS.iter().filter(|c| c.gather != Gather::Probes) {
        let mut row = format!("| {} |", cfg.name);
        for f in 0..64 {
            g.frame(*cfg, v.cam, v.cam, v.sun, f);
        }
        for i in 1..=64u32 {
            g.frame(*cfg, v.cam, v.cam, v.sun2, 63 + i);
            if i.is_power_of_two() {
                row += &format!(" {:.1}% |", diff(&ri, &g.picture(1)).1 * 100.0);
            }
        }
        row += "\n";
        print!("{row}");
        *log += &row;
    }
}

/// Whether resampling keeps the light right: the average of many frames against the reference.
fn bias(g: &mut Gpu, v: &View, log: &mut String) {
    let (_, ri, noise) = reference(g, v.cam, v.sun, v.rounds, v.name);
    *log += &format!("\n## Average of 200 frames against the reference: {} (reference noise {:.2}%)\n| candidate | brightness | mean difference | of blocks |\n|---|---|---|---|\n", v.name, noise * 100.0);
    let runs = [("rays", Gather::Pixel, 0), ("ReSTIR GI, no Jacobian", Gather::Restir, 0), ("ReSTIR GI, times Jacobian", Gather::Restir, 1), ("ReSTIR GI, divided by Jacobian", Gather::Restir, 2)];
    for (name, gather, jmode) in runs {
        g.u.jmode = jmode;
        let cfg = cfg(name, gather, Denoise::None, false);
        let mut sum: Vec<[f64; 3]> = vec![[0.0; 3]; ri.len()];
        for f in 0..216 {
            g.frame(cfg, v.cam, v.cam, v.sun, f);
            if f >= 16 {
                for (s, p) in sum.iter_mut().zip(g.picture(1)) {
                    for k in 0..3 {
                        s[k] += p[k] as f64 / 200.0;
                    }
                }
            }
        }
        let p: Pic = sum.iter().zip(&ri).map(|(s, r)| [s[0] as f32, s[1] as f32, s[2] as f32, r[3]]).collect();
        let d = diff(&ri, &p);
        let row = format!("| {} | {:.1}% | {:.2}% | {:.2}% |\n", name, d.0 * 100.0, d.1 * 100.0, block_diff(&ri, &p, g.full[0] as usize) * 100.0);
        print!("{row}");
        *log += &row;
    }
    g.u.jmode = 1;
}

fn timing(g: &mut Gpu, v: &View, log: &mut String) {
    *log += &format!("\n## Time of a frame by the clock, 240 frames sent without a pause, {} x {}, paths of one bounce: {}\n", g.full[0], g.full[1], v.name);
    *log += "| candidate | full size | above the frame without it | half size | above the frame without it |\n|---|---|---|---|---|\n";
    g.u.bounces = 1;
    let mut clock = |g: &mut Gpu, gather, denoise, half| {
        let cfg = cfg("", gather, denoise, half);
        let mut best = f64::MAX;
        for _ in 0..3 {
            for f in 0..20 {
                g.frame(cfg, v.cam, v.cam, v.sun, f);
                g.compose();
            }
            g.picture(0);
            let t = std::time::Instant::now();
            for f in 20..260 {
                g.frame(cfg, v.cam, v.cam, v.sun, f);
                g.compose();
            }
            g.picture(0);
            best = best.min(t.elapsed().as_secs_f64() * 1e3 / 240.0);
        }
        best
    };
    let base = [clock(g, Gather::Nothing, Denoise::None, false), clock(g, Gather::Nothing, Denoise::None, true)];
    let rows = [
        ("no indirect light", Gather::Nothing, Denoise::None),
        ("rays, no denoiser", Gather::Pixel, Denoise::None),
        ("rays + average over time", Gather::Pixel, Denoise::Temporal),
        ("rays + SVGF", Gather::Pixel, Denoise::Svgf(0.2)),
        ("ReSTIR GI, no denoiser", Gather::Restir, Denoise::None),
        ("ReSTIR GI + SVGF", Gather::Restir, Denoise::Svgf(0.2)),
        ("probes, settled", Gather::Probes, Denoise::None),
    ];
    for (name, gather, denoise) in rows {
        let (f, h) = (clock(g, gather, denoise, false), clock(g, gather, denoise, true));
        let row = format!("| {name} | {f:.2} ms | {:.2} ms | {h:.2} ms | {:.2} ms |\n", f - base[0], h - base[1]);
        print!("{row}");
        *log += &row;
    }
    g.u.bounces = 4;
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (what, out) = (a[1].as_str(), a[2].as_str());
    std::fs::create_dir_all(out).unwrap();
    let sun = |x: f32, y: f32, z: f32| vec3(x, y, z).normalize().extend(4.0);
    let (scene, views) = if what.starts_with("room") {
        let cam = Cam { eye: vec3(-3.8, 1.6, -3.0), target: vec3(2.0, 0.8, 0.8), fov: 60.0 };
        (scene::room(), vec![View { name: "room", cam, sun: sun(-0.75, -0.6, -0.1), sun2: sun(-0.75, -0.45, 0.25), rounds: 512 }])
    } else {
        let s = scene::sponza(&a[3], std::path::Path::new(&format!("{out}/albedo.txt")));
        let (s1, s2) = (sun(-0.25, -1.0, -0.2), sun(0.35, -1.0, 0.15));
        let va = View { name: "sponza-a", cam: Cam { eye: vec3(-8.81, 1.59, -0.86), target: vec3(-7.84, 1.8, -0.75), fov: 58.5 }, sun: s1, sun2: s2, rounds: 512 };
        let vb = View { name: "sponza-b", cam: Cam { eye: vec3(2.7, 1.35, 2.11), target: vec3(1.76, 1.44, 1.78), fov: 36.3 }, sun: s1, sun2: s2, rounds: 512 };
        (s, vec![va, vb])
    };
    let mut views = views;
    if let Ok(r) = std::env::var("ROUNDS") {
        for v in &mut views {
            v.rounds = r.parse().unwrap();
        }
    }
    let mut g = Gpu::new(&scene, [1920, 1080]);
    g.out = out.to_string();
    let mut log = format!("# {what}\n{}", g.info);
    print!("{log}");
    let task = what.split('-').nth(1).unwrap_or("all");
    for v in &views {
        if task == "dbg" {
            let (_, ri, _) = reference(&mut g, v.cam, v.sun, v.rounds, v.name);
            let expo = 0.44 / mean_light(&ri) * 0.5;
            let which: usize = std::env::var("CFG").unwrap().parse().unwrap();
            let b = std::env::var("BOUNCES").map_or(4, |b| b.parse().unwrap());
            g.probes(&scene, v.sun, 64, if b == 0 { 3 } else { 4 });
            g.u.bounces = std::env::var("BOUNCES").map_or(4, |b| b.parse().unwrap());
            for bits in std::env::var("DBG").unwrap().split(',') {
                let b: u32 = bits.parse().unwrap();
                for f in 0..48 {
                    g.u.round = b;
                    g.frame(CFGS[which], v.cam, v.cam, v.sun, f);
                }
                let p = g.picture(1);
                g.u.round = 0;
                println!("dbg {b}: {:?} patches {:.2}%", diff(&ri, &p), block_diff(&ri, &p, 1920) * 100.0);
                save(&p, g.full, if b & 8 != 0 { 1.0 } else { expo }, &format!("{out}/dbg-{}-{which}-{b}.png", v.name));
            }
        }
        if task == "bias" || task == "all" {
            bias(&mut g, v, &mut log);
        }
        if task == "still" || task == "all" {
            let t = g.probes(&scene, v.sun, 64, 4);
            g.picture(0);
            eprintln!("probes done");
            log += &format!("\n{t}\n");
            still(&mut g, v, out, &mut log);
        }
        if task == "move" || task == "all" {
            g.probes(&scene, v.sun, 64, 4);
            moving(&mut g, v, &mut log);
        }
        if task == "light" || task == "all" {
            light_change(&mut g, v, &mut log);
        }
        if task == "raw" {
            // One pass alone, many times without a pause, by the clock and by the GPU's own stamps.
            g.u.bounces = 1;
            g.frame(CFGS[0], v.cam, v.cam, v.sun, 0);
            g.picture(0);
            for (name, n) in [("gbuf_full", 1u32), ("gbuf_full", 4), ("trace", 1), ("trace", 4)] {
                g.times.clear();
                g.start_timing();
                let t = std::time::Instant::now();
                for f in 0..200 {
                    g.u.frame = f;
                    for _ in 0..n {
                        g.run(name, [240, 135, 1]);
                    }
                    g.flush();
                }
                g.stop_timing();
                let row = format!("{name} x{n} in a submission: {:.2} ms each by the clock, {:.2} ms by the stamps\n", t.elapsed().as_secs_f64() * 1e3 / (200.0 * n as f64), g.median(&format!("{name}@1080")));
                print!("{row}");
                log += &row;
            }
            for seq in [&["gbuf_full", "trace"][..], &["gbuf_full", "temporal"], &["gbuf_full", "atrous"], &["gbuf_full", "compose"], &["gbuf_full", "trace", "temporal", "atrous"]] {
                g.times.clear();
                g.start_timing();
                let t = std::time::Instant::now();
                for f in 0..200 {
                    g.u.frame = f;
                    g.u.step = 1;
                    for name in seq {
                        g.run(name, [240, 135, 1]);
                    }
                    g.flush();
                }
                g.stop_timing();
                let each: Vec<String> = seq.iter().map(|n| format!("{n} {:.2}", g.median(&format!("{n}@1080")))).collect();
                let row = format!("{}: {:.2} ms by the clock\n", each.join(", "), t.elapsed().as_secs_f64() * 1e3 / 200.0);
                print!("{row}");
                log += &row;
            }
            g.u.step = 0;
            g.u.bounces = 4;
        }
        if task == "time" || task == "all" {
            timing(&mut g, v, &mut log);
        }
    }
    std::fs::write(format!("{out}/{what}.md"), &log).unwrap();
}
