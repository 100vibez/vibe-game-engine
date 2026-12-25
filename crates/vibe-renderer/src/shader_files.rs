//! The shader files of the renderer: the copies in the program, or the files of the sources
//! while a program built for development runs (ADR-0115, option 7.4; ADR-0121; REQ-RND-074).
//!
//! Every shader of `src/shaders/` is taken with `shader_file!`, which gives the copy that
//! `include_str!` put into the program. A program built with debug assertions (the `dev`
//! profile) that is started with [`SHADER_SOURCES`] naming the folder `src/shaders/` of this
//! crate reads each file from there instead, looks at the times of the files it read ten times
//! a second, and makes the passes that read a changed file again at the next frame. A shader
//! that does not compile is reported in the log, with its file, line and message, and the pass
//! keeps what it had. A program built without debug assertions has none of this code, and
//! neither has a program built for a browser, which has no files to read and no thread to
//! look at them with (REQ-CORE-033, ADR-0185).
//!
//! The files are read while a pass is made (an attempt, see `live.rs`): what is read at
//! another time is the copy of the program, so that a pipeline that is made later is never
//! made from a file that does not compile.

use std::borrow::Cow;

use wgpu::Device;

#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
mod kept;
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
mod live;
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
mod report;
#[cfg(all(test, debug_assertions))]
mod tests;

/// The environment variable that names the folder of the renderer's shaders,
/// `crates/vibe-renderer/src/shaders`, for a program built with debug assertions. Such a
/// program reads its shaders from there and makes its pipelines again when a file changes.
/// A program built without debug assertions ignores it, and so does one built for a browser.
pub const SHADER_SOURCES: &str = "VIBE_SHADER_SOURCES";

/// Whether this build reads its shaders from [`SHADER_SOURCES`]: a build with debug
/// assertions does, a shipped build does not. A build for a browser never does: it has no
/// files and no second thread (REQ-CORE-033).
pub const READS_SHADER_SOURCES: bool = cfg!(all(debug_assertions, not(target_arch = "wasm32")));

/// The text of a shader file of `src/shaders/`, by its path in that folder: the copy in the
/// program, or the file of the sources while a pass is made in a program that reads them.
macro_rules! shader_file {
    ($path:literal) => {
        $crate::shader_files::text(
            $path,
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/shaders/", $path)),
        )
    };
}
#[cfg(all(test, debug_assertions))]
pub(crate) use shader_file;

/// A shader module from the shader file `path` of `src/shaders/`, as `shader_file!` gives
/// it, with the label `label`.
macro_rules! shader_module {
    ($device:expr, $path:literal, $label:expr) => {
        $crate::shader::create_shader_module($device, &shader_file!($path), $label)
    };
}

/// The folder that the shaders are read from, when this program reads them from the sources:
/// the one that [`SHADER_SOURCES`] names, if it is a folder. The first call starts the look
/// at the files.
#[must_use]
pub fn shader_folder() -> Option<&'static std::path::Path> {
    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    {
        live::folder().map(live::Folder::path)
    }
    #[cfg(not(all(debug_assertions, not(target_arch = "wasm32"))))]
    {
        None
    }
}

/// The text of the shader file `path`, whose copy in the program is `embedded`.
#[must_use]
pub(crate) fn text(path: &'static str, embedded: &'static str) -> Cow<'static, str> {
    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    {
        live::text(path, embedded)
    }
    #[cfg(not(all(debug_assertions, not(target_arch = "wasm32"))))]
    {
        let _ = path;
        Cow::Borrowed(embedded)
    }
}

/// Notes the whole text of a shader module that is made, so that an error in it can be found
/// in its file.
pub(crate) fn note_module(label: &str, source: &str) {
    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    live::note_module(label, source);
    #[cfg(not(all(debug_assertions, not(target_arch = "wasm32"))))]
    let _ = (label, source);
}

/// The shader files that something was made from, with the change of each that it saw.
#[derive(Debug, Default)]
pub(crate) struct Record {
    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    read: live::Read,
}

/// Makes `make`, the pipelines of `what`, from the files of the sources when the program reads
/// them. When they do not compile, the error is reported and `make` is made from the copies
/// in the program; the record then waits for the next change of a file.
pub(crate) fn made<T>(device: &Device, what: &str, make: impl Fn() -> T) -> (T, Record) {
    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    {
        live::made(device, what, make)
    }
    #[cfg(not(all(debug_assertions, not(target_arch = "wasm32"))))]
    {
        let _ = (device, what);
        (make(), Record::default())
    }
}

/// Makes `make` again, when a file that `record` names changed since. `None` when none
/// changed, and when the changed files do not compile: the error is reported, and the caller
/// keeps what it has.
pub(crate) fn remade<T>(
    device: &Device,
    what: &str,
    record: &mut Record,
    make: impl Fn() -> T,
) -> Option<T> {
    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    {
        live::remade(device, what, record, make)
    }
    #[cfg(not(all(debug_assertions, not(target_arch = "wasm32"))))]
    {
        let _ = (device, what, record, make);
        None
    }
}

/// [`made`] for the node of a pass, which the frame keeps in `slot`: the record is kept
/// beside the slot, for [`remade_node`].
pub(crate) fn made_node<N: Send + 'static>(
    device: &Device,
    what: &str,
    slot: &crate::KeptNode<N>,
    make: impl Fn() -> N,
) -> N {
    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    {
        kept::made(device, what, slot, make)
    }
    #[cfg(not(all(debug_assertions, not(target_arch = "wasm32"))))]
    {
        let _ = (device, what, slot);
        make()
    }
}

/// [`remade`] for the node of a pass in `slot`, made with [`made_node`].
pub(crate) fn remade_node<N: Send + 'static>(
    device: &Device,
    what: &str,
    slot: &crate::KeptNode<N>,
    make: impl Fn() -> N,
) -> Option<N> {
    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    {
        kept::remade(device, what, slot, make)
    }
    #[cfg(not(all(debug_assertions, not(target_arch = "wasm32"))))]
    {
        let _ = (device, what, slot, make);
        None
    }
}

/// A shipped build has none of the code that reads the sources: the variable changes
/// nothing (REQ-RND-074). Run with `cargo test --release`.
#[cfg(all(test, not(debug_assertions)))]
mod shipped_tests {
    use super::*;

    #[test]
    fn req_rnd_074_a_shipped_build_reads_no_shader_folder() {
        let folder = std::env::temp_dir();
        std::env::set_var(SHADER_SOURCES, &folder);
        assert!(!READS_SHADER_SOURCES);
        assert_eq!(shader_folder(), None);
        let text = shader_file!("blit.wgsl");
        assert!(matches!(text, Cow::Borrowed(_)), "the copy in the program");
    }
}
