//! Checks that compressed textures are close enough to the originals (REQ-RND-025,
//! criteria 3 to 6).

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use block_compression::decode::decompress_blocks_as_rgba8;
use image::Rgba32FImage;
use vibe_engine::assets::gltf_loader::GltfLoader;
use vibe_engine::assets::gpu_texture::{
    variant, MipChain, TextureCompressorEncoder, TextureContent, TextureEncoder,
};
use vibe_engine::assets::TextureLoader;
use vibe_engine::render::{GpuTextureEncoder, TextureCompression, TextureSettings};
use vibe_engine::renderer::RenderContext;

use crate::compare;
use crate::engine;
use crate::scenes::{self, Part, Scene};

/// A folder with more images, for example from ambientCG. The end of a name says what an
/// image holds: `_Color.png`, `_NormalGL.png` or `_Roughness.png`.
const MORE: &str = "VIBE_TEXTURES";

/// What is allowed for one kind of texture.
struct Limit {
    content: TextureContent,
    measure: &'static str,
    average: f64,
    worst: f64,
    /// Whether more is better.
    is_quality: bool,
}

const LIMITS: [Limit; 3] = [
    Limit {
        content: TextureContent::Color,
        measure: "Colours, PSNR in dB",
        average: 45.0,
        worst: 37.0,
        is_quality: true,
    },
    Limit {
        content: TextureContent::Normal,
        measure: "Normals, average angle in degrees",
        average: 2.0,
        worst: 4.0,
        is_quality: false,
    },
    Limit {
        content: TextureContent::MetallicRoughness,
        measure: "Roughness, PSNR in dB",
        average: 42.0,
        worst: 38.0,
        is_quality: true,
    },
];

/// Largest mean difference and FLIP of a picture.
const PICTURE: (f32, f32) = (0.01, 0.02);

/// An image and what it is used for.
type Source = (PathBuf, TextureContent);

/// Compresses with each named encoder, or with all, and compares with the limits.
pub fn run(sponza: Option<String>, names: &[String]) -> Result<(), String> {
    let model = sponza.ok_or("the textures of Sponza are needed for this")?;
    let mut sources = of_model(&model)?;
    match std::env::var(MORE) {
        Ok(folder) => of_folder(Path::new(&folder), &mut sources)?,
        Err(_) => eprintln!("Only Sponza is measured. {MORE} can name a folder with more images."),
    }

    let encoders = encoders()?;
    if let Some(name) = names.iter().find(|n| !encoders.iter().any(|e| e.0 == **n)) {
        return Err(format!("there is no encoder '{name}'"));
    }

    let mut report = String::from("# Compressed textures\n");
    let mut met = true;
    let views = views(model);
    let uncompressed = draw(&views, TextureCompression::Off)?;
    for (name, encoder, compression) in encoders {
        if !names.is_empty() && !names.iter().any(|n| n == name) {
            continue;
        }
        let mut text = format!(
            "\n## {name}\n\n| What | Average | Worst | Limits | |\n|---|---|---|---|---|\n"
        );
        for limit in &LIMITS {
            met &= compare_textures(limit, &sources, encoder.as_ref(), &mut text)?;
        }
        text += "\n| Picture | Brightness | Mean difference | FLIP | Limits | |\n|---|---|---|---|---|---|\n";
        let pictures = draw(&views, compression)?;
        for ((view, before), after) in views.iter().zip(&uncompressed).zip(&pictures) {
            met &= compare_pictures(view, before, after, &mut text);
        }
        print!("{text}");
        report += &text;
    }
    let folder = Path::new("target/reference");
    let path = folder.join("textures.md");
    std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(&path, report))
        .map_err(|err| err.to_string())?;
    println!("\nReport: {}", path.display());
    if met {
        Ok(())
    } else {
        Err("a limit of REQ-RND-025 is not met".to_string())
    }
}

