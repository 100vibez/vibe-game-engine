//! Records a room played by the bot as a video, without a window: `--capture <room> <file>`.

use std::io::Write;
use std::process::{Command, Stdio};

use vibe_engine::core::{App, Clock, FixedTime};
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::CameraExposure;

use crate::bot::{Bot, Do};
use crate::play::Play;
use crate::rooms::Shown;

const SIZE: (u32, u32) = (960, 540);

/// The game without a window, in frames of one fixed step.
pub fn windowless() -> App {
    let mut app = crate::game().into_app();
    let step = app.world().resource::<FixedTime>().step();
    app.insert_resource(Clock::with_frames_of(step));
    app
}

pub fn record(room: usize, file: &str) -> Result<(), String> {
    let mut app = windowless();
    let (width, height) = SIZE;
    let empty = SceneDocument::new("Capture");
    let mut picture = HeadlessRenderer::new(empty, crate::render_config(), width, height)?;
    let mut video = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
        ])
        .args(["-s", &format!("{width}x{height}"), "-r", "30", "-i", "-"])
        .args(["-pix_fmt", "yuv420p", "-crf", "20", file])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|error| format!("ffmpeg: {error}"))?;
    let mut input = video.stdin.take().ok_or("ffmpeg takes no input")?;
    app.update();
    let enter = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3][room];
    let first = [Do::Press(enter)].into_iter();
    let mut bot = Bot::new(first.chain(crate::bot::route(room)).collect());
    let mut drawn = Vec::new();
    let mut frame = 0_u32;
    while bot.act(app.world_mut()) {
        app.update();
        frame += 1;
        if frame.is_multiple_of(2) {
            copy(app.world_mut(), picture.world_mut(), &mut drawn);
            let pixels = picture.render(1)?;
            input
                .write_all(&pixels)
                .map_err(|error| error.to_string())?;
        }
    }
    drop(input);
    let ended = video.wait().map_err(|error| error.to_string())?;
    let play = app.world().resource::<Play>();
    println!(
        "room {}: across {}, falls {}, {ended}",
        room + 1,
        play.done,
        play.falls
    );
    Ok(())
}

/// Puts what the game shows into the world that is drawn, in place of the last frame.
fn copy(from: &mut World, to: &mut World, drawn: &mut Vec<Entity>) {
    for entity in drawn.drain(..) {
        to.despawn(entity);
    }
    to.insert_resource(from.resource::<AmbientLight>().clone());
    let (at, turn) = from.resource::<Play>().view(from);
    let eye = Transform::from_position(at).with_rotation(turn);
    let mut exposures = from.query::<&CameraExposure>();
    let exposure = *exposures.iter(from).next().expect("the eye has one");
    drawn.push(to.spawn((eye, Camera::default(), exposure)));
    let mut boxes = from.query::<(&Transform, &Mesh, &Material, &Shown)>();
    for (place, mesh, look, _) in boxes.iter(from) {
        drawn.push(to.spawn((*place, mesh.clone(), look.clone())));
    }
    let mut suns = from.query::<(&Transform, &DirectionalLight)>();
    for (place, sun) in suns.iter(from) {
        drawn.push(to.spawn((*place, sun.clone())));
    }
    let mut lamps = from.query::<(&Transform, &PointLight)>();
    for (place, lamp) in lamps.iter(from) {
        drawn.push(to.spawn((*place, lamp.clone())));
    }
    let mut texts = from.query::<&TextOnScreen>();
    for text in texts.iter(from) {
        drawn.push(to.spawn((text.clone(),)));
    }
}
