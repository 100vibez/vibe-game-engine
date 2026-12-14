//! TEMPORARY (#774): measures what a new renderer costs on the CI's driver. It fails on
//! purpose, so that the CI shows its output and stops early.

use std::fmt::Write as _;
use std::process::Command;
use std::time::{Duration, Instant};

use crate::common::{matte, mirror, sun_light, TestScene};
use vibe_engine::math::Vec3;
use vibe_engine::renderer::work::PIPELINE_TIMES_774;
use vibe_engine::renderer::RenderConfig;

fn scene() -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 3.0, 8.0), Vec3::ZERO);
    scene.sun(sun_light());
    scene.cube(Vec3::new(-1.5, 0.5, 0.0), Vec3::ONE, matte(0.8, 0.2, 0.2));
    scene.sphere(Vec3::new(1.5, 1.0, 0.0), 1.0, mirror(Vec3::splat(0.9)));
    scene
}

fn taken() -> Vec<(String, Duration)> {
    std::mem::take(&mut *PIPELINE_TIMES_774.lock().expect("times"))
}

fn report(out: &mut String, what: &str, times: &[(String, Duration)]) {
    let total: Duration = times.iter().map(|(_, t)| *t).sum();
    let _ = writeln!(out, "  {what}: {} made, {total:.2?}", times.len());
    let mut sorted = times.to_vec();
    sorted.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    for (label, time) in sorted.iter().take(80) {
        let _ = writeln!(out, "      {label:<44} {time:>10.2?}");
    }
}

fn demo_config() -> RenderConfig {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/project/Config/Rendering.json"
    );
    let text = std::fs::read_to_string(path).expect("the demo's settings");
    let choices: vibe_engine::renderer::RenderChoices =
        serde_json::from_str(&text).expect("settings");
    choices.config()
}

fn round(out: &mut String, name: &str, config: &RenderConfig) {
    let scene = scene();
    let _ = taken();
    let start = Instant::now();
    let Some(mut renderer) = scene.renderer(config) else {
        return;
    };
    let _ = writeln!(out, "{name}: made in {:.2?}", start.elapsed());
    report(out, "pipelines when made", &taken());
    for frame in 1..=3 {
        let start = Instant::now();
        let passes = renderer.measure_passes().expect("passes");
        let _ = writeln!(out, " frame {frame}: {:.2?}", start.elapsed());
        report(out, "pipelines in the frame", &taken());
        for pass in &passes {
            let _ = writeln!(out, "      pass {:<28} {:>10.2?}", pass.name, pass.total);
        }
    }
    let start = Instant::now();
    renderer.render(1).expect("frame");
    let _ = writeln!(out, " a frame read back: {:.2?}", start.elapsed());
}

/// Run by `measure_774_setup` in a process of its own.
#[test]
fn measure_774_child() {
    if std::env::var_os("MEASURE_774_CHILD").is_none() {
        return;
    }
    let mut out = String::new();
    if let Some(renderer) = scene().renderer(&RenderConfig::default()) {
        let _ = writeln!(out, "gpu: {}", renderer.gpu());
    }
    let _ = taken();
    let default = RenderConfig::default();
    round(&mut out, "default config, renderer 1", &default);
    round(&mut out, "default config, renderer 2", &default);
    let demo = demo_config();
    round(&mut out, "demo config, renderer 1", &demo);
    round(&mut out, "demo config, renderer 2", &demo);
    println!("CHILD774-BEGIN\n{out}CHILD774-END");
}

fn child(env: &[(&str, &str)]) -> String {
    let exe = std::env::current_exe().expect("exe");
    let start = Instant::now();
    let mut command = Command::new(exe);
    command
        .args(["measure_774::measure_774_child", "--exact", "--nocapture"])
        .env("MEASURE_774_CHILD", "1");
    for (key, value) in env {
        command.env(key, value);
    }
    let output = command.output().expect("child");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let body = stdout
        .split("CHILD774-BEGIN")
        .nth(1)
        .and_then(|s| s.split("CHILD774-END").next())
        .unwrap_or("(no output)")
        .to_string();
    let stderr = String::from_utf8_lossy(&output.stderr);
    let tail: String = stderr.lines().rev().take(5).collect::<Vec<_>>().join("\n");
    format!(
        "== {env:?}, process {:.2?}\n{body}{tail}\n",
        start.elapsed()
    )
}

#[test]
fn measure_774_setup() {
    let mut out = String::new();
    for (key, value) in std::env::vars() {
        if key.starts_with("MESA") || key.starts_with("XDG") || key.starts_with("LP_") {
            let _ = writeln!(out, "{key}={value}");
        }
    }
    let cache = std::env::temp_dir().join("mesa-cache-774");
    let _ = std::fs::remove_dir_all(&cache);
    let cache = cache.to_string_lossy().to_string();
    out += &child(&[("MESA_SHADER_CACHE_DISABLE", "true")]);
    out += &child(&[
        ("MESA_SHADER_CACHE_DIR", &cache),
        ("MESA_SHADER_CACHE_DISABLE", "false"),
    ]);
    out += &child(&[
        ("MESA_SHADER_CACHE_DIR", &cache),
        ("MESA_SHADER_CACHE_DISABLE", "false"),
    ]);
    out += &child(&[]);
    out += &child(&[]);
    let home = std::env::var("HOME").unwrap_or_default();
    let listing = Command::new("sh")
        .args([
            "-c",
            &format!("ls -la {home}/.cache; du -sh {home}/.cache/mesa* {cache}"),
        ])
        .output()
        .expect("ls");
    out += &String::from_utf8_lossy(&listing.stdout);
    panic!("MEASURE774\n{out}");
}