/// The encoders of the engine, with their names.
fn encoders() -> Result<[(&'static str, Arc<dyn TextureEncoder>, TextureCompression); 2], String> {
    let context = pollster::block_on(RenderContext::new_headless(64, 64));
    let context = context.map_err(|err| err.to_string())?;
    Ok([
        (
            "block_compression",
            Arc::new(GpuTextureEncoder::new(&context.device, &context.queue)),
            TextureCompression::BlockCompression,
        ),
        (
            "texture-compressor",
            Arc::new(TextureCompressorEncoder),
            TextureCompression::TextureCompressor,
        ),
    ])
}

/// The images that the materials of a model use.
fn of_model(path: &str) -> Result<Vec<Source>, String> {
    let scene = GltfLoader::load_from_file(path).map_err(|err| err.to_string())?;
    let mut sources: Vec<Source> = scene
        .materials
        .iter()
        .flat_map(|material| {
            [
                (material.base_color_texture_index, TextureContent::Color),
                (material.normal_texture_index, TextureContent::Normal),
                (
                    material.metallic_roughness_texture_index,
                    TextureContent::MetallicRoughness,
                ),
            ]
        })
        .filter_map(|(index, content)| {
            let path = scene.textures.get(index?)?.path.clone()?;
            Some((path, content))
        })
        .collect();
    sources.sort();
    sources.dedup();
    Ok(sources)
}

fn of_folder(folder: &Path, sources: &mut Vec<Source>) -> Result<(), String> {
    let problem = |err: std::io::Error| format!("{}: {err}", folder.display());
    for entry in std::fs::read_dir(folder).map_err(problem)? {
        let path = entry.map_err(problem)?.path();
        if path.is_dir() {
            of_folder(&path, sources)?;
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let content = [
            ("_Color.png", TextureContent::Color),
            ("_NormalGL.png", TextureContent::Normal),
            ("_Roughness.png", TextureContent::MetallicRoughness),
        ]
        .into_iter()
        .find(|(end, _)| name.ends_with(end));
        if let Some((_, content)) = content {
            sources.push((path, content));
        }
    }
    Ok(())
}

fn compare_textures(
    limit: &Limit,
    sources: &[Source],
    encoder: &dyn TextureEncoder,
    text: &mut String,
) -> Result<bool, String> {
    let mut results = Vec::new();
    for (path, content) in sources.iter().filter(|source| source.1 == limit.content) {
        let image = TextureLoader::load_from_file(path)
            .map_err(|err| format!("{}: {err}", path.display()))?;
        let chain = MipChain::new(image.size(), image.data(), *content);
        let blocks = encoder.encode(&chain).map_err(|err| err.to_string())?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        results.push((distance(&chain, &blocks[0]), name.into_owned()));
    }
    results.sort_by(|a, b| a.0.total_cmp(&b.0));
    if !limit.is_quality {
        results.reverse();
    }
    let (worst, name) = results.first().ok_or("there are no textures")?;
    let average = results.iter().map(|result| result.0).sum::<f64>() / results.len() as f64;
    let within = |value: f64, allowed: f64| (value >= allowed) == limit.is_quality;
    let met = within(average, limit.average) && within(*worst, limit.worst);
    let _ = writeln!(
        text,
        "| {}, {} textures | {average:.2} | {worst:.2} (`{name}`) | {}, {} | {} |",
        limit.measure,
        results.len(),
        limit.average,
        limit.worst,
        verdict(met)
    );
    Ok(met)
}

/// How far the largest level is from the uncompressed one.
fn distance(chain: &MipChain, blocks: &[u8]) -> f64 {
    let level = &chain.levels[0];
    let mut found = vec![0; (level.width * level.height * 4) as usize];
    let format = variant(chain.content, chain.has_alpha, false);
    decompress_blocks_as_rgba8(format, level.width, level.height, blocks, &mut found);
    let pixels = level.pixels.chunks_exact(chain.content.channels());
    let pairs = pixels.zip(found.as_chunks::<4>().0);
    let count = f64::from(level.width) * f64::from(level.height);
    if chain.content == TextureContent::Normal {
        return pairs
            .map(|(e, f)| angle([e[0], e[1]], [f[0], f[1]]))
            .sum::<f64>()
            / count;
    }
    // Red, green and blue of colours, and the roughness alone of the others.
    let channels = if chain.content == TextureContent::Color {
        3
    } else {
        1
    };
    let error: u64 = pairs
        .flat_map(|(e, f)| (0..channels).map(|i| u64::from(e[i].abs_diff(f[i])).pow(2)))
        .sum();
    let mean = error as f64 / (count * channels as f64 * 255.0 * 255.0);
    -10.0 * mean.max(1e-12).log10()
}

/// Angle between two stored directions in degrees.
fn angle(a: [u8; 2], b: [u8; 2]) -> f64 {
    let direction = |[x, y]: [u8; 2]| {
        let [x, y] = [x, y].map(|value| f64::from(value) / 127.5 - 1.0);
        [x, y, (1.0 - x * x - y * y).max(0.0).sqrt()]
    };
    let (a, b) = (direction(a), direction(b));
    let length = |v: [f64; 3]| v.iter().map(|part| part * part).sum::<f64>().sqrt();
    let dot: f64 = a.iter().zip(b).map(|(a, b)| a * b).sum();
    (dot / (length(a) * length(b)))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

/// Sponza from the place that was used for choosing settings, and from another one.
fn views(model: String) -> Vec<Scene> {
    let scenes = scenes::all(Some(model));
    let unseen = scenes.iter().find(|scene| scene.name == "occlusion-unseen");
    let camera = unseen.map(|scene| scene.camera.clone());
    let full = |name| {
        let all = scenes.iter().find(|scene| scene.name == "sponza-full");
        all.cloned().map(|scene| Scene {
            name,
            size: [1920, 1080],
            ..scene
        })
    };
    let first = full("sponza-full");
    let second = full("from the unseen place").zip(camera);
    first
        .into_iter()
        .chain(second.map(|(scene, camera)| Scene { camera, ..scene }))
        .collect()
}

fn draw(views: &[Scene], compression: TextureCompression) -> Result<Vec<Rgba32FImage>, String> {
    let textures = TextureSettings {
        compression,
        folder: None,
        ..TextureSettings::default()
    };
    let draw = |scene| engine::draw_as_game(scene, &textures);
    views.iter().map(draw).collect()
}

fn compare_pictures(
    view: &Scene,
    before: &Rgba32FImage,
    after: &Rgba32FImage,
    text: &mut String,
) -> bool {
    let difference = compare::difference(before, after);
    let seen = compare::seen(Part::Light, before, after);
    let met = difference.mean <= PICTURE.0 && seen <= PICTURE.1;
    let _ = writeln!(
        text,
        "| {} | {:.2}% | {:.2}% | {seen:.4} | {:.0}%, {} | {} |",
        view.name,
        difference.brightness * 100.0,
        difference.mean * 100.0,
        PICTURE.0 * 100.0,
        PICTURE.1,
        verdict(met)
    );
    met
}

fn verdict(met: bool) -> &'static str {
    if met {
        "met"
    } else {
        "**not met**"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_angle_is_measured_in_degrees() {
        let up = [128, 128];
        // Half of the way to the side is sin(45 degrees).
        let part = ((0.5_f64.sqrt() + 1.0) * 127.5).round() as u8;
        assert!((angle(up, [part, 128]) - 45.0).abs() < 0.5);
        assert!(angle(up, up) < 1e-3);
    }

    #[test]
    fn a_compressed_texture_is_close_and_not_equal() {
        let rgba: Vec<u8> = (0..64 * 64_u32)
            .flat_map(|i| [i as u8, (i / 64) as u8 * 4, 9, 255])
            .collect();
        let chain = MipChain::new((64, 64), &rgba, TextureContent::Color);
        let blocks = TextureCompressorEncoder
            .encode(&chain)
            .expect("it can be compressed");
        let distance = distance(&chain, &blocks[0]);
        assert!((35.0..100.0).contains(&distance), "{distance} dB");
    }
}
