//! Decide whether a player can see a desktop error dialog.
use std::ffi::OsString;

pub(super) fn allows_dialog() -> bool {
    let get = |key: &str| std::env::var_os(key);
    #[cfg(unix)]
    {
        let kind = std::fs::metadata("/dev/fd/2").ok().map(|m| m.file_type());
        unix_allows_dialog(kind, cfg!(target_os = "linux"), get)
    }
    #[cfg(windows)]
    {
        use std::io::IsTerminal;
        use std::os::windows::io::AsRawHandle;
        let stderr = std::io::stderr();
        // A graphical Windows application can have no standard handles.
        (stderr.as_raw_handle().is_null() || stderr.is_terminal()) && session_allows_dialog(get)
    }
}

fn session_allows_dialog(get: impl Fn(&str) -> Option<OsString>) -> bool {
    ["CI", "SSH_CONNECTION", "VIBE_NO_ERROR_DIALOG"]
        .iter()
        .all(|key| get(key).is_none())
}

#[cfg(unix)]
fn unix_allows_dialog(
    stderr: Option<std::fs::FileType>,
    linux: bool,
    get: impl Fn(&str) -> Option<OsString>,
) -> bool {
    use std::os::unix::fs::FileTypeExt;
    // A Linux desktop launcher can attach the system journal as a socket.
    let captured =
        stderr.is_some_and(|kind| kind.is_file() || kind.is_fifo() || (!linux && kind.is_socket()));
    let display = !linux
        || ["DISPLAY", "WAYLAND_DISPLAY"]
            .iter()
            .any(|key| get(key).is_some_and(|v| !v.is_empty()));
    !captured && display && session_allows_dialog(get)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs::{File, FileType};
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixStream;

    fn kind(fd: impl Into<OwnedFd>) -> FileType {
        File::from(fd.into())
            .metadata()
            .expect("descriptor metadata")
            .file_type()
    }

    fn linux_allows(stderr: FileType, vars: &[(&str, &str)]) -> bool {
        unix_allows_dialog(Some(stderr), true, |key| {
            vars.iter()
                .find(|(name, _)| *name == key)
                .map(|(_, v)| OsString::from(v))
        })
    }

    #[test]
    fn req_core_032_linux_menu_with_journal_stderr_can_show_the_dialog() {
        let socket = kind(UnixStream::pair().expect("socket pair").0);
        let pipe = kind(std::io::pipe().expect("pipe").1);
        let file = std::fs::metadata(std::env::current_exe().expect("test program"))
            .expect("regular file")
            .file_type();
        let wayland = [("WAYLAND_DISPLAY", "wayland-0")];
        assert!(linux_allows(socket, &wayland));
        assert!(linux_allows(socket, &[("DISPLAY", ":0")]));
        assert!(!linux_allows(file, &wayland));
        assert!(!linux_allows(pipe, &wayland));
        assert!(!linux_allows(socket, &[]));
        assert!(!linux_allows(socket, &[("DISPLAY", "")]));
        for opt_out in ["CI", "SSH_CONNECTION", "VIBE_NO_ERROR_DIALOG"] {
            assert!(
                !linux_allows(socket, &[wayland[0], (opt_out, "")]),
                "{opt_out}"
            );
        }
    }
}
