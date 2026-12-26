//! The program of a game, which the editor starts for Play and to write the component types
//! (ADR-0033).
//!
//! [`program_command`] makes the command that runs the built program of a game, and
//! [`GameProcess`] runs it, as it runs Cargo when Cargo builds the program. Its output is read on two threads, one per stream, and handed
//! over through a channel; nothing here waits for the program, except
//! [`GameProcess::stop`], which ends it first.
//!
//! On Unix the program runs in a process group of its own, and Stop ends the whole group:
//! while Cargo builds, its compilers and build scripts are its children, and ending Cargo
//! alone would leave them running. On Windows Cargo puts its children in a job object that
//! ends with it.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};

/// How long Stop lets the program end after it was asked to, before it is killed.
#[cfg(unix)]
const STOP_GRACE: Duration = Duration::from_millis(250);

/// How long the output of a program that has ended is waited for. A program that leaves
/// another one behind with its output open would keep it open for longer.
const OUTPUT_WAIT: Duration = Duration::from_secs(1);

/// How long Stop waits for the threads that read the output to close it. They do so at once,
/// unless a program that left the group keeps the output open.
const CLOSE_WAIT: Duration = Duration::from_millis(250);

/// The stream of the program that a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameStream {
    /// The standard output.
    Output,
    /// The error output, where Cargo and the log of the engine write.
    Error,
}

/// How the text of a [`GameLine`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnd {
    /// With an end of line, `\n` or `\r\n`, or with the end of the stream: a line that a
    /// terminal keeps.
    Newline,
    /// With a carriage return alone, `\r`: text that a terminal writes over with what
    /// follows, as Cargo's progress line.
    Return,
    /// Not yet: the text that has arrived of a line whose end has not. The same text
    /// arrives again, with more after it, once its end has.
    Open,
}

/// One line that the program wrote, without its end of line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameLine {
    /// Where it was written.
    pub stream: GameStream,
    /// The text, with bytes that are not UTF-8 replaced.
    pub text: String,
    /// How the text ended.
    pub end: LineEnd,
}

impl GameLine {
    /// A line of `stream` that ended with an end of line.
    #[must_use]
    pub fn new(stream: GameStream, text: impl Into<String>) -> Self {
        Self {
            stream,
            text: text.into(),
            end: LineEnd::Newline,
        }
    }
}

/// The command that runs `program`, the built program of a game, for the project in the
/// folder `root`: the game gets the folder of the project, made absolute, as its first
/// argument, then `arguments`, and runs in the folder of the project.
///
/// A Cargo package is built first, and its program is the one that Cargo says it built
/// (`crate::project_build::cargo_build_command`, ADR-0033).
#[must_use]
pub fn program_command(root: &Path, program: &Path, arguments: &[String]) -> Command {
    let root = std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
    let mut command = Command::new(program);
    command.arg(&root).args(arguments).current_dir(&root);
    command
}

/// A running program of a game, with its output.
///
/// Dropping it ends the program, so that a game does not outlive the editor.
pub struct GameProcess {
    child: Child,
    lines: Receiver<GameLine>,
    /// The lines that came while Stop waited for the end of the output.
    last_lines: Vec<GameLine>,
    status: Option<ExitStatus>,
    ended_at: Option<Instant>,
    output_closed: bool,
}

impl GameProcess {
    /// Starts `command` with its outputs read line by line and no input.
    ///
    /// # Errors
    ///
    /// When the program cannot be started, for example because it does not exist.
    pub fn start(mut command: Command) -> std::io::Result<Self> {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // A group of its own, whose id is the id of the program, so that Stop ends the
        // programs that it started too.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command.spawn()?;
        let (send, lines) = mpsc::channel();
        if let Some(output) = child.stdout.take() {
            read_lines(output, GameStream::Output, send.clone());
        }
        if let Some(error) = child.stderr.take() {
            read_lines(error, GameStream::Error, send);
        }
        Ok(Self {
            child,
            lines,
            last_lines: Vec::new(),
            status: None,
            ended_at: None,
            output_closed: false,
        })
    }

