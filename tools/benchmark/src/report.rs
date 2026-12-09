//! What was measured, as a file and as text.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::counts::Counts;

#[derive(Serialize, Deserialize)]
pub struct Report {
    pub commit: String,
    pub machine: String,
    /// GPU, driver and API.
    #[serde(default)]
    pub gpu: String,
    /// How solid objects are lit: `deferred` or `forward`.
    #[serde(default)]
    pub lighting: String,
    /// What compresses the textures.
    #[serde(default)]
    pub textures: String,
    pub width: u32,
    pub height: u32,
    pub runs: Vec<Run>,
}

/// The result of one scene. Times are in milliseconds.
#[derive(Serialize, Deserialize)]
pub struct Run {
    pub scene: String,
    /// Frames, divided by the time that all of them took.
    pub fps: f64,
    /// The same for the slowest hundredth of the frames.
    pub low_fps: f64,
    pub slowest_ms: f64,
    pub load_ms: f64,
    /// Memory of the GPU that the textures of materials need, in millions of bytes.
    #[serde(default)]
    pub texture_mb: f64,
    /// Time for reading, preparing and uploading those textures. A part of `load_ms`.
    #[serde(default)]
    pub texture_ms: f64,
    /// Average time of each pass when it runs on its own.
    pub passes: Vec<Pass>,
    /// Frames that were measured.
    #[serde(default)]
    pub frames: u32,
    /// The work of the first frame, which creates and uploads the scene (REQ-RND-013).
    #[serde(default)]
    pub first_frame: Counts,
    /// The work of all measured frames together.
    #[serde(default)]
    pub frame_counts: Counts,
}

#[derive(Serialize, Deserialize)]
pub struct Pass {
    pub name: String,
    pub ms: f64,
}

impl Run {
    pub fn new(scene: &str, load: Duration, times: &[Duration], passes: Vec<Pass>) -> Self {
        let mut ms: Vec<f64> = times.iter().map(|t| t.as_secs_f64() * 1000.0).collect();
        ms.sort_by(f64::total_cmp);
        let fps = |ms: &[f64]| 1000.0 * ms.len() as f64 / ms.iter().sum::<f64>();
        let slow = ms.len().div_ceil(100);
        Self {
            scene: scene.to_string(),
            fps: fps(&ms),
            low_fps: fps(&ms[ms.len() - slow..]),
            slowest_ms: ms[ms.len() - 1],
            load_ms: load.as_secs_f64() * 1000.0,
            texture_mb: 0.0,
            texture_ms: 0.0,
            passes,
            frames: times.len() as u32,
            first_frame: Counts::default(),
            frame_counts: Counts::default(),
        }
    }

    pub fn print(&self) {
        println!(
            "\n{}: {:.0} FPS ({:.2} ms), slowest 1%: {:.0} FPS, loading {:.1} s, \
             textures {:.0} MB in {:.2} s",
            self.scene,
            self.fps,
            1000.0 / self.fps,
            self.low_fps,
            self.load_ms / 1000.0,
            self.texture_mb,
            self.texture_ms / 1000.0
        );
        println!("  first frame: {}", self.first_frame.line(1));
        let frames = u64::from(self.frames);
        println!("  per frame:   {}", self.frame_counts.line(frames));
        for pass in self.passes.iter().filter(|pass| pass.ms >= 0.05) {
            println!("  {:<24}{:7.2} ms", pass.name, pass.ms);
        }
    }
}

impl Report {
    pub fn new(width: u32, height: u32, lighting: &str, textures: &str) -> Self {
        Self {
            commit: output("git", &["describe", "--always", "--dirty"]),
            machine: format!(
                "{} {} {}",
                std::env::consts::OS,
                std::env::consts::ARCH,
                processor()
            ),
            gpu: String::new(),
            lighting: lighting.to_string(),
            textures: textures.to_string(),
            width,
            height,
            runs: Vec::new(),
        }
    }

