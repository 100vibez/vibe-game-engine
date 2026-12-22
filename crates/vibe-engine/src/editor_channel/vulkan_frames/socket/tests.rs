//! Authentication and cleanup of descriptor transport, independent of GPU capability.

use std::fs::File;
use std::process::Command;

use super::*;

const KEY: &str = "secret-test-channel-key";

fn record(key: &str) -> Record {
    Record {
        key: key.to_owned(),
        set: 1,
        width: 64,
        height: 32,
        allocations: [Allocation {
            size: 8192,
            memory_type: 0,
        }; SLOTS],
    }
}

fn fds(count: usize) -> Vec<OwnedFd> {
    (0..count)
        .map(|_| File::open("/dev/null").expect("a descriptor").into())
        .collect()
}

fn count_fds() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .expect("descriptors")
        .count()
}

// Descriptor counts must not include unrelated tests running on other threads.
fn isolated(test: &str) -> bool {
    if std::env::var_os("VGE_TEST_SOCKET_ISOLATED").is_some() {
        return true;
    }
    let name = format!("editor_channel::vulkan_frames::socket::tests::{test}");
    let status = Command::new(std::env::current_exe().expect("test program"))
        .args(["--exact", &name, "--nocapture", "--test-threads=1"])
        .env("VGE_TEST_SOCKET_ISOLATED", "1")
        .status()
        .expect("isolated socket test");
    assert!(status.success());
    false
}

fn assert_private_path(path: &Path) {
    assert!(!path.to_string_lossy().contains(KEY));
    assert_eq!(
        std::fs::metadata(path.parent().expect("directory"))
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(path)
            .expect("socket")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
}

#[test]
fn req_core_029_descriptor_records_are_private_authenticated_and_close_on_rejection() {
    if !isolated("req_core_029_descriptor_records_are_private_authenticated_and_close_on_rejection")
    {
        return;
    }
    let service = Service::new(std::process::id()).expect("service");
    let path = service.path().to_path_buf();
    assert_private_path(&path);
    let baseline = count_fds();
    send(&path, &record("wrong"), &fds(SLOTS)).expect("wrong key sent");
    assert!(service.receive(KEY, 1).is_err());
    assert_eq!(count_fds(), baseline, "wrong-key descriptors closed");
    reject_other_process(&service, &path);
    assert_eq!(count_fds(), baseline, "wrong-process descriptors closed");
    send(&path, &record(KEY), &fds(SLOTS)).expect("valid record");
    let transfer = service.receive(KEY, 1).expect("authenticated record");
    for fd in &transfer.fds {
        // SAFETY: F_GETFD queries a live owned descriptor with no extra argument.
        assert_ne!(
            unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFD) } & libc::FD_CLOEXEC,
            0
        );
    }
    drop(transfer);
    assert_eq!(count_fds(), baseline);
    drop(service);
    assert!(!path.exists());
    assert!(!path.parent().expect("directory").exists());
    eprintln!("REQ-CORE-029 descriptor authentication: transport only");
}

fn reject_other_process(service: &Service, path: &Path) {
    let status = Command::new(std::env::current_exe().expect("test program"))
        .args([
            "--exact",
            "editor_channel::vulkan_frames::socket::tests::program_sends_descriptors",
            "--nocapture",
        ])
        .env("VGE_TEST_DESCRIPTOR_PATH", path)
        .status()
        .expect("other process runs");
    assert!(status.success());
    assert!(
        service.receive(KEY, 1).is_err(),
        "right key from wrong process"
    );
}

#[test]
fn program_sends_descriptors() {
    let Some(path) = std::env::var_os("VGE_TEST_DESCRIPTOR_PATH") else {
        return;
    };
    send(Path::new(&path), &record(KEY), &fds(SLOTS)).expect("send from another process");
}

#[test]
fn req_core_029_truncated_and_unannounced_descriptor_records_close() {
    if !isolated("req_core_029_truncated_and_unannounced_descriptor_records_close") {
        return;
    }
    let before = count_fds();
    let service = Service::new(std::process::id()).expect("service");
    let baseline = count_fds();
    let bytes = serde_json::to_vec(&record(KEY)).expect("record");
    for count in [SLOTS - 1, SLOTS + 1, 100] {
        send_packet(service.path(), bytes.clone(), &fds(count)).expect("malformed record sent");
        assert!(service.receive(KEY, 1).is_err());
        assert_eq!(
            count_fds(),
            baseline,
            "every delivered FD closed, {count} sent"
        );
    }
    send_packet(service.path(), vec![b'x'; MAX_RECORD + 1], &fds(SLOTS)).expect("long record sent");
    assert!(service.receive(KEY, 1).is_err());
    assert_eq!(count_fds(), baseline);
    send(service.path(), &record(KEY), &fds(SLOTS)).expect("unannounced record");
    drop(service);
    assert_eq!(count_fds(), before);
    eprintln!("REQ-CORE-029 descriptor cleanup: transport only");
}

#[test]
fn req_core_029_game_ended_during_or_after_descriptor_transfer() {
    if !isolated("req_core_029_game_ended_during_or_after_descriptor_transfer") {
        return;
    }
    let baseline = count_fds();
    for phase in ["connected", "sent"] {
        let mut child = Command::new(std::env::current_exe().expect("test program"))
            .args([
                "--exact",
                "editor_channel::vulkan_frames::socket::tests::program_cut_off_transfer",
                "--nocapture",
            ])
            .env("VGE_TEST_SOCKET_CUTOFF", phase)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("game starts");
        let service = Service::new(child.id()).expect("listener for the child");
        await_cutoff(&mut child, service.path());
        child.kill().expect("end the game");
        assert!(!child.wait().expect("game ended").success());
        if phase == "connected" {
            assert!(service.receive(KEY, 1).is_err());
        }
        // For the sent case the descriptors were never announced as Frames.
        let path = service.path().to_path_buf();
        drop(service);
        assert!(!path.exists());
        drop(child);
        assert_eq!(count_fds(), baseline, "game ended {phase}");
    }
    eprintln!("REQ-CORE-029 game cutoff: transport only");
}

fn await_cutoff(child: &mut std::process::Child, path: &Path) {
    use std::io::{BufRead, Write};
    let mut stdin = child.stdin.take().expect("game input");
    writeln!(stdin, "{}", path.display()).expect("endpoint sent");
    drop(stdin);
    let stdout = child.stdout.take().expect("game output");
    for line in io::BufReader::new(stdout).lines() {
        if line.expect("game output").contains("TRANSFER_READY") {
            return;
        }
    }
    panic!("the game never reached the transfer");
}

#[test]
fn program_cut_off_transfer() {
    let Ok(phase) = std::env::var("VGE_TEST_SOCKET_CUTOFF") else {
        return;
    };
    let mut path = String::new();
    std::io::stdin().read_line(&mut path).expect("endpoint");
    let path = Path::new(path.trim());
    let _connection = if phase == "connected" {
        Some(connect(path).expect("connected before sending"))
    } else {
        send(path, &record(KEY), &fds(SLOTS)).expect("complete record sent");
        None
    };
    println!("TRANSFER_READY");
    use std::io::Write;
    std::io::stdout().flush().expect("ready marker");
    std::thread::park_timeout(std::time::Duration::from_secs(60));
}
