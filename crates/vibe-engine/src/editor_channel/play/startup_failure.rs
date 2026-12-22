//! A window-independent error after the game loop and its resources have been dropped.

const MESSAGE: &str = "This game could not start its graphics. Update the driver of your graphics card, or try a computer with a newer one.";

pub(super) fn report(title: &str, standalone: bool) {
    eprintln!("{MESSAGE}");
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    if standalone && allow_dialog() {
        let dialog = rfd::MessageDialog::new()
            .set_title(title)
            .set_description(MESSAGE)
            .set_level(rfd::MessageLevel::Error);
        #[cfg(target_os = "linux")]
        show_linux(dialog);
        #[cfg(not(target_os = "linux"))]
        dialog.show();
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    let _ = (title, standalone);
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn allow_dialog() -> bool {
    if cfg!(test)
        || ["CI", "SSH_CONNECTION", "VIBE_NO_ERROR_DIALOG"]
            .iter()
            .any(|key| std::env::var_os(key).is_some())
    {
        return false;
    }
    #[cfg(target_os = "linux")]
    if !["DISPLAY", "WAYLAND_DISPLAY"]
        .iter()
        .any(|key| std::env::var_os(key).is_some_and(|v| !v.is_empty()))
    {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        // A launcher may attach /dev/null. A pipe or file instead signals captured diagnostics.
        if let Ok(meta) = std::fs::metadata("/dev/fd/2") {
            let kind = meta.file_type();
            return !(kind.is_fifo() || kind.is_socket() || kind.is_file());
        }
    }
    #[cfg(windows)]
    {
        use std::io::IsTerminal;
        use std::os::windows::io::AsRawHandle;
        let stderr = std::io::stderr();
        // A graphical Windows application can have no standard handles.
        stderr.as_raw_handle().is_null() || stderr.is_terminal()
    }
    #[cfg(unix)]
    true
}

#[cfg(target_os = "linux")]
fn show_linux(dialog: rfd::MessageDialog) {
    // The desktop helper can hang. stderr already has the message.
    let (done, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        dialog.show();
        let _ = done.send(());
    });
    let _ = wait.recv_timeout(std::time::Duration::from_secs(30));
}

#[cfg(test)]
mod tests {
    use crate::editor_channel::tests::{accept, next, PATIENCE};
    use crate::editor_channel::{GameListener, ToGame, EDITOR_CHANNEL};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    #[test]
    fn req_core_032_viewport_child_without_an_adapter_exits_once() {
        const CHILD: &str = "VIBE_TEST_GRAPHICS_STARTUP_CHILD";
        if std::env::var_os(CHILD).is_some() {
            crate::Game::new().run();
            panic!("a final graphics error returned success");
        }
        let listener = GameListener::open().expect("editor listener");
        let mut child = Command::new(std::env::current_exe().expect("test program"))
            .args([
                "req_core_032_viewport_child_without_an_adapter_exits_once",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .env(
                EDITOR_CHANNEL,
                listener.variable().expect("channel address"),
            )
            .env("WGPU_BACKEND", "noop")
            .env("WGPU_NOOP_BACKEND", "0")
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start the game child");
        let mut editor = accept(&listener);
        listener
            .check_hello(&next(&editor))
            .expect("game child connected");
        editor
            .send(&ToGame::Size {
                width: 16,
                height: 16,
                scale: 1.0,
            })
            .expect("drawable target");
        wait_for_exit(&mut child);
        let output = child.wait_with_output().expect("read child output");
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            stderr
                .lines()
                .filter(|line| *line == super::MESSAGE)
                .count(),
            1,
            "{stderr}"
        );
    }

    fn wait_for_exit(child: &mut std::process::Child) {
        let start = Instant::now();
        while child.try_wait().expect("read child status").is_none() {
            if start.elapsed() >= PATIENCE {
                child.kill().expect("end stuck game");
                child.wait().expect("reap game");
                panic!("game kept running after startup failed");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
