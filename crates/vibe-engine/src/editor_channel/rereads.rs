//! The files of assets that the game in the Viewport reads again, because the editor said
//! that they changed (REQ-CORE-026).

use std::sync::mpsc::{self, Receiver, Sender};

use vibe_core::ecs::World;

use crate::asset_reload::{put_reread, reread, rereading, Reread};

/// The files being read again on threads of their own, and what they read.
pub(super) struct Rereads {
    send: Sender<Reread>,
    done: Receiver<Reread>,
    /// The files whose thread has not sent yet.
    pending: usize,
}

impl Default for Rereads {
    fn default() -> Self {
        let (send, done) = mpsc::channel();
        Self {
            send,
            done,
            pending: 0,
        }
    }
}

impl Rereads {
    /// Starts to read the file named `path` again, on a thread, when the game has assets of
    /// it.
    pub(super) fn start(&mut self, world: &World, path: &str) {
        let Some(work) = rereading(world, path) else {
            log::debug!("A file changed that the game has no asset of: {path}");
            return;
        };
        let send = self.send.clone();
        let started = std::thread::Builder::new()
            .name("read an asset again".to_owned())
            .spawn(move || {
                let _ = send.send(reread(work));
            });
        match started {
            Ok(_) => self.pending += 1,
            Err(error) => log::warn!("'{path}' is not read again: {error}"),
        }
    }

    /// Puts what the threads read into the stores, without waiting. Gives the lines that it
    /// wrote to the log.
    pub(super) fn take(&mut self, world: &mut World) -> Vec<String> {
        let mut lines = Vec::new();
        while let Ok(read) = self.done.try_recv() {
            self.pending -= 1;
            lines.extend(put_reread(world, read));
        }
        lines
    }

    /// Waits for every file being read, and puts what was read into the stores. For the
    /// tests.
    #[cfg(test)]
    pub(super) fn finish(&mut self, world: &mut World) -> Vec<String> {
        let mut lines = Vec::new();
        while self.pending > 0 {
            let read = self.done.recv().expect("the thread sends");
            self.pending -= 1;
            lines.extend(put_reread(world, read));
        }
        lines
    }
}
