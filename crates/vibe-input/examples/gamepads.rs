//! Writes what the gamepads of this machine do, for trying one out without a game:
//! `cargo run -p vibe-input --example gamepads -- [seconds]`. Without a number it runs until
//! it is stopped.

use std::time::{Duration, Instant};

use vibe_core::{App, GamepadAxis, InputGate, InputPoll};
use vibe_input::{Gamepad, Gamepads, InputPlugin, Stick};

/// What a game reads of a gamepad.
fn line(pad: &Gamepad, buttons: &str) -> String {
    let ((lx, ly), (rx, ry)) = (pad.stick(Stick::Left), pad.stick(Stick::Right));
    let (left, right) = (pad.left_trigger(), pad.right_trigger());
    let raw = pad.raw(GamepadAxis::LeftStickX);
    format!(
        "gamepad {}: left stick {lx:.3} {ly:.3} (raw {raw:.3}), right stick {rx:.3} {ry:.3}, \
         triggers {left:.3} {right:.3}, down: {buttons}",
        pad.id()
    )
}

/// Writes the log of the engine and of the library between the lines.
struct Log;

impl log::Log for Log {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        println!("[{} {}] {}", record.level(), record.target(), record.args());
    }

    fn flush(&self) {}
}

fn main() {
    log::set_logger(&Log).expect("the only logger of this program");
    log::set_max_level(log::LevelFilter::Debug);
    let seconds = std::env::args().nth(1).and_then(|text| text.parse().ok());
    let end = seconds.map(|seconds| Instant::now() + Duration::from_secs_f32(seconds));
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    let mut gate = InputGate::default();
    let mut said = Vec::new();
    let mut reading = Vec::new();
    while end.is_none_or(|end| Instant::now() < end) {
        // What the window loop of a game does before each frame.
        let poll = app.world().get_resource::<InputPoll>().map(|poll| poll.0);
        let begun = Instant::now();
        let reports = poll.map(|poll| poll(app.world_mut())).unwrap_or_default();
        let took = begun.elapsed();
        if took > Duration::from_millis(1) {
            println!("reading them took {took:?} in frame {}", reading.len());
        }
        reading.push(took);
        for report in reports {
            gate.admit(app.world_mut(), report);
        }
        app.update();
        let pads = app.world().resource::<Gamepads>();
        let now: Vec<String> = pads
            .iter()
            .map(|pad| line(pad, &format!("{:?}", pad.down().collect::<Vec<_>>())))
            .collect();
        if now != said {
            println!(
                "{}",
                if now.is_empty() {
                    "no gamepad".to_owned()
                } else {
                    now.join("\n")
                }
            );
            said = now;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    // The first one opens the library.
    reading.drain(..reading.len().min(1));
    reading.sort_unstable();
    if let (Some(middle), Some(most)) = (reading.get(reading.len() / 2), reading.last()) {
        println!("reading them took {middle:?} in the middle and {most:?} at most of a frame");
    }
}
