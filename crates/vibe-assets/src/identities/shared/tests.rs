//! Who reads the table of a root, and who waits for it (REQ-ASSET-014, ADR-0189).

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::*;
use crate::{vmeta_path_for, AssetIdentities, AssetTypeId, VMeta};

/// Long enough for any machine. No test that passes waits so long.
const LONG: Duration = Duration::from_secs(20);

fn guid() -> AssetGuid {
    AssetGuid::from_bytes([1; 16])
}

fn name() -> String {
    IdentityName::new(guid()).to_string()
}

/// The table is there before anybody asks for a name, so a thread has read it.
#[test]
fn req_asset_014_a_thread_reads_the_table_before_a_name_is_asked_for() {
    let folder = tempfile::tempdir().expect("a folder");
    let metadata = VMeta::new(guid(), AssetTypeId::Mesh);
    let file = vmeta_path_for(folder.path().join("king.glb"));
    metadata.save(file).expect("written");
    let shared = SharedIdentities::of_folder(folder.path().to_owned());
    shared.read_ahead();
    let start = Instant::now();
    while shared.known().get().is_none() {
        assert!(start.elapsed() < LONG, "no thread reads the table");
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(shared.path_of(&name()).expect("it").as_str(), "king.glb");
}

/// The table is held while it is read. The folder is empty, so who does not wait and reads for
/// itself finds nothing.
#[test]
fn req_asset_014_a_name_waits_while_the_table_is_read() {
    let folder = tempfile::tempdir().expect("a folder");
    let shared = SharedIdentities::of_folder(folder.path().to_owned());
    let (is_reading, reading) = mpsc::channel();
    let (go_on, may_go_on) = mpsc::channel::<()>();
    let (tell, answer) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(|| {
            let known = shared.known();
            known.get_or_init(move || {
                is_reading.send(()).expect("the test listens");
                let _ = may_go_on.recv_timeout(LONG);
                let mut table = AssetIdentities::default();
                table.add(guid(), "king.glb");
                table
            });
        });
        reading.recv_timeout(LONG).expect("it is being read");
        scope.spawn(|| tell.send(shared.path_of(&name())));
        let early = answer.recv_timeout(Duration::from_millis(100));
        go_on.send(()).expect("the reader waits");
        assert!(early.is_err(), "an answer without the table: {early:?}");
        let path = answer.recv_timeout(LONG).expect("an answer");
        assert_eq!(path.expect("it is found").as_str(), "king.glb");
    });
}