    pub fn save(&self) -> Result<PathBuf, String> {
        let folder = PathBuf::from("target/benchmark");
        std::fs::create_dir_all(&folder).map_err(|err| err.to_string())?;
        let backend = self.gpu.split(", ").nth(1).unwrap_or("unknown");
        let name = format!(
            "{}-{}-{backend}-{}.json",
            self.commit, self.lighting, self.textures
        );
        let path = folder.join(name.to_lowercase());
        let text = serde_json::to_string_pretty(self).map_err(|err| err.to_string())?;
        std::fs::write(&path, text).map_err(|err| err.to_string())?;
        Ok(path)
    }
}

/// Prints what changed between two reports.
pub fn compare(before: &str, after: &str) -> Result<(), String> {
    let read = |path: &str| -> Result<Report, String> {
        let text = std::fs::read_to_string(path).map_err(|err| format!("{path}: {err}"))?;
        serde_json::from_str(&text).map_err(|err| format!("{path}: {err}"))
    };
    let (before, after) = (read(before)?, read(after)?);
    let same = before.machine == after.machine
        && before.gpu == after.gpu
        && before.lighting == after.lighting
        && before.textures == after.textures
        && (before.width, before.height) == (after.width, after.height);
    if !same {
        println!("Warning: the reports are from different machines, GPUs, settings or sizes.");
    }
    for (name, report) in [("before", &before), ("after", &after)] {
        println!(
            "{name}: {} {}, textures {}, on {} ({})",
            report.commit, report.lighting, report.textures, report.gpu, report.machine
        );
    }
    for new in &after.runs {
        let Some(old) = before.runs.iter().find(|old| old.scene == new.scene) else {
            continue;
        };
        println!(
            "\n{}: {:.0} -> {:.0} FPS, slowest 1%: {:.0} -> {:.0} FPS",
            new.scene, old.fps, new.fps, old.low_fps, new.low_fps
        );
        print_counts(old, new);
        for pass in &new.passes {
            let earlier = old.passes.iter().find(|p| p.name == pass.name);
            let earlier = earlier.map_or(0.0, |p| p.ms);
            if (pass.ms - earlier).abs() > 0.1 {
                println!("  {:<24}{earlier:7.2} -> {:.2} ms", pass.name, pass.ms);
            }
        }
        for gone in &old.passes {
            if !new.passes.iter().any(|p| p.name == gone.name) {
                println!("  {:<24}{:7.2} ms -> gone", gone.name, gone.ms);
            }
        }
    }
    Ok(())
}

/// Prints the counts that changed. Reports from before the counts existed have none.
fn print_counts(old: &Run, new: &Run) {
    let empty = Counts::default();
    if old.first_frame == empty || new.first_frame == empty {
        return;
    }
    for change in old.first_frame.changes(&new.first_frame) {
        println!("  first frame, {change}");
    }
    if old.frames != new.frames {
        println!("  frames measured: {} -> {}", old.frames, new.frames);
    }
    for change in old.frame_counts.changes(&new.frame_counts) {
        println!("  all measured frames, {change}");
    }
}

fn processor() -> String {
    if let Ok(name) = std::env::var("PROCESSOR_IDENTIFIER") {
        return name;
    }
    let name = output("sysctl", &["-n", "machdep.cpu.brand_string"]);
    if name.is_empty() {
        let info = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let line = info.lines().find(|line| line.starts_with("model name"));
        return line.unwrap_or_default().to_string();
    }
    name
}

/// What a program prints, or nothing if it cannot be run.
fn output(program: &str, arguments: &[&str]) -> String {
    let result = Command::new(program).args(arguments).output();
    let bytes = result.map(|output| output.stdout).unwrap_or_default();
    String::from_utf8_lossy(&bytes).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-015, criterion 5
    #[test]
    fn frames_per_second_come_from_the_whole_time() {
        let mut times = vec![Duration::from_millis(10); 99];
        times.push(Duration::from_millis(110));
        let run = Run::new("test", Duration::ZERO, &times, Vec::new());
        assert!((run.fps - 100.0 / 1.1).abs() < 1e-6);
        assert!((run.low_fps - 1.0 / 0.11).abs() < 1e-6);
        assert!((run.slowest_ms - 110.0).abs() < 1e-6);
    }
}
