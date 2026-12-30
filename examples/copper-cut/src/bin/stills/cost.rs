//! What a frame costs while the car stands at a station: `... -- <folder> cost 125`.
//!
//! First 300 frames that are not timed. Then three times the mean of 300 frames with one wait
//! for the card at the end, so that processor and card work at once as in a game. Then the
//! draws of the camera and of each shadow map of the sun, and the middle time of each step and
//! pass over 300 frames that are each waited for.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use vibe_engine::render::HeadlessRenderer;

/// The frames of each part.
const FRAMES: u32 = 300;

/// Everything that is counted or timed, by its name, with one value for each frame.
type Told = BTreeMap<String, Vec<f64>>;

/// Measures the scene as it stands, with the camera where it is, and prints it.
pub fn tell(renderer: &mut HeadlessRenderer, name: &str) -> Result<(), String> {
    renderer.run(FRAMES)?;
    for _ in 0..3 {
        let start = Instant::now();
        renderer.run(FRAMES)?;
        let mean = ms(start.elapsed()) / f64::from(FRAMES);
        println!("{name} one wait: {mean:.3} ms a frame, the mean of {FRAMES}");
    }
    let (mut whole, mut parts, mut counted) = (Vec::new(), Told::new(), Told::new());
    renderer.set_measuring(true);
    for _ in 0..FRAMES {
        let start = Instant::now();
        renderer.run(1)?;
        whole.push(ms(start.elapsed()));
        count(renderer, &mut counted);
        time(renderer, &mut parts);
    }
    renderer.set_measuring(false);
    println!(
        "{name} each waited for: {:.3} ms, the middle",
        middle(&mut whole)
    );
    for (of, counts) in &counted {
        let mean = counts.iter().sum::<f64>() / counts.len() as f64;
        println!("{name} count {of}: {mean:.1}");
    }
    for (of, times) in &mut parts {
        println!("{name} part {of}: {:.3}", middle(times));
    }
    Ok(())
}

/// The draws and the triangles of the last frame: all, of the camera, of each shadow map.
fn count(renderer: &HeadlessRenderer, counted: &mut Told) {
    let counts = renderer.frame_counts();
    let mut all = vec![
        ("frame".to_owned(), counts.draw_calls, counts.triangles),
        (
            "camera".to_owned(),
            counts.camera.draw_calls,
            counts.camera.triangles,
        ),
    ];
    for (map, view) in counts.sun_maps.iter().enumerate() {
        all.push((format!("sun map {map}"), view.draw_calls, view.triangles));
    }
    for (of, draws, triangles) in all {
        add(counted, format!("{of} draws"), draws as f64);
        add(counted, format!("{of} triangles"), triangles as f64);
    }
}

/// The time of each step and pass of the last frame that is known.
fn time(renderer: &HeadlessRenderer, parts: &mut Told) {
    let Some(times) = renderer.frame_times() else {
        return;
    };
    for step in &times.steps {
        add(parts, format!("step {} processor", step.name), ms(step.cpu));
    }
    for pass in &times.passes {
        add(parts, format!("pass {} processor", pass.name), ms(pass.cpu));
        if let Some(card) = pass.gpu {
            add(parts, format!("pass {} card", pass.name), ms(card));
        }
    }
}

fn add(told: &mut Told, of: String, value: f64) {
    told.entry(of).or_default().push(value);
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

fn middle(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 2).copied().unwrap_or(0.0)
}
