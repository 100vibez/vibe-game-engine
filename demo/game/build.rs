//! Writes the revision of the source that the program is built from into the program, as
//! `VIBE_DEMO_REVISION`: the commit of `HEAD`, with `-dirty` after it when the files that make
//! the program or the project that a build packs differ from that commit (the tests and
//! benchmarks of the crates do not count), or `unknown`
//! without git. A replay prints it, so that a run of a build names the source that it ran
//! (REQ-DEMO-018, criterion 5).
//!
//! The script runs again when the commit changes or any of those files does, so the mark is
//! that of the files that the program was built from.

use std::process::Command;

/// The files that make the program, and those of the project that a build packs.
const SOURCES: [&str; 10] = [
    "build.rs",
    "Cargo.toml",
    "src",
    "../../Cargo.toml",
    "../../Cargo.lock",
    "../../crates",
    "../project/Demo.vproject",
    "../project/Config",
    "../project/Content/Scenes",
    "../project/Components.vtypes",
];

/// What the folders of [`SOURCES`] hold that is not built into the program: the tests and
/// benchmarks of the crates.
const NOT_SOURCES: [&str; 2] = [
    ":(exclude,glob)../../crates/*/tests/**",
    ":(exclude,glob)../../crates/*/benches/**",
];

fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_owned())
}

fn main() {
    for source in SOURCES {
        println!("cargo:rerun-if-changed={source}");
    }
    let reference = git(&["symbolic-ref", "-q", "HEAD"]);
    let watched = ["HEAD", "packed-refs"].into_iter().map(str::to_owned);
    for path in watched.chain(reference) {
        if let Some(file) = git(&["rev-parse", "--git-path", &path]) {
            println!("cargo:rerun-if-changed={file}");
        }
    }
    let Some(commit) = git(&["rev-parse", "HEAD"]) else {
        println!("cargo:rustc-env=VIBE_DEMO_REVISION=unknown");
        return;
    };
    let mut status = vec!["status", "--porcelain", "--untracked-files=all", "--"];
    status.extend(SOURCES);
    status.extend(NOT_SOURCES);
    let changed = git(&status).is_none_or(|changes| !changes.is_empty());
    let mark = if changed { "-dirty" } else { "" };
    println!("cargo:rustc-env=VIBE_DEMO_REVISION={commit}{mark}");
}
