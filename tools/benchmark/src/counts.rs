//! The counts of the renderer's work (REQ-RND-013) in the report, and the check of them that
//! CI runs (REQ-RND-015, criterion 8).
//!
//! Counts do not depend on the speed of the machine, so they can be checked on the software
//! driver of CI, where times say nothing.

use std::ops::AddAssign;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use vibe_engine::render::{HeadlessRenderer, TextureCompression, TextureSettings};
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::Surface;

use crate::scenes::{self, Scene};

/// Size of the picture for the check. Small, so that the software driver is fast.
const SIZE: (u32, u32) = (320, 180);
/// Frames along the path of the camera in the check, after the first one.
const FRAMES: u32 = 30;
/// Where the check writes what it counted.
const OUTPUT: &str = "target/benchmark/counts.json";

/// How much work the renderer gave the GPU, in one frame or in several together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub draw_calls: u64,
    pub triangles: u64,
    /// Buffers, textures, bind groups and pipelines that were created.
    pub buffers: u64,
    pub textures: u64,
    pub bind_groups: u64,
    pub pipelines: u64,
    pub uploaded_bytes: u64,
}

impl From<FrameCounts> for Counts {
    fn from(counts: FrameCounts) -> Self {
        Self {
            draw_calls: counts.draw_calls,
            triangles: counts.triangles,
            buffers: counts.buffers,
            textures: counts.textures,
            bind_groups: counts.bind_groups,
            pipelines: counts.pipelines,
            uploaded_bytes: counts.uploaded_bytes,
        }
    }
}

impl AddAssign for Counts {
    fn add_assign(&mut self, other: Self) {
        self.draw_calls += other.draw_calls;
        self.triangles += other.triangles;
        self.buffers += other.buffers;
        self.textures += other.textures;
        self.bind_groups += other.bind_groups;
        self.pipelines += other.pipelines;
        self.uploaded_bytes += other.uploaded_bytes;
    }
}

impl Counts {
    /// Each count with its name.
    pub fn named(&self) -> [(&'static str, u64); 7] {
        [
            ("draw calls", self.draw_calls),
            ("triangles", self.triangles),
            ("buffers", self.buffers),
            ("textures", self.textures),
            ("bind groups", self.bind_groups),
            ("pipelines", self.pipelines),
            ("uploaded bytes", self.uploaded_bytes),
        ]
    }

    /// One line, with each count divided by a number of frames.
    pub fn line(&self, frames: u64) -> String {
        let frames = frames.max(1) as f64;
        let parts: Vec<String> = self
            .named()
            .iter()
            .map(|(name, count)| format!("{} {name}", round(*count as f64 / frames)))
            .collect();
        parts.join(", ")
    }

    /// The counts that differ, as lines `name: before -> after`.
    pub fn changes(&self, after: &Self) -> Vec<String> {
        self.named()
            .iter()
            .zip(after.named())
            .filter(|((_, old), (_, new))| old != new)
            .map(|((name, old), (_, new))| format!("{name}: {old} -> {new}"))
            .collect()
    }
}

/// A number without a fraction when it has none, otherwise with one digit after the point.
fn round(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

/// The counts of one scene: of the first frame, which creates and uploads everything, and of
/// all frames along the path together.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneCounts {
    pub scene: String,
    pub first_frame: Counts,
    pub frames: Counts,
}

/// What the check counted, and how.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub width: u32,
    pub height: u32,
    /// Frames along the path, after the first one.
    pub frames: u32,
    pub lighting: String,
    pub textures: String,
    pub scenes: Vec<SceneCounts>,
}