    /// The id of the process of the program.
    #[must_use]
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// The lines written since the last call, in the order in which they arrived. Never
    /// waits.
    pub fn take_lines(&mut self) -> Vec<GameLine> {
        let mut taken = std::mem::take(&mut self.last_lines);
        loop {
            match self.lines.try_recv() {
                Ok(line) => taken.push(line),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.output_closed = true;
                    break;
                }
            }
        }
        taken
    }

    /// The exit status of the program once it has ended and its output has been taken by
    /// [`GameProcess::take_lines`], or at most a second after it ended. Never waits.
    ///
    /// # Errors
    ///
    /// When the state of the process cannot be read.
    pub fn ended(&mut self) -> std::io::Result<Option<ExitStatus>> {
        if self.status.is_none() {
            self.status = self.child.try_wait()?;
            if self.status.is_some() {
                self.ended_at = Some(Instant::now());
            }
        }
        let waited = self.ended_at.is_some_and(|at| at.elapsed() >= OUTPUT_WAIT);
        let done = self.output_closed || waited;
        Ok(self.status.filter(|_| done))
    }

    /// Ends the program, unless it has ended, and the programs that it started, and
    /// gives its exit status. On Unix the process group of the program is asked to end,
    /// and killed when it has not ended after a quarter of a second.
    ///
    /// The pipes of its output are closed then too, unless another program keeps them open
    /// for more than a quarter of a second.
    ///
    /// # Errors
    ///
    /// When the process cannot be ended or its state cannot be read.
    pub fn stop(&mut self) -> std::io::Result<ExitStatus> {
        let status = self.end()?;
        self.wait_for_the_output();
        Ok(status)
    }

    /// Takes the lines until the threads that read them have ended, for at most [`CLOSE_WAIT`].
    /// A thread closes its pipe before its end of the channel.
    fn wait_for_the_output(&mut self) {
        let until = Instant::now() + CLOSE_WAIT;
        while !self.output_closed {
            let left = until.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) => self.last_lines.push(line),
                Err(RecvTimeoutError::Disconnected) => self.output_closed = true,
                Err(RecvTimeoutError::Timeout) => return,
            }
        }
    }

    /// Ends the program and its group.
    fn end(&mut self) -> std::io::Result<ExitStatus> {
        if self.status.is_none() {
            self.status = self.child.try_wait()?;
        }
        #[cfg(unix)]
        self.end_group();
        if let Some(status) = self.status {
            return Ok(status);
        }
        // Without a group, or when signalling it failed.
        let _ = self.child.kill();
        let status = self.child.wait()?;
        self.status = Some(status);
        Ok(status)
    }

    /// Sends the process group of the program `TERM`, waits a little for the program, and
    /// then sends the group `KILL`, so that no program of the group is left. The signals go
    /// through the program `kill`, so that the editor needs no library for them.
    #[cfg(unix)]
    fn end_group(&mut self) {
        let group = self.child.id();
        if !signal_group(group, "TERM") {
            return;
        }
        let asked = Instant::now();
        while self.status.is_none() && asked.elapsed() < STOP_GRACE {
            std::thread::sleep(Duration::from_millis(10));
            self.status = self.child.try_wait().ok().flatten();
        }
        signal_group(group, "KILL");
    }
}

/// Sends `signal` to every process of the process group `group`. Returns whether the group
/// had a process.
#[cfg(unix)]
fn signal_group(group: u32, signal: &str) -> bool {
    let target = format!("-{group}");
    let sent = Command::new("kill")
        .args(["-s", signal, "--", &target])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    sent.is_ok_and(|status| status.success())
}

impl Drop for GameProcess {
    fn drop(&mut self) {
        if self.status.is_none() {
            let _ = self.stop();
        }
    }
}

/// Reads `stream` on a thread of its own and sends its text in pieces, each ended by `\n`,
/// `\r\n` or a `\r` alone ([`LineEnd`]), until the stream ends or nobody takes the pieces.
/// The text of a line whose end has not arrived is sent too, as [`LineEnd::Open`], so that
/// a progress line that Cargo writes over in place is seen when it is written.
fn read_lines(stream: impl Read + Send + 'static, kind: GameStream, send: Sender<GameLine>) {
    let spawned = std::thread::Builder::new()
        .name("game output".to_owned())
        .spawn(move || {
            let mut stream = stream;
            let mut chunk = [0_u8; 8192];
            let mut pending = Vec::new();
            loop {
                let read = match stream.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(read) => read,
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                };
                pending.extend_from_slice(&chunk[..read]);
                let mut pieces = take_pieces(&mut pending);
                pieces.extend(open_piece(&pending));
                if !send_pieces(&send, kind, pieces) {
                    return;
                }
            }
            if !pending.is_empty() {
                let text = String::from_utf8_lossy(&pending);
                let text = text.trim_end_matches('\r').to_owned();
                send_pieces(&send, kind, vec![(text, LineEnd::Newline)]);
            }
        });
    if let Err(error) = spawned {
        log::error!("Cannot read the output of the game: {error}");
    }
}

/// Sends `pieces` as lines of `kind`. Returns whether somebody takes them.
fn send_pieces(send: &Sender<GameLine>, kind: GameStream, pieces: Vec<(String, LineEnd)>) -> bool {
    pieces.into_iter().all(|(text, end)| {
        let line = GameLine {
            stream: kind,
            text,
            end,
        };
        send.send(line).is_ok()
    })
}

