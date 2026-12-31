//! What the log says about a material that a model file may leave out of the reflections of the
//! screen (REQ-RND-175). A program of its own, since a program has one logger.

use std::sync::Mutex;

use vibe_assets::GltfLoader;

/// The warnings so far.
static WARNINGS: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Collect;

impl log::Log for Collect {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Warn
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            let mut warnings = WARNINGS.lock().expect("no test has failed with it");
            warnings.push(record.args().to_string());
        }
    }

    fn flush(&self) {}
}

/// The warnings about a file whose only material, "rock", has these `extras`.
fn warnings(extras: &str) -> Vec<String> {
    let file = format!(
        r#"{{"asset":{{"version":"2.0"}},"materials":[{{"name":"rock","extras":{extras}}}]}}"#
    );
    GltfLoader::load_from_bytes(file.as_bytes()).expect("the file is read");
    std::mem::take(&mut *WARNINGS.lock().expect("no test has failed with it"))
}

// REQ-RND-175, criterion 5
#[test]
fn req_rnd_175_a_value_that_is_no_yes_or_no_is_reported() {
    log::set_logger(&Collect).expect("the only logger of this program");
    log::set_max_level(log::LevelFilter::Warn);
    for (extras, says) in [
        (r#"{"screen_reflections":"no"}"#, r#""no""#),
        (r#"{"screen_reflections":0}"#, "0"),
    ] {
        let warnings = warnings(extras);
        assert_eq!(warnings.len(), 1, "{extras}: {warnings:?}");
        assert!(warnings[0].contains("'rock'"), "{warnings:?}");
        let expected = format!("screen_reflections {says}");
        assert!(warnings[0].contains(&expected), "{warnings:?}");
    }
    for extras in [
        r#"{"screen_reflections":false}"#,
        r#"{"screen_reflections":true}"#,
        r#"{"other":1}"#,
        "7",
    ] {
        assert_eq!(warnings(extras), [""; 0], "{extras}");
    }
}
