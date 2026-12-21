//! Listening to one Inspector selection (REQ-EDITOR-292, REQ-EDITOR-297).

use std::path::Path;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use vibe_engine::audio::{AudioOutputKind, RecordingOutput, Sound};

use super::theme::{button, ButtonKind};

#[cfg(test)]
mod tests;

type Opened = Result<RecordingOutput, String>;

/// A decoded selection and, only after Play, its own output or pending open.
/// Dropping the receiver cancels a start even if the device opens much later.
pub(super) struct Recording {
    sound: Arc<Sound>,
    pending: Option<mpsc::Receiver<Opened>>,
    output: Option<RecordingOutput>,
    error: Option<String>,
    kind: AudioOutputKind,
}

impl Recording {
    /// Reads duration and samples without any device access.
    pub(super) fn read(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let sound = Sound::decode(bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Self {
            sound: Arc::new(sound),
            pending: None,
            output: None,
            error: None,
            kind: AudioOutputKind::Device,
        })
    }

    /// Releases both the mixer and the right to start this request.
    pub(super) fn stop(&mut self) {
        self.pending = None;
        self.output = None;
        self.error = None;
    }

    /// Draws the action and reports failures without hiding the duration.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, playing: bool) {
        ui.label(duration(self.sound.duration()));
        if playing {
            self.stop();
            ui.label("Stop the game to preview this recording.");
            return;
        }
        self.poll();
        let active = self.pending.is_some() || self.output.is_some();
        let name = if active { "Stop" } else { "Play" };
        let response = button(ui, name, ButtonKind::Secondary);
        if activated(&response) {
            if active {
                self.stop();
            } else {
                self.start(ui.ctx().clone());
            }
            ui.ctx().request_repaint();
        }
        if let Some(reason) = &self.error {
            ui.label(reason);
        }
        if self.output.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
    }

    fn start(&mut self, ctx: egui::Context) {
        self.error = None;
        let (tx, rx) = mpsc::channel();
        let kind = self.kind;
        let spawn = std::thread::Builder::new().spawn(move || {
            // Only the Inspector can queue samples. This worker never sees them.
            let _ = tx.send(RecordingOutput::open(kind));
            ctx.request_repaint();
        });
        match spawn {
            Ok(_) => self.pending = Some(rx),
            Err(error) => self.error = Some(format!("Could not open sound output: {error}")),
        }
    }

    fn poll(&mut self) {
        if self.output.as_ref().is_some_and(|out| !out.is_playing()) {
            self.stop();
        }
        let Some(rx) = &self.pending else { return };
        match rx.try_recv() {
            Ok(Ok(mut output)) => {
                output.play(self.sound.clone());
                self.output = Some(output);
            }
            Ok(Err(reason)) => self.error = Some(reason),
            Err(mpsc::TryRecvError::Disconnected) => {
                self.error = Some("Sound output is unavailable.".to_owned());
            }
            Err(mpsc::TryRecvError::Empty) => return,
        }
        self.pending = None;
    }
}

fn duration(time: Duration) -> String {
    let hundredths = (time.as_millis() + 5) / 10;
    format!("Duration {}.{:02} s", hundredths / 100, hundredths % 100)
}

fn activated(response: &egui::Response) -> bool {
    response.clicked_by(egui::PointerButton::Primary)
        || (response.clicked()
            && !response
                .ctx
                .input(|input| input.events.iter().any(repeated)))
}

fn repeated(event: &egui::Event) -> bool {
    matches!(
        event,
        egui::Event::Key {
            key: egui::Key::Space | egui::Key::Enter,
            repeat: true,
            ..
        }
    )
}
