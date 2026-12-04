//! Scenes of the study program: triangles, and one colour for each triangle.
use glam::*;

pub struct Scene {
    pub pos: Vec<f32>,
    pub alb: Vec<u32>,
    pub parts: Vec<(u32, u32)>,
    pub min: Vec3,
    pub max: Vec3,
}

fn pack(c: Vec3) -> u32 {
    let c = (c.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).round();
    c.x as u32 | (c.y as u32) << 8 | (c.z as u32) << 16
}

fn linear(v: u8) -> f32 {
    let c = v as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// The average colour of each material, kept in a file because the images are large.
fn colours(g: &gltf::Gltf, dir: &std::path::Path, cache: &std::path::Path) -> Vec<Vec3> {
    if let Ok(t) = std::fs::read_to_string(cache) {
        let v: Vec<f32> = t.split_whitespace().map(|x| x.parse().unwrap()).collect();
        if v.len() == g.materials().len() * 3 {
            return v.chunks(3).map(|c| vec3(c[0], c[1], c[2])).collect();
        }
    }
    let out: Vec<Vec3> = std::thread::scope(|s| {
        let hs: Vec<_> = g
            .materials()
            .map(|m| {
                s.spawn(move || {
                    let pbr = m.pbr_metallic_roughness();
                    let f = Vec4::from(pbr.base_color_factor()).truncate();
                    let Some(t) = pbr.base_color_texture() else { return f };
                    let gltf::image::Source::Uri { uri, .. } = t.texture().source().source() else { return f };
                    let img = image::open(dir.join(uri)).unwrap().to_rgb8();
                    let mut sum = DVec3::ZERO;
                    let mut n = 0.0;
                    for p in img.pixels().step_by(7) {
                        sum += dvec3(linear(p[0]) as f64, linear(p[1]) as f64, linear(p[2]) as f64);
                        n += 1.0;
                    }
                    f * (sum / n).as_vec3()
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let text: Vec<String> = out.iter().map(|c| format!("{} {} {}", c.x, c.y, c.z)).collect();
    std::fs::write(cache, text.join("\n")).unwrap();
    out
}

fn walk(n: gltf::Node, m: Mat4, buf: &[Vec<u8>], col: &[Vec3], s: &mut Scene) {
    let m = m * Mat4::from_cols_array_2d(&n.transform().matrix());
    if let Some(mesh) = n.mesh() {
        let first = (s.pos.len() / 9) as u32;
        for p in mesh.primitives() {
            let r = p.reader(|b| Some(&buf[b.index()]));
            let v: Vec<Vec3> = r.read_positions().unwrap().map(|p| m.transform_point3(p.into())).collect();
            let c = p.material().index().map_or(Vec3::splat(0.5), |i| col[i]);
            let idx: Vec<u32> = r.read_indices().unwrap().into_u32().collect();
            for i in &idx {
                let p = v[*i as usize];
                s.min = s.min.min(p);
                s.max = s.max.max(p);
                s.pos.extend(p.to_array());
            }
            s.alb.extend(std::iter::repeat_n(pack(c), idx.len() / 3));
        }
        s.parts.push((first, (s.pos.len() / 9) as u32 - first));
    }
    for c in n.children() {
        walk(c, m, buf, col, s);
    }
}

fn empty() -> Scene {
    Scene { pos: vec![], alb: vec![], parts: vec![], min: Vec3::MAX, max: Vec3::MIN }
}

pub fn sponza(path: &str, cache: &std::path::Path) -> Scene {
    let g = gltf::Gltf::open(path).unwrap();
    let dir = std::path::Path::new(path).parent().unwrap();
    let buf: Vec<Vec<u8>> = g
        .buffers()
        .map(|b| match b.source() {
            gltf::buffer::Source::Uri(u) => std::fs::read(dir.join(u)).unwrap(),
            _ => panic!("buffer inside the file"),
        })
        .collect();
    let col = colours(&g, dir, cache);
    let mut s = empty();
    for n in g.default_scene().unwrap().nodes() {
        walk(n, Mat4::IDENTITY, &buf, &col, &mut s);
    }
    s
}

fn quad(s: &mut Scene, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: Vec3) {
    for p in [a, b, c, a, c, d] {
        s.min = s.min.min(p);
        s.max = s.max.max(p);
        s.pos.extend(p.to_array());
    }
    s.alb.extend([pack(col); 2]);
}

fn cuboid(s: &mut Scene, lo: Vec3, hi: Vec3, col: Vec3) {
    let p = |x: bool, y: bool, z: bool| vec3(if x { hi.x } else { lo.x }, if y { hi.y } else { lo.y }, if z { hi.z } else { lo.z });
    quad(s, p(false, false, false), p(true, false, false), p(true, true, false), p(false, true, false), col);
    quad(s, p(false, false, true), p(true, false, true), p(true, true, true), p(false, true, true), col);
    quad(s, p(false, false, false), p(false, false, true), p(false, true, true), p(false, true, false), col);
    quad(s, p(true, false, false), p(true, false, true), p(true, true, true), p(true, true, false), col);
    quad(s, p(false, false, false), p(true, false, false), p(true, false, true), p(false, false, true), col);
    quad(s, p(false, true, false), p(true, true, false), p(true, true, true), p(false, true, true), col);
}

/// A closed room. The sun and the sky come in through one door only.
pub fn room() -> Scene {
    let mut s = empty();
    let (w, h, d) = (5.0, 3.2, 4.0);
    let grey = Vec3::splat(0.7);
    cuboid(&mut s, vec3(-w, -0.2, -d), vec3(w, 0.0, d), vec3(0.6, 0.55, 0.5));
    cuboid(&mut s, vec3(-w, h, -d), vec3(w, h + 0.2, d), grey);
    cuboid(&mut s, vec3(-w - 0.2, 0.0, -d), vec3(-w, h, d), grey);
    cuboid(&mut s, vec3(-w, 0.0, -d - 0.2), vec3(w, h, -d), vec3(0.7, 0.12, 0.1));
    cuboid(&mut s, vec3(-w, 0.0, d), vec3(w, h, d + 0.2), vec3(0.12, 0.6, 0.15));
    // The wall with the door: 1.2 m wide and 2.2 m high.
    cuboid(&mut s, vec3(w, 0.0, -d), vec3(w + 0.2, h, -0.6), grey);
    cuboid(&mut s, vec3(w, 0.0, 0.6), vec3(w + 0.2, h, d), grey);
    cuboid(&mut s, vec3(w, 2.2, -0.6), vec3(w + 0.2, h, 0.6), grey);
    cuboid(&mut s, vec3(-1.0, 0.0, -2.5), vec3(0.2, 1.4, -1.3), vec3(0.75, 0.75, 0.2));
    cuboid(&mut s, vec3(-3.2, 0.0, 0.8), vec3(-2.4, 2.4, 1.6), Vec3::splat(0.8));
    cuboid(&mut s, vec3(0.8, 0.0, 1.6), vec3(2.6, 0.5, 3.0), vec3(0.2, 0.3, 0.7));
    cuboid(&mut s, vec3(-0.6, 0.9, 0.2), vec3(1.0, 0.95, 1.2), Vec3::splat(0.6));
    for (x, z) in [(-0.55, 0.25), (0.9, 0.25), (-0.55, 1.1), (0.9, 1.1)] {
        cuboid(&mut s, vec3(x, 0.0, z), vec3(x + 0.05, 0.9, z + 0.05), Vec3::splat(0.6));
    }
    s.parts.push((0, (s.pos.len() / 9) as u32));
    s
}
