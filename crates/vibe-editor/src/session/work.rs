//! What the session waits for without blocking the interface: a program of the game, or
//! work on files on a thread of its own, such as the copies of a build (ADR-0034).

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::JoinHandle;

use crate::game_process::{GameLine, GameProcess};

/// Work on files that runs on a thread, and its result: `Err` with a sentence that says
/// what failed.
pub(super) struct FileWork {
    result: Receiver<Result<(), String>>,
    thread: Option<JoinHandle<()>>,
}

impl FileWork {
    /// Runs `work` on a thread named `name`.
    ///
    /// # Errors
    ///
    /// When the thread cannot be started.
    pub(super) fn start(
        name: &str,
        work: impl FnOnce() -> Result<(), String> + Send + 'static,
    ) -> std::io::Result<Self> {
        let (send, result) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                // Nobody waits for the result when the work was stopped.
                let _ = send.send(work());
            })?;
        Ok(Self {
            result,
            thread: Some(thread),
        })
    }

    /// The result once the work is done. Never waits.
    fn done(&mut self) -> Option<Result<(), String>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("the work stopped".to_owned())),
        }
    }

    /// Waits for the work: it is not ended in the middle, so that it leaves no half
    /// written file behind for the next work to meet. Work on files is short.
    fn wait(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A program of the game, or work on files.
pub(super) enum Work {
    /// A program, with its output.
    Program(GameProcess),
    /// Work on files on a thread.
    Files(FileWork),
}

impl Work {
    /// The id of the process of the program; `None` for work on files.
    pub(super) fn id(&self) -> Option<u32> {
        match self {
            Self::Program(process) => Some(process.id()),
            Self::Files(_) => None,
        }
    }

    /// The lines that the program wrote since the last call. Work on files writes none.
    pub(super) fn take_lines(&mut self) -> Vec<GameLine> {
        match self {
            Self::Program(process) => process.take_lines(),
            Self::Files(_) => Vec::new(),
        }
    }

    /// `None` while the work runs; once it is done, whether it went well, or the reason
    /// why it failed. Never waits.
    pub(super) fn ended(&mut self) -> Option<Result<(), String>> {
        match self {
            Self::Program(process) => match process.ended() {
                Ok(None) => None,
                Ok(Some(status)) if status.success() => Some(Ok(())),
                Ok(Some(status)) => Some(Err(status.to_string())),
                Err(error) => Some(Err(error.to_string())),
            },
            Self::Files(files) => files.done(),
        }
    }

    /// Ends the program and the programs that it started, or waits for the work on files.
    ///
    /// # Errors
    ///
    /// When the program cannot be ended.
    pub(super) fn stop(&mut self) -> std::io::Result<()> {
        match self {
            Self::Program(process) => process.stop().map(|_| ()),
            Self::Files(files) => {
                files.wait();
                Ok(())
            }
        }
    }
}