/// Takes the pieces of text that have their end out of the front of `pending`, with how
/// each ended. A `\r` at the very end stays, until what follows it says whether it ends a
/// line or the text before it.
fn take_pieces(pending: &mut Vec<u8>) -> Vec<(String, LineEnd)> {
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at < pending.len() {
        let (end, width) = match (pending[at], pending.get(at + 1)) {
            (b'\n', _) => (LineEnd::Newline, 1),
            (b'\r', Some(b'\n')) => (LineEnd::Newline, 2),
            (b'\r', Some(_)) => (LineEnd::Return, 1),
            (b'\r', None) => break,
            _ => {
                at += 1;
                continue;
            }
        };
        let text = String::from_utf8_lossy(&pending[start..at]).into_owned();
        pieces.push((text, end));
        at += width;
        start = at;
    }
    pending.drain(..start);
    pieces
}

/// The text of a line whose end has not arrived, if any has.
fn open_piece(pending: &[u8]) -> Option<(String, LineEnd)> {
    let text = pending.strip_suffix(b"\r").unwrap_or(pending);
    (!text.is_empty()).then(|| (String::from_utf8_lossy(text).into_owned(), LineEnd::Open))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(command: &Command) -> Vec<String> {
        let arguments = command.get_args();
        arguments
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    /// The folder of a project, absolute on every system.
    fn root() -> std::path::PathBuf {
        std::path::absolute("games/one").expect("an absolute path")
    }

    fn text(path: &Path) -> String {
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn req_editor_078_a_built_program_is_run_with_the_project_folder_first() {
        let root = root();
        let program = root.join("Build/one");
        let command = program_command(&root, &program, &["--fast".to_owned()]);
        assert_eq!(command.get_program(), program.as_os_str());
        assert_eq!(arguments(&command), [text(&root), "--fast".to_owned()]);
        assert_eq!(command.get_current_dir(), Some(root.as_path()));
    }

    #[test]
    fn req_editor_078_a_relative_project_folder_is_made_absolute() {
        let command = program_command(Path::new("games/one"), Path::new("/one"), &[]);
        assert_eq!(command.get_current_dir(), Some(root().as_path()));
        assert_eq!(arguments(&command), [text(&root())]);
    }

    /// A program that ends at once, whose output is `lines`.
    fn program_with(lines: Receiver<GameLine>) -> GameProcess {
        let mut command = Command::new(std::env::current_exe().expect("this program"));
        command.arg("--help");
        let mut process = GameProcess::start(command).expect("it starts");
        process.lines = lines;
        process
    }

    /// Stop gives back only when the threads have closed the output, and loses no line.
    #[test]
    fn req_editor_291_stop_waits_until_the_output_is_closed() {
        let (send, lines) = mpsc::channel();
        let mut process = program_with(lines);
        let reader = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            send.send(GameLine::new(GameStream::Output, "the last"))
        });
        process.stop().expect("it stops");
        assert!(process.output_closed);
        let taken = process.take_lines();
        assert_eq!(taken, [GameLine::new(GameStream::Output, "the last")]);
        assert!(reader.join().expect("the thread ends").is_ok());
    }

    /// A program that left the group and keeps the output open does not hold Stop up.
    #[test]
    fn req_editor_291_stop_does_not_wait_for_an_output_that_stays_open() {
        let (send, lines) = mpsc::channel();
        let mut process = program_with(lines);
        let start = Instant::now();
        process.stop().expect("it stops");
        assert!(start.elapsed() >= CLOSE_WAIT);
        assert!(!process.output_closed);
        drop(send);
    }

    fn pieces(bytes: &[u8]) -> (Vec<(String, LineEnd)>, Vec<u8>) {
        let mut pending = bytes.to_vec();
        let pieces = take_pieces(&mut pending);
        (pieces, pending)
    }

    #[test]
    fn req_editor_080_lines_end_with_a_newline_or_a_return() {
        let (taken, rest) = pieces(b"one\ntwo\r\n  Building 3/9\r   Compiling x\npart");
        let expected = [
            ("one", LineEnd::Newline),
            ("two", LineEnd::Newline),
            ("  Building 3/9", LineEnd::Return),
            ("   Compiling x", LineEnd::Newline),
        ];
        let expected: Vec<(String, LineEnd)> = expected
            .iter()
            .map(|(text, end)| ((*text).to_owned(), *end))
            .collect();
        assert_eq!(taken, expected);
        assert_eq!(rest, b"part");
        assert_eq!(open_piece(&rest), Some(("part".to_owned(), LineEnd::Open)));
    }

    #[test]
    fn req_editor_080_a_return_at_the_end_waits_for_what_follows() {
        let (taken, rest) = pieces(b"Building 1/9\r");
        assert!(taken.is_empty());
        assert_eq!(rest, b"Building 1/9\r");
        assert_eq!(
            open_piece(&rest),
            Some(("Building 1/9".to_owned(), LineEnd::Open))
        );
        let mut pending = rest;
        pending.extend_from_slice(b"\n");
        let taken = take_pieces(&mut pending);
        assert_eq!(taken, [("Building 1/9".to_owned(), LineEnd::Newline)]);
        assert!(pending.is_empty());
        assert_eq!(open_piece(&pending), None);
    }
}
