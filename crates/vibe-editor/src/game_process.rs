//! The program of a game, which the editor starts for Play and to write the component types
//! (ADR-0033).
//!
//! [`game_command`] makes the command from the section `[game]` of the project file, and
//! [`GameProcess`] runs it. Its output is read on two threads, one per stream, and handed
//! over through a channel; nothing here waits for the program, except
//! [`GameProcess::stop`], which ends it first.
//!
//! On Unix the program runs in a process group of its own, and Stop ends the whole group:
//! `cargo run` replaces itself with the game, but while it builds, Cargo's compilers and
//! build scripts are its children, and ending Cargo alone would leave them running. On
//! Windows Cargo puts its children in a job object that ends with it.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use vibe_assets::project::{GameConfig, GameConfigError, GameProgram};

/// How long Stop lets the program end after it was asked to, before it is killed.
#[cfg(unix)]
const STOP_GRACE: Duration = Duration::from_millis(250);

/// How long the output of a program that has ended is waited for. A program that leaves
/// another one behind with its output open would keep it open for longer.
const OUTPUT_WAIT: Duration = Duration::from_secs(1);

/// The stream of the program that a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameStream {
    /// The standard output.
    Output,
    /// The error output, where Cargo and the log of the engine write.
    Error,
}

/// One line that the program wrote, without its end of line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameLine {
    /// Where it was written.
    pub stream: GameStream,
    /// The text, with bytes that are not UTF-8 replaced.
    pub text: String,
}

/// The command that runs the game that `game` names, for the project in the folder `root`.
///
/// A Cargo package is run with `cargo run --package <package>`, and with `--bin` and
/// `--manifest-path` when the section names them; `cargo` is the program that the
/// environment variable `CARGO` names, or else `cargo` on the path. A built program is run
/// as it is. The game gets the folder of the project as its first argument, then the
/// arguments of the section, and runs in the folder of the project.
///
/// # Errors
///
/// The error of [`GameConfig::program_in`] when the section does not name one program.
pub fn game_command(root: &Path, game: &GameConfig) -> Result<Command, GameConfigError> {
    let root = std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
    let mut command = match game.program_in(&root)? {
        GameProgram::Cargo {
            package,
            bin,
            manifest,
        } => {
            let cargo = std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
            let mut command = Command::new(cargo);
            command.args(["run", "--package", &package]);
            if let Some(bin) = bin {
                command.args(["--bin", &bin]);
            }
            if let Some(manifest) = manifest {
                command.arg("--manifest-path").arg(manifest);
            }
            command.arg("--");
            command
        }
        GameProgram::Built(program) => Command::new(program),
    };
    command.arg(&root).args(&game.arguments).current_dir(&root);
    Ok(command)
}

/// A running program of a game, with its output.
///
/// Dropping it ends the program, so that a game does not outlive the editor.
pub struct GameProcess {
    child: Child,
    lines: Receiver<GameLine>,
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
        let mut taken = Vec::new();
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
    /// # Errors
    ///
    /// When the process cannot be ended or its state cannot be read.
    pub fn stop(&mut self) -> std::io::Result<ExitStatus> {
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

/// Reads `stream` line by line on a thread of its own and sends each line, until the
/// stream ends or nobody takes the lines.
fn read_lines(stream: impl Read + Send + 'static, kind: GameStream, send: Sender<GameLine>) {
    let spawned = std::thread::Builder::new()
        .name("game output".to_owned())
        .spawn(move || {
            let mut reader = BufReader::new(stream);
            let mut bytes = Vec::new();
            loop {
                bytes.clear();
                match reader.read_until(b'\n', &mut bytes) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let text = String::from_utf8_lossy(&bytes);
                let text = text.trim_end_matches(['\n', '\r']).to_owned();
                if send.send(GameLine { stream: kind, text }).is_err() {
                    break;
                }
            }
        });
    if let Err(error) = spawned {
        log::error!("Cannot read the output of the game: {error}");
    }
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
    fn req_editor_078_a_package_is_run_by_cargo_in_the_project() {
        let root = root();
        let game = GameConfig {
            bin: Some("play".to_owned()),
            manifest: Some("../Cargo.toml".to_owned()),
            arguments: vec!["--fast".to_owned()],
            ..GameConfig::cargo("one")
        };
        let command = game_command(&root, &game).expect("a command");
        let expected = [
            "run".to_owned(),
            "--package".to_owned(),
            "one".to_owned(),
            "--bin".to_owned(),
            "play".to_owned(),
            "--manifest-path".to_owned(),
            text(&root.join("../Cargo.toml")),
            "--".to_owned(),
            text(&root),
            "--fast".to_owned(),
        ];
        assert_eq!(arguments(&command), expected);
        assert_eq!(command.get_current_dir(), Some(root.as_path()));
        let program = command.get_program().to_string_lossy();
        assert!(program.contains("cargo"), "{program}");
    }

    #[test]
    fn req_editor_078_a_built_program_is_run_with_the_project_folder_first() {
        let root = root();
        let game = GameConfig {
            arguments: vec!["--fast".to_owned()],
            ..GameConfig::built("Build/one")
        };
        let command = game_command(&root, &game).expect("a command");
        assert_eq!(command.get_program(), root.join("Build/one").as_os_str());
        assert_eq!(arguments(&command), [text(&root), "--fast".to_owned()]);
        assert!(game_command(&root, &GameConfig::default()).is_err());
    }

    #[test]
    fn req_editor_078_a_relative_project_folder_is_made_absolute() {
        let command = game_command(Path::new("games/one"), &GameConfig::built("one"));
        let command = command.expect("a command");
        assert_eq!(command.get_current_dir(), Some(root().as_path()));
        assert_eq!(arguments(&command), [text(&root())]);
    }
}
