//! The files of assets that the game in the Viewport reads again, because the editor said
//! that they changed, and the identities of the assets when a `.vmeta` did (REQ-CORE-026).

use std::collections::BTreeSet;
use std::io;
use std::sync::mpsc::{self, Receiver, Sender};

use vibe_assets::{AssetIdentities, AssetRoot};
use vibe_core::ecs::World;

use crate::asset_identities::renew;
use crate::asset_reload::{has_failed, put_reread, reread, rereading, Reread};

/// What a thread has read.
enum Read {
    File(Reread),
    /// The identities, and which look at the files found them.
    Identities(u64, io::Result<Option<AssetIdentities>>),
}

/// The files being read again on threads of their own, and what they read.
pub(super) struct Rereads {
    send: Sender<Read>,
    done: Receiver<Read>,
    /// The threads that have not sent yet.
    pending: usize,
    /// The number of looks at the identities that were started.
    looks: u64,
    /// The last look whose identities count. One that began earlier and ends later is old.
    look: u64,
    /// The last look that was started, until it ends.
    awaited: Option<u64>,
    /// The files that changed since then. Only the identities to come say whose files they are.
    waiting: BTreeSet<String>,
}

impl Default for Rereads {
    fn default() -> Self {
        let (send, done) = mpsc::channel();
        Self {
            send,
            done,
            pending: 0,
            looks: 0,
            look: 0,
            awaited: None,
            waiting: BTreeSet::new(),
        }
    }
}

impl Rereads {
    /// Starts to read the file named `path` again, on a thread, when the game has assets of
    /// it. While the identities are being read, the file waits for them.
    pub(super) fn start(&mut self, world: &World, path: &str) {
        if self.awaited.is_some() {
            self.waiting.insert(path.to_owned());
            return;
        }
        let Some(work) = rereading(world, path) else {
            log::debug!("A file changed that the game has no asset of: {path}");
            return;
        };
        self.read(path, move || Read::File(reread(work)));
    }

    /// Starts to read the identities of the assets again, on a thread.
    pub(super) fn start_identities(&mut self, world: &World) {
        let Some(root) = world.get_resource::<AssetRoot>().cloned() else {
            return;
        };
        self.looks += 1;
        let look = self.looks;
        let is_started = self.read("The identities of the assets", move || {
            Read::Identities(look, root.scan_identities())
        });
        if is_started {
            self.awaited = Some(look);
        }
    }

    /// Has `read` run on a thread. `what` is for the warning when there is none. Says whether
    /// there is one.
    fn read(&mut self, what: &str, read: impl FnOnce() -> Read + Send + 'static) -> bool {
        let send = self.send.clone();
        let started = std::thread::Builder::new()
            .name("read an asset again".to_owned())
            .spawn(move || {
                let _ = send.send(read());
            });
        match &started {
            Ok(_) => self.pending += 1,
            Err(error) => log::warn!("{what}: not read again: {error}"),
        }
        started.is_ok()
    }

    /// Puts what a thread read into the world.
    fn put(&mut self, world: &mut World, read: Read) -> Vec<String> {
        self.pending -= 1;
        match read {
            Read::File(read) => put_reread(world, read),
            Read::Identities(look, read) => {
                let lines = self.put_identities(world, look, read);
                self.end_look(world, look);
                lines
            }
        }
    }

    /// Starts to read the files that waited for `look`, unless a later one runs.
    fn end_look(&mut self, world: &World, look: u64) {
        if self.awaited != Some(look) {
            return;
        }
        self.awaited = None;
        for path in std::mem::take(&mut self.waiting) {
            self.start(world, &path);
        }
    }

    /// Has the world find its assets by the identities that `look` read, unless a later look
    /// did so. The assets that failed for want of them are read.
    fn put_identities(
        &mut self,
        world: &mut World,
        look: u64,
        read: io::Result<Option<AssetIdentities>>,
    ) -> Vec<String> {
        if look < self.look {
            return Vec::new();
        }
        match read {
            Ok(identities) => {
                self.look = look;
                let found = identities.map(|identities| renew(world, identities));
                let mut found = found.unwrap_or_default();
                found.retain(|path| has_failed(world, path));
                for path in &found {
                    self.start(world, path);
                }
                Vec::new()
            }
            Err(error) => {
                let line = format!("The identities of the assets stay as they were: {error}");
                log::warn!("{line}");
                vec![line]
            }
        }
    }

    /// Puts what the threads read into the stores, without waiting. Gives the lines that it
    /// wrote to the log.
    pub(super) fn take(&mut self, world: &mut World) -> Vec<String> {
        let mut lines = Vec::new();
        while let Ok(read) = self.done.try_recv() {
            lines.extend(self.put(world, read));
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
            lines.extend(self.put(world, read));
        }
        lines
    }
}