/// Draws the smallest size of each generated scene and counts the work. With `expected`, the
/// path of an earlier result, fails when a count differs from it.
pub fn check(expected: Option<&str>) -> Result<(), String> {
    let mut result = Check {
        width: SIZE.0,
        height: SIZE.1,
        frames: FRAMES,
        lighting: "deferred".to_string(),
        textures: "off".to_string(),
        scenes: Vec::new(),
    };
    for scene in scenes::smallest()? {
        let counts = count(scene)?;
        println!(
            "{}: first frame {}\n  per frame after it: {}",
            counts.scene,
            counts.first_frame.line(1),
            counts.frames.line(u64::from(FRAMES))
        );
        result.scenes.push(counts);
    }
    let output = PathBuf::from(OUTPUT);
    if let Some(folder) = output.parent() {
        std::fs::create_dir_all(folder).map_err(|err| err.to_string())?;
    }
    let text = serde_json::to_string_pretty(&result).map_err(|err| err.to_string())?;
    std::fs::write(&output, text + "\n").map_err(|err| err.to_string())?;
    println!("Counts: {}", output.display());
    let Some(expected) = expected else {
        return Ok(());
    };
    let text = std::fs::read_to_string(expected).map_err(|err| format!("{expected}: {err}"))?;
    let expected_counts: Check =
        serde_json::from_str(&text).map_err(|err| format!("{expected}: {err}"))?;
    let problems = differences(&expected_counts, &result);
    if problems.is_empty() {
        println!("The counts are the same as in {expected}.");
        return Ok(());
    }
    Err(format!(
        "the counts differ from {expected}:\n  {}\nIf the change is intended, copy {OUTPUT} to \
         {expected}.",
        problems.join("\n  ")
    ))
}

/// Draws a scene without measuring time, and counts the work of each frame.
fn count(scene: Scene) -> Result<SceneCounts, String> {
    // Uncompressed textures, because whether they are compressed depends on the GPU.
    let textures = TextureSettings {
        compression: TextureCompression::Off,
        folder: None,
        ..TextureSettings::default()
    };
    let config = crate::config(Surface::Deferred);
    let mut renderer =
        HeadlessRenderer::with_textures(scene.document, config, &textures, SIZE.0, SIZE.1)?;
    let move_to = |part: f32, renderer: &mut HeadlessRenderer| {
        let (position, rotation) = scenes::camera_at(&scene.path, part);
        renderer.move_camera(position, rotation);
        renderer
            .run(1)
            .map(|()| Counts::from(renderer.frame_counts()))
    };
    let first_frame = move_to(0.0, &mut renderer)?;
    let mut frames = Counts::default();
    for i in 0..FRAMES {
        frames += move_to(i as f32 / (FRAMES - 1) as f32, &mut renderer)?;
    }
    Ok(SceneCounts {
        scene: scene.name.to_string(),
        first_frame,
        frames,
    })
}

/// What differs between an expected and a new result of the check.
fn differences(expected: &Check, new: &Check) -> Vec<String> {
    let settings = |check: &Check| {
        (
            check.width,
            check.height,
            check.frames,
            check.lighting.clone(),
            check.textures.clone(),
        )
    };
    if settings(expected) != settings(new) {
        return vec!["the settings of the check differ".to_string()];
    }
    let mut problems = Vec::new();
    for old in &expected.scenes {
        let Some(now) = new.scenes.iter().find(|now| now.scene == old.scene) else {
            problems.push(format!("{}: not counted", old.scene));
            continue;
        };
        let first = old.first_frame.changes(&now.first_frame);
        let frames = old.frames.changes(&now.frames);
        problems.extend(
            first
                .iter()
                .map(|c| format!("{} first frame, {c}", old.scene)),
        );
        problems.extend(frames.iter().map(|c| format!("{} path, {c}", old.scene)));
    }
    for now in &new.scenes {
        if !expected.scenes.iter().any(|old| old.scene == now.scene) {
            problems.push(format!("{}: not expected", now.scene));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(draw_calls: u64) -> Check {
        let frames = Counts {
            draw_calls,
            ..Default::default()
        };
        Check {
            width: 1,
            height: 1,
            frames: 1,
            lighting: "deferred".to_string(),
            textures: "off".to_string(),
            scenes: vec![SceneCounts {
                scene: "a".to_string(),
                first_frame: Counts::default(),
                frames,
            }],
        }
    }

    // REQ-RND-015, criterion 8
    #[test]
    fn a_changed_count_is_named() {
        assert!(differences(&check(5), &check(5)).is_empty());
        assert_eq!(
            differences(&check(5), &check(6)),
            ["a path, draw calls: 5 -> 6"]
        );
    }

    #[test]
    fn a_scene_that_is_missing_or_new_is_a_difference() {
        let mut other = check(5);
        other.scenes[0].scene = "b".to_string();
        assert_eq!(differences(&check(5), &other).len(), 2);
    }

    #[test]
    fn averages_are_rounded_to_one_digit() {
        let counts = Counts {
            draw_calls: 7,
            triangles: 9,
            ..Default::default()
        };
        assert!(counts.line(2).starts_with("3.5 draw calls, 4.5 triangles"));
        assert!(counts.line(1).starts_with("7 draw calls, 9 triangles"));
    }
}
