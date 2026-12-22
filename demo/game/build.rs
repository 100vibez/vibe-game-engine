//! Writes the revision of the source that the program is built from into the program, as
//! `VIBE_DEMO_REVISION`: the commit of `HEAD`, or `unknown` without git. A replay prints it,
//! so that a run of a build names the commit that it ran (REQ-DEMO-018, criterion 5).

use std::process::Command;

fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_owned())
}

fn main() {
    let revision = git(&["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=VIBE_DEMO_REVISION={revision}");
    println!("cargo:rerun-if-changed=build.rs");
    let reference = git(&["symbolic-ref", "-q", "HEAD"]);
    let watched = ["HEAD", "packed-refs"].into_iter().map(str::to_owned);
    for path in watched.chain(reference) {
        if let Some(file) = git(&["rev-parse", "--git-path", &path]) {
            println!("cargo:rerun-if-changed={file}");
        }
    }
}
