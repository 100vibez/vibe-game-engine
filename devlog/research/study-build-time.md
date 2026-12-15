# Study: The Time of a Build of the Game, and of a Change of a Scene During Play

| Field | Value |
|---|---|
| State | Measured. The decision is [ADR-0115](../../docs/decisions/ADR-0115-changes-to-a-scene-reach-the-running-game.md), accepted; its step 6, the `dev` profile, was measured again and made (#925, "Step 6" below) |
| Started | 2026-12-15, issue #864 |
| Machine | The M5 (10 cores: 4 performance, 6 efficiency; 32 GB), macOS, Rust 1.100.1 stable and 1.102.0-nightly of 2026-12-11, the system's linker (`ld-27200`) |

## Question

How long does a build of the demo take after a change, where does the time go, what makes it shorter, and what can change in the running game without one? ADR-0115 has the conclusions; this note has the method and every run.

## Method

- A worktree of `develop` at e3c8e6e9 with its own `target`, built once from nothing. Every run is `cargo build -p vibe-demo --timings` in the `dev` profile, as Play and the build in the background (ADR-0114) run it.
- A change is a function added to the end of a file, a new one each run:

  ```rust
  #[allow(dead_code)]
  pub fn vibe_probe_N() -> u64 { N }
  ```

  or `// probe N` added to the end of `crates/vibe-renderer/src/shaders/fxaa.wgsl`. ADR-0076 measured the same kind of change. The files were put back with `git checkout` afterwards.
- The time is the wall time of Cargo, from its start to its end. The load is the one-minute load average before and after the run. Other sessions built and ran the engine at the same time; the load went from 6 to 62.
- The time of each crate is from Cargo's report of `--timings`. The link is timed by a wrapper given as the linker (`CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER`), which calls `cc` as rustc does and writes the time; a variable that Cargo does not see makes it call `cc --ld-path=<toolchain>/gcc-ld/ld64.lld` instead. Giving a linker counts as a change of every crate for Cargo, so the whole target was built once more with the wrapper, and every number after the first table is with it.
- The passes of the compiler are from `cargo rustc -p <crate> -- -Z time-passes` on the stable compiler with `RUSTC_BOOTSTRAP=1`.
- Each other setting was measured in a target folder of its own, a copy of the first made with `cp -Rc` (a clone of the file system, built nothing again when nothing changed), with environment variables: `CARGO_PROFILE_DEV_LTO=off`, `CARGO_PROFILE_DEV_OPT_LEVEL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `RUSTC_BOOTSTRAP=1 RUSTFLAGS=-Zthreads=8`, `RUSTC_BOOTSTRAP=1 RUSTFLAGS=-Zshare-generics=y`. The setting of `opt-level` and `debug` holds for the workspace's crates only, as `[profile.dev.package."*"]` keeps the dependencies' own.
- **The engine as one dynamic library** was built in a copy of the sources outside the repository, with a crate `vibe-engine-dylib` (`crate-type = ["dylib"]`, depending on `vibe-engine`, its code `use vibe_engine;`) that the game depends on and names (`use vibe_engine_dylib as _;`). The program then loads `libvibe_engine_dylib.dylib` and the standard library's `.dylib` (`otool -L`).
- **Cranelift**: the component `rustc-codegen-cranelift` of the nightly toolchain, added for the measurement and removed after it, and `cargo +nightly -Zcodegen-backend build --config 'profile.dev.codegen-backend="cranelift"' --config 'profile.dev.package."*".codegen-backend="llvm"'`: the workspace's crates through Cranelift, the dependencies through LLVM. The demo built this way ran and drew the Courtyard (`VIBE_RENDER_CAPTURE_FRAME=120`).

## The passes of the compiler

A change of `crates/vibe-engine/src/lib.rs`, two runs at a load of 18 to 19:

| Pass | Run 1 | Run 2 |
|---|---|---|
| Total of the crate | 3.23 s | 3.35 s |
| `LLVM_thinlto` (in `finish_ongoing_codegen`) | 2.47 s | 2.57 s |
| `generate_crate_metadata` | 0.22 s | 0.23 s |
| `codegen_crate` | 0.17 s | 0.19 s |
| `LLVM_passes` | 0.13 s | 0.15 s |

The program of the demo after a change of `main.rs`: 0.46 s for the crate, of which 0.24 s is the link (`run_linker` 0.23 s) and 0.11 s the expansion of macros.

## The link

The demo's program is 47.6 MB in the `dev` profile. Five links in turns, each after a change of `main.rs`, at a load of about 30:

| Linker | Time |
|---|---|
| The system's (`cc`, `ld-27200`) | 0.193, 0.194, 0.194, 0.189, 0.188 s |
| LLVM's (`ld64.lld` of the toolchain) | 0.728, 0.294, 0.291, 0.287, 0.291 s |

With the engine as a dynamic library, the program links in 0.095 to 0.120 s, and the library in 0.288 to 0.378 s.

## All runs

Each line is one build: what changed, its time, Cargo's exit code, the number of crates compiled, and the load before and after; the line below it has the time of each crate compiled, from `--timings` (`(bin)` is the program, the other `vibe-demo` the game's library). Under a setting, "full build" is the build of every crate in its own folder.

```text
== every crate, nothing built yet
cold dev build vibe-demo  99.49 s  rc=0  units=308  load 6.32->21.66
== today's profile, the system's linker as rustc calls it (no wrapper)
no change #1  0.18 s  rc=0  compiled=0  load 7.43->7.43
no change #2  0.16 s  rc=0  compiled=0  load 7.43->7.43
no change #3  0.20 s  rc=0  compiled=0  load 7.43->7.43
demo main.rs #1  0.52 s  rc=0  compiled=1  load 7.43->7.43
    units: vibe-demo(bin) 0.35
demo main.rs #2  0.53 s  rc=0  compiled=1  load 7.43->7.43
    units: vibe-demo(bin) 0.35
demo main.rs #3  0.59 s  rc=0  compiled=1  load 7.43->7.43
    units: vibe-demo(bin) 0.39
demo lib.rs #1  0.88 s  rc=0  compiled=1  load 7.43->7.31
    units: vibe-demo 0.29, vibe-demo(bin) 0.36
demo lib.rs #2  0.70 s  rc=0  compiled=1  load 7.31->7.31
    units: vibe-demo 0.21, vibe-demo(bin) 0.31
demo lib.rs #3  0.68 s  rc=0  compiled=1  load 7.31->7.31
    units: vibe-demo 0.20, vibe-demo(bin) 0.32
vibe-engine lib.rs #1  3.09 s  rc=0  compiled=2  load 7.05->7.05
    units: vibe-engine 2.59, vibe-demo 0.48, vibe-demo(bin) 0.32
vibe-engine lib.rs #2  4.32 s  rc=0  compiled=2  load 7.05->6.72
    units: vibe-engine 3.78, vibe-demo 0.24, vibe-demo(bin) 0.34
vibe-engine lib.rs #3  3.49 s  rc=0  compiled=2  load 6.72->7.63
    units: vibe-engine 3.00, vibe-demo 0.26, vibe-demo(bin) 0.31
vibe-renderer lib.rs #1  2.31 s  rc=0  compiled=4  load 7.63->7.63
    units: vibe-renderer 1.28, vibe-scene 0.58, vibe-engine 0.93, vibe-demo 0.26, vibe-demo(bin) 0.31
vibe-renderer lib.rs #2  2.20 s  rc=0  compiled=4  load 7.63->7.42
    units: vibe-renderer 1.13, vibe-scene 0.49, vibe-engine 0.95, vibe-demo 0.27, vibe-demo(bin) 0.31
vibe-renderer lib.rs #3  2.21 s  rc=0  compiled=4  load 7.42->7.42
    units: vibe-renderer 1.15, vibe-scene 0.53, vibe-engine 0.97, vibe-demo 0.26, vibe-demo(bin) 0.31
shader fxaa.wgsl #1  2.17 s  rc=0  compiled=4  load 7.42->7.14
    units: vibe-renderer 1.49, vibe-scene 0.42, vibe-engine 1.00, vibe-demo 0.29, vibe-demo(bin) 0.31
shader fxaa.wgsl #2  2.17 s  rc=0  compiled=4  load 7.14->7.14
    units: vibe-renderer 1.49, vibe-scene 0.44, vibe-engine 0.95, vibe-demo 0.27, vibe-demo(bin) 0.32
shader fxaa.wgsl #3  2.14 s  rc=0  compiled=4  load 7.14->7.05
    units: vibe-renderer 1.49, vibe-scene 0.43, vibe-engine 0.94, vibe-demo 0.29, vibe-demo(bin) 0.31
== every crate again, with the timing wrapper as the linker: 81 s (Cargo's own time), load about 7
== baseline (stable, dev profile as in Cargo.toml)
base no change #1  0.24 s  rc=0  compiled=0  load 38.83->38.83
base demo lib.rs #1  0.72 s  rc=0  compiled=1  load 38.83->38.83
    units: vibe-demo 0.23, vibe-demo(bin) 0.34
base demo lib.rs #2  0.71 s  rc=0  compiled=1  load 38.83->38.83
    units: vibe-demo 0.21, vibe-demo(bin) 0.33
base demo lib.rs #3  0.73 s  rc=0  compiled=1  load 38.83->38.83
    units: vibe-demo 0.22, vibe-demo(bin) 0.33
base vibe-engine lib.rs #1  3.55 s  rc=0  compiled=2  load 38.83->36.12
    units: vibe-engine 3.04, vibe-demo 0.29, vibe-demo(bin) 0.34
base vibe-engine lib.rs #2  3.25 s  rc=0  compiled=2  load 36.12->34.75
    units: vibe-engine 2.74, vibe-demo 0.27, vibe-demo(bin) 0.33
base vibe-engine lib.rs #3  3.15 s  rc=0  compiled=2  load 34.75->34.75
    units: vibe-engine 2.63, vibe-demo 0.34, vibe-demo(bin) 0.34
base vibe-renderer lib.rs #1  2.62 s  rc=0  compiled=4  load 34.75->32.37
    units: vibe-renderer 1.58, vibe-scene 0.72, vibe-engine 1.06, vibe-demo 0.29, vibe-demo(bin) 0.33
base vibe-renderer lib.rs #2  2.80 s  rc=0  compiled=4  load 32.37->30.10
    units: vibe-renderer 2.01, vibe-scene 0.71, vibe-engine 1.08, vibe-demo 0.31, vibe-demo(bin) 0.35
base vibe-renderer lib.rs #3  2.72 s  rc=0  compiled=4  load 30.10->30.10
    units: vibe-renderer 1.48, vibe-scene 0.70, vibe-engine 1.01, vibe-demo 0.30, vibe-demo(bin) 0.35
base shader #1  2.34 s  rc=0  compiled=4  load 30.10->29.29
    units: vibe-renderer 1.58, vibe-scene 0.48, vibe-engine 1.06, vibe-demo 0.33, vibe-demo(bin) 0.35
base shader #2  2.42 s  rc=0  compiled=4  load 29.29->29.29
    units: vibe-renderer 1.63, vibe-scene 0.52, vibe-engine 1.07, vibe-demo 0.33, vibe-demo(bin) 0.34
base shader #3  2.36 s  rc=0  compiled=4  load 29.29->27.98
    units: vibe-renderer 1.55, vibe-scene 0.49, vibe-engine 1.10, vibe-demo 0.32, vibe-demo(bin) 0.35
== lto off
lto-off full rebuild  81.56 s  rc=0  units=308  load 27.98->21.13
lto-off no change #1  0.35 s  rc=0  compiled=0  load 21.13->21.13
lto-off demo lib.rs #1  0.72 s  rc=0  compiled=1  load 21.13->21.13
    units: vibe-demo 0.19, vibe-demo(bin) 0.37
lto-off demo lib.rs #2  0.72 s  rc=0  compiled=1  load 21.13->21.13
    units: vibe-demo 0.19, vibe-demo(bin) 0.35
lto-off demo lib.rs #3  0.73 s  rc=0  compiled=1  load 21.13->21.13
    units: vibe-demo 0.19, vibe-demo(bin) 0.35
lto-off vibe-engine lib.rs #1  1.41 s  rc=0  compiled=2  load 21.13->19.76
    units: vibe-engine 0.86, vibe-demo 0.25, vibe-demo(bin) 0.36
lto-off vibe-engine lib.rs #2  1.45 s  rc=0  compiled=2  load 19.76->19.76
    units: vibe-engine 0.89, vibe-demo 0.23, vibe-demo(bin) 0.35
lto-off vibe-engine lib.rs #3  1.40 s  rc=0  compiled=2  load 19.76->19.76
    units: vibe-engine 0.85, vibe-demo 0.24, vibe-demo(bin) 0.37
lto-off vibe-renderer lib.rs #1  2.18 s  rc=0  compiled=4  load 19.76->18.50
    units: vibe-renderer 0.76, vibe-scene 0.39, vibe-engine 0.86, vibe-demo 0.25, vibe-demo(bin) 0.36
lto-off vibe-renderer lib.rs #2  2.13 s  rc=0  compiled=4  load 18.50->18.50
    units: vibe-renderer 0.72, vibe-scene 0.38, vibe-engine 0.85, vibe-demo 0.24, vibe-demo(bin) 0.35
lto-off vibe-renderer lib.rs #3  2.12 s  rc=0  compiled=4  load 18.50->17.26
    units: vibe-renderer 0.71, vibe-scene 0.39, vibe-engine 0.85, vibe-demo 0.23, vibe-demo(bin) 0.36
lto-off shader #1  2.14 s  rc=0  compiled=4  load 17.26->17.26
    units: vibe-renderer 0.67, vibe-scene 0.41, vibe-engine 0.88, vibe-demo 0.23, vibe-demo(bin) 0.36
lto-off shader #2  2.11 s  rc=0  compiled=4  load 17.26->17.26
    units: vibe-renderer 0.65, vibe-scene 0.39, vibe-engine 0.87, vibe-demo 0.24, vibe-demo(bin) 0.36
lto-off shader #3  2.17 s  rc=0  compiled=4  load 17.26->16.36
    units: vibe-renderer 0.66, vibe-scene 0.39, vibe-engine 0.91, vibe-demo 0.24, vibe-demo(bin) 0.37
== opt-level 0 for the workspace's crates
opt0 rebuild  12.65 s  rc=0  units=11  load 12.65->12.41
opt0 no change #1  0.21 s  rc=0  compiled=0  load 12.41->12.41
opt0 demo lib.rs #1  1.02 s  rc=0  compiled=1  load 12.41->11.81
    units: vibe-demo 0.29, vibe-demo(bin) 0.52
opt0 demo lib.rs #2  0.90 s  rc=0  compiled=1  load 11.81->11.81
    units: vibe-demo 0.25, vibe-demo(bin) 0.46
opt0 demo lib.rs #3  0.82 s  rc=0  compiled=1  load 11.81->11.81
    units: vibe-demo 0.24, vibe-demo(bin) 0.41
opt0 vibe-engine lib.rs #1  1.70 s  rc=0  compiled=2  load 11.81->11.81
    units: vibe-engine 1.13, vibe-demo 0.26, vibe-demo(bin) 0.39
opt0 vibe-engine lib.rs #2  1.44 s  rc=0  compiled=2  load 11.81->11.19
    units: vibe-engine 0.87, vibe-demo 0.28, vibe-demo(bin) 0.40
opt0 vibe-engine lib.rs #3  1.53 s  rc=0  compiled=2  load 11.19->11.19
    units: vibe-engine 0.95, vibe-demo 0.29, vibe-demo(bin) 0.41
opt0 vibe-renderer lib.rs #1  2.31 s  rc=0  compiled=4  load 11.19->11.19
    units: vibe-renderer 0.76, vibe-scene 0.43, vibe-engine 0.90, vibe-demo 0.29, vibe-demo(bin) 0.42
opt0 vibe-renderer lib.rs #2  2.36 s  rc=0  compiled=4  load 11.19->10.69
    units: vibe-renderer 0.82, vibe-scene 0.45, vibe-engine 0.88, vibe-demo 0.30, vibe-demo(bin) 0.43
opt0 vibe-renderer lib.rs #3  2.23 s  rc=0  compiled=4  load 10.69->10.69
    units: vibe-renderer 0.76, vibe-scene 0.43, vibe-engine 0.83, vibe-demo 0.28, vibe-demo(bin) 0.42
opt0 shader #1  2.24 s  rc=0  compiled=4  load 10.69->10.08
    units: vibe-renderer 0.65, vibe-scene 0.43, vibe-engine 0.85, vibe-demo 0.29, vibe-demo(bin) 0.45
opt0 shader #2  2.19 s  rc=0  compiled=4  load 10.08->10.08
    units: vibe-renderer 0.64, vibe-scene 0.42, vibe-engine 0.85, vibe-demo 0.30, vibe-demo(bin) 0.43
opt0 shader #3  2.16 s  rc=0  compiled=4  load 10.08->9.51
    units: vibe-renderer 0.66, vibe-scene 0.42, vibe-engine 0.82, vibe-demo 0.28, vibe-demo(bin) 0.41
== debug info off for the workspace's crates
nodebug rebuild  20.34 s  rc=0  units=11  load 9.51->9.61
nodebug no change #1  0.18 s  rc=0  compiled=0  load 9.61->9.61
nodebug demo lib.rs #1  0.85 s  rc=0  compiled=1  load 9.61->9.61
    units: vibe-demo 0.23, vibe-demo(bin) 0.45
nodebug demo lib.rs #2  0.82 s  rc=0  compiled=1  load 9.61->9.61
    units: vibe-demo 0.22, vibe-demo(bin) 0.43
nodebug demo lib.rs #3  0.85 s  rc=0  compiled=1  load 9.61->9.61
    units: vibe-demo 0.22, vibe-demo(bin) 0.46
nodebug vibe-engine lib.rs #1  2.70 s  rc=0  compiled=2  load 9.61->9.56
    units: vibe-engine 2.07, vibe-demo 0.38, vibe-demo(bin) 0.45
nodebug vibe-engine lib.rs #2  2.89 s  rc=0  compiled=2  load 9.56->9.56
    units: vibe-engine 2.27, vibe-demo 0.33, vibe-demo(bin) 0.44
nodebug vibe-engine lib.rs #3  2.99 s  rc=0  compiled=2  load 9.56->9.03
    units: vibe-engine 2.37, vibe-demo 0.37, vibe-demo(bin) 0.45
nodebug vibe-renderer lib.rs #1  2.75 s  rc=0  compiled=4  load 9.03->9.27
    units: vibe-renderer 1.76, vibe-scene 0.73, vibe-engine 0.99, vibe-demo 0.29, vibe-demo(bin) 0.45
nodebug vibe-renderer lib.rs #2  2.65 s  rc=0  compiled=4  load 9.27->9.27
    units: vibe-renderer 1.74, vibe-scene 0.67, vibe-engine 1.00, vibe-demo 0.30, vibe-demo(bin) 0.46
nodebug vibe-renderer lib.rs #3  2.68 s  rc=0  compiled=4  load 9.27->9.09
    units: vibe-renderer 1.46, vibe-scene 0.71, vibe-engine 0.95, vibe-demo 0.29, vibe-demo(bin) 0.46
nodebug shader #1  2.35 s  rc=0  compiled=4  load 9.09->9.09
    units: vibe-renderer 1.44, vibe-scene 0.45, vibe-engine 1.00, vibe-demo 0.32, vibe-demo(bin) 0.44
nodebug shader #2  2.25 s  rc=0  compiled=4  load 9.09->8.76
    units: vibe-renderer 1.39, vibe-scene 0.45, vibe-engine 0.96, vibe-demo 0.30, vibe-demo(bin) 0.45
nodebug shader #3  2.49 s  rc=0  compiled=4  load 8.76->8.76
    units: vibe-renderer 1.52, vibe-scene 0.47, vibe-engine 1.04, vibe-demo 0.31, vibe-demo(bin) 0.52
== baseline again (its first build compiled the changes made meanwhile for the other settings)
base2 no change #1  9.26 s  rc=0  compiled=4  load 8.76->12.85
    units: vibe-renderer 3.64, vibe-scene 1.05, vibe-engine 7.00, vibe-demo 0.35, vibe-demo(bin) 0.67
base2 demo lib.rs #1  0.81 s  rc=0  compiled=1  load 12.85->12.85
    units: vibe-demo 0.25, vibe-demo(bin) 0.38
base2 demo lib.rs #2  0.98 s  rc=0  compiled=1  load 12.85->12.85
    units: vibe-demo 0.23, vibe-demo(bin) 0.55
base2 vibe-engine lib.rs #1  3.42 s  rc=0  compiled=2  load 12.85->13.26
    units: vibe-engine 2.82, vibe-demo 0.29, vibe-demo(bin) 0.36
base2 vibe-engine lib.rs #2  3.87 s  rc=0  compiled=2  load 13.26->14.28
    units: vibe-engine 3.30, vibe-demo 0.31, vibe-demo(bin) 0.35
base2 vibe-renderer lib.rs #1  2.58 s  rc=0  compiled=4  load 14.28->14.28
    units: vibe-renderer 1.36, vibe-scene 0.72, vibe-engine 0.96, vibe-demo 0.27, vibe-demo(bin) 0.33
base2 vibe-renderer lib.rs #2  2.66 s  rc=0  compiled=4  load 14.28->15.14
    units: vibe-renderer 1.55, vibe-scene 0.75, vibe-engine 0.95, vibe-demo 0.27, vibe-demo(bin) 0.33
base2 shader #1  2.43 s  rc=0  compiled=4  load 15.14->15.14
    units: vibe-renderer 1.62, vibe-scene 0.50, vibe-engine 1.10, vibe-demo 0.32, vibe-demo(bin) 0.34
base2 shader #2  2.73 s  rc=0  compiled=4  load 15.14->14.41
    units: vibe-renderer 1.82, vibe-scene 0.53, vibe-engine 1.28, vibe-demo 0.37, vibe-demo(bin) 0.45
== -Zthreads=8 (parallel front end)
threads full rebuild  142.65 s  rc=0  units=308  load 12.24->62.62
threads no change #1  0.44 s  rc=0  compiled=0  load 62.62->62.62
threads demo lib.rs #1  1.23 s  rc=0  compiled=1  load 62.62->62.62
    units: vibe-demo 0.58, vibe-demo(bin) 0.39
threads demo lib.rs #2  0.78 s  rc=0  compiled=1  load 62.62->62.62
    units: vibe-demo 0.22, vibe-demo(bin) 0.34
threads demo lib.rs #3  0.74 s  rc=0  compiled=1  load 62.62->59.44
    units: vibe-demo 0.22, vibe-demo(bin) 0.34
threads vibe-engine lib.rs #1  3.27 s  rc=0  compiled=2  load 59.44->59.44
    units: vibe-engine 2.76, vibe-demo 0.28, vibe-demo(bin) 0.34
threads vibe-engine lib.rs #2  2.43 s  rc=0  compiled=2  load 59.44->55.48
    units: vibe-engine 1.91, vibe-demo 0.26, vibe-demo(bin) 0.34
threads vibe-engine lib.rs #3  2.50 s  rc=0  compiled=2  load 55.48->55.48
    units: vibe-engine 2.00, vibe-demo 0.27, vibe-demo(bin) 0.32
threads vibe-renderer lib.rs #1  2.42 s  rc=0  compiled=4  load 55.48->51.44
    units: vibe-renderer 1.43, vibe-scene 0.70, vibe-engine 0.93, vibe-demo 0.29, vibe-demo(bin) 0.33
threads vibe-renderer lib.rs #2  2.55 s  rc=0  compiled=4  load 51.44->51.44
    units: vibe-renderer 1.50, vibe-scene 0.77, vibe-engine 0.91, vibe-demo 0.30, vibe-demo(bin) 0.33
threads vibe-renderer lib.rs #3  2.94 s  rc=0  compiled=4  load 51.44->47.96
    units: vibe-renderer 1.52, vibe-scene 0.72, vibe-engine 1.10, vibe-demo 0.38, vibe-demo(bin) 0.64
threads shader #1  2.74 s  rc=0  compiled=4  load 47.96->47.96
    units: vibe-renderer 2.02, vibe-scene 0.53, vibe-engine 1.01, vibe-demo 0.33, vibe-demo(bin) 0.35
threads shader #2  2.15 s  rc=0  compiled=4  load 47.96->44.52
    units: vibe-renderer 1.60, vibe-scene 0.47, vibe-engine 0.99, vibe-demo 0.32, vibe-demo(bin) 0.34
threads shader #3  2.13 s  rc=0  compiled=4  load 44.52->44.52
    units: vibe-renderer 1.48, vibe-scene 0.44, vibe-engine 0.96, vibe-demo 0.33, vibe-demo(bin) 0.35
== -Zshare-generics=y
share-generics full rebuild  87.33 s  rc=0  units=308  load 44.52->28.16
share no change #1  0.38 s  rc=0  compiled=0  load 28.16->28.16
share demo lib.rs #1  0.81 s  rc=0  compiled=1  load 28.16->28.16
    units: vibe-demo 0.26, vibe-demo(bin) 0.37
share demo lib.rs #2  0.77 s  rc=0  compiled=1  load 28.16->28.16
    units: vibe-demo 0.24, vibe-demo(bin) 0.35
share demo lib.rs #3  0.77 s  rc=0  compiled=1  load 28.16->28.16
    units: vibe-demo 0.24, vibe-demo(bin) 0.35
share vibe-engine lib.rs #1  2.01 s  rc=0  compiled=2  load 28.16->27.50
    units: vibe-engine 1.47, vibe-demo 0.45, vibe-demo(bin) 0.36
share vibe-engine lib.rs #2  1.98 s  rc=0  compiled=2  load 27.50->27.50
    units: vibe-engine 1.47, vibe-demo 0.39, vibe-demo(bin) 0.33
share vibe-engine lib.rs #3  2.39 s  rc=0  compiled=2  load 27.50->25.46
    units: vibe-engine 1.88, vibe-demo 0.39, vibe-demo(bin) 0.34
share vibe-renderer lib.rs #1  2.10 s  rc=0  compiled=4  load 25.46->25.46
    units: vibe-renderer 0.73, vibe-scene 0.42, vibe-engine 0.86, vibe-demo 0.28, vibe-demo(bin) 0.33
share vibe-renderer lib.rs #2  2.05 s  rc=0  compiled=4  load 25.46->25.46
    units: vibe-renderer 0.69, vibe-scene 0.42, vibe-engine 0.85, vibe-demo 0.27, vibe-demo(bin) 0.33
share vibe-renderer lib.rs #3  2.12 s  rc=0  compiled=4  load 25.46->23.58
    units: vibe-renderer 0.72, vibe-scene 0.48, vibe-engine 0.86, vibe-demo 0.27, vibe-demo(bin) 0.33
share shader #1  2.07 s  rc=0  compiled=4  load 23.58->23.58
    units: vibe-renderer 1.44, vibe-scene 0.45, vibe-engine 0.89, vibe-demo 0.28, vibe-demo(bin) 0.33
share shader #2  2.16 s  rc=0  compiled=4  load 23.58->22.18
    units: vibe-renderer 1.46, vibe-scene 0.43, vibe-engine 0.98, vibe-demo 0.32, vibe-demo(bin) 0.35
share shader #3  2.68 s  rc=0  compiled=4  load 22.18->22.18
    units: vibe-renderer 1.77, vibe-scene 0.46, vibe-engine 1.30, vibe-demo 0.51, vibe-demo(bin) 0.43
== engine as one dylib
dylib full build  104.86 s  rc=0  units=309  load 19.39->19.19
dylib no change #1  0.45 s  rc=0  compiled=0  load 19.19->19.19
dylib demo lib.rs #1  0.87 s  rc=0  compiled=1  load 19.19->19.19
    units: vibe-demo 0.31, vibe-demo(bin) 0.33
dylib demo lib.rs #2  0.79 s  rc=0  compiled=1  load 19.19->19.19
    units: vibe-demo 0.28, vibe-demo(bin) 0.27
dylib demo lib.rs #3  0.82 s  rc=0  compiled=1  load 19.19->19.19
    units: vibe-demo 0.29, vibe-demo(bin) 0.29
dylib vibe-engine lib.rs #1  6.53 s  rc=0  compiled=3  load 19.19->17.07
    units: vibe-engine 3.82, vibe-engine-dylib 1.87, vibe-demo 0.31, vibe-demo(bin) 0.30
dylib vibe-engine lib.rs #2  7.42 s  rc=0  compiled=3  load 17.07->17.63
    units: vibe-engine 5.00, vibe-engine-dylib 1.64, vibe-demo 0.28, vibe-demo(bin) 0.26
dylib vibe-engine lib.rs #3  6.23 s  rc=0  compiled=3  load 17.63->16.22
    units: vibe-engine 3.64, vibe-engine-dylib 1.62, vibe-demo 0.38, vibe-demo(bin) 0.39
dylib vibe-renderer lib.rs #1  5.20 s  rc=0  compiled=5  load 16.22->15.48
    units: vibe-renderer 2.22, vibe-scene 1.14, vibe-engine 1.27, vibe-engine-dylib 1.60, vibe-demo 0.28, vibe-demo(bin) 0.28
dylib vibe-renderer lib.rs #2  4.25 s  rc=0  compiled=5  load 15.48->15.48
    units: vibe-renderer 1.52, vibe-scene 0.67, vibe-engine 1.29, vibe-engine-dylib 1.28, vibe-demo 0.24, vibe-demo(bin) 0.22
dylib vibe-renderer lib.rs #3  3.90 s  rc=0  compiled=5  load 15.48->14.64
    units: vibe-renderer 1.31, vibe-scene 0.61, vibe-engine 1.11, vibe-engine-dylib 1.27, vibe-demo 0.24, vibe-demo(bin) 0.22
dylib shader #1  3.72 s  rc=0  compiled=5  load 14.64->13.79
    units: vibe-renderer 1.59, vibe-scene 0.51, vibe-engine 1.04, vibe-engine-dylib 1.29, vibe-demo 0.24, vibe-demo(bin) 0.23
dylib shader #2  3.82 s  rc=0  compiled=5  load 13.79->13.00
    units: vibe-renderer 1.59, vibe-scene 0.50, vibe-engine 1.05, vibe-engine-dylib 1.34, vibe-demo 0.25, vibe-demo(bin) 0.24
dylib shader #3  3.86 s  rc=0  compiled=5  load 13.00->12.36
    units: vibe-renderer 1.61, vibe-scene 0.52, vibe-engine 1.07, vibe-engine-dylib 1.34, vibe-demo 0.25, vibe-demo(bin) 0.23
== Cranelift for the workspace's crates (nightly)
cranelift full build  91.35 s  rc=0  units=308  load 9.80->17.76
cranelift no change #1  0.32 s  rc=0  compiled=0  load 16.90->16.90
cranelift demo lib.rs #1  1.04 s  rc=0  compiled=1  load 16.90->16.90
    units: vibe-demo 0.24, vibe-demo(bin) 0.58
cranelift demo lib.rs #2  0.83 s  rc=0  compiled=1  load 16.90->16.90
    units: vibe-demo 0.19, vibe-demo(bin) 0.45
cranelift demo lib.rs #3  0.83 s  rc=0  compiled=1  load 16.90->16.90
    units: vibe-demo 0.19, vibe-demo(bin) 0.43
cranelift vibe-engine lib.rs #1  1.47 s  rc=0  compiled=2  load 16.90->16.02
    units: vibe-engine 0.81, vibe-demo 0.24, vibe-demo(bin) 0.44
cranelift vibe-engine lib.rs #2  1.48 s  rc=0  compiled=2  load 16.02->16.02
    units: vibe-engine 0.84, vibe-demo 0.26, vibe-demo(bin) 0.43
cranelift vibe-engine lib.rs #3  1.45 s  rc=0  compiled=2  load 16.02->16.02
    units: vibe-engine 0.81, vibe-demo 0.25, vibe-demo(bin) 0.44
cranelift vibe-renderer lib.rs #1  2.34 s  rc=0  compiled=4  load 16.02->15.38
    units: vibe-renderer 0.73, vibe-scene 0.41, vibe-engine 0.91, vibe-demo 0.26, vibe-demo(bin) 0.45
cranelift vibe-renderer lib.rs #2  2.62 s  rc=0  compiled=4  load 15.38->15.38
    units: vibe-renderer 0.71, vibe-scene 0.46, vibe-engine 1.14, vibe-demo 0.35, vibe-demo(bin) 0.49
cranelift vibe-renderer lib.rs #3  2.55 s  rc=0  compiled=4  load 15.38->15.83
    units: vibe-renderer 0.72, vibe-scene 0.43, vibe-engine 0.97, vibe-demo 0.29, vibe-demo(bin) 0.56
cranelift shader #1  3.17 s  rc=0  compiled=4  load 15.83->15.20
    units: vibe-renderer 0.93, vibe-scene 0.68, vibe-engine 1.39, vibe-demo 0.29, vibe-demo(bin) 0.50
cranelift shader #2  2.57 s  rc=0  compiled=4  load 15.20->15.20
    units: vibe-renderer 0.78, vibe-scene 0.53, vibe-engine 1.02, vibe-demo 0.23, vibe-demo(bin) 0.42
cranelift shader #3  3.27 s  rc=0  compiled=4  load 15.20->15.43
    units: vibe-renderer 0.73, vibe-scene 0.52, vibe-engine 1.38, vibe-demo 0.38, vibe-demo(bin) 0.81
```

## Step 6: `lto = "off"` in the `dev` profile (#925)

ADR-0115, step 6: `lto = "off"`, kept if the frame times of the demo get worse by no more than a few percent (3 to 5 %). Measured on 2026-12-15 on the same machine, in a worktree of `develop` at a5e080ae, with the fetched content. Other sessions built, tested and drew on the machine throughout; the load average is given.

**What was active before.** `lto` was not set, so Cargo passed no `-C lto`, and rustc ran ThinLTO over the codegen units of every crate at an `opt-level` above 0 with more than one unit: the workspace's crates (incremental, many units) and the dependencies (16 units). `lto = "off"` makes Cargo pass `-C lto=off` to **every** crate of the profile, the dependencies too (seen with `cargo build -v` on `naga`), and Cargo refuses `lto` in `[profile.dev.package]`, so it cannot be set for the workspace's crates alone.

**Configurations**, each in a `target` folder of its own, built from nothing:

| Name | Settings |
|---|---|
| before | the profile of `develop` |
| after | `lto = "off"` (`CARGO_PROFILE_DEV_LTO=off`) |
| cgu1 | `lto = "off"` and `codegen-units = 1` in `[profile.dev.package."*"]`: each dependency optimised as a whole, in one unit, with no ThinLTO needed. **This is what was committed**; a build with the committed `Cargo.toml` reused every one of the 308 dependency builds of this folder |
| ws | `-C lto=off` for the workspace's crates only, through a `RUSTC_WRAPPER` that adds it when the source of the crate is a relative path: the dependencies as before. Not possible in a profile; measured to see where the cost comes from |

### Builds

As in the first part of this note: `cargo build -p vibe-demo`, one function added to the end of the file per run (`// probe N` to the shader), each run building both folders in an order that alternates; the file put back afterwards. Five runs each; median and range.

| Change | before | after | Load | before | cgu1 | Load |
|---|---|---|---|---|---|---|
| Nothing | 0.35 (0.22–0.46) s | 0.24 (0.22–0.61) s | 41 | 0.16 (0.15–0.40) s | 0.16 (0.15–0.30) s | 43–46 |
| `demo/game/src/lib.rs` | 1.26 (1.04–2.36) s | 1.09 (0.96–2.16) s | 41–43 | 0.73 (0.72–1.46) s | 0.68 (0.66–1.42) s | 40–43 |
| `crates/vibe-engine/src/lib.rs` | 2.83 (2.66–4.51) s | **1.75** (1.63–2.69) s | 35–42 | 2.93 (2.92–3.74) s | **1.35** (1.33–1.92) s | 30–37 |
| `crates/vibe-renderer/src/lib.rs` | 2.52 (2.12–3.25) s | 2.06 (2.02–4.36) s | 31–34 | 2.43 (2.40–2.90) s | 2.28 (2.21–2.46) s | 20–28 |
| `fxaa.wgsl` | 2.47 (2.42–2.56) s | 2.26 (2.22–2.35) s | 24–29 | 2.44 (2.35–2.80) s | 2.26 (2.19–2.48) s | 15–20 |

The crates compiled were the same in both: the game; `vibe-engine` and the game; `vibe-renderer`, `vibe-scene`, `vibe-engine` and the game. cgu1 and after compile the workspace's crates with the same flags.

Every crate from nothing, interleaved in two rounds (wall time, CPU time of all processes):

| | Round 1 | Round 2 |
|---|---|---|
| before | 110.1 s, 843 s CPU (load 3–36) | 117.1 s, 866 s CPU (load 28–50) |
| after | 95.6 s, 613 s CPU (load 36–47) | 80.5 s, 606 s CPU (load 34–28) |
| cgu1 | 105.2 s, 605 s CPU (load 47–37) | 81.9 s, 574 s CPU (load 36–34) |

One codegen unit per dependency does not make the build of every crate longer here: the time ThinLTO took is more than the parallel codegen it gave.

### Frames

The demo, from a program built in each folder that is the demo's game (`vibe_demo::game`) with a plugin added: the window at 1280 × 720 with `vsync: false`, `VIBE_DEMO_VIEW` (the Courtyard from `6.5,2.2,4.5` towards `-2,0.6,-12`, the Room through `VIBE_START_SCENE` from `0,1.6,3.6` towards `0,1.3,-4`), and a system at the start of each frame that notes the wall clock, the CPU time of the process and of the main thread, and the instructions and cycles that the process retired (`proc_pid_rusage`, `rusage_info_v6`). A frame counts only when the renderer drew it (its frame index went up): the window, when other windows covered it, got no texture, and those frames cost nothing. 400 drawn frames left out, then 1000 measured. The editor: `vibe_editor::window::run` on the demo project, opened on the Courtyard at 1600 × 1000, drawing frames one after the other (`exit_after_frames`), each frame of the window (`Gpu::frame`) timed the same way; the first 200 left out, 1000 measured. Neither program is in the repository. All runs under `caffeinate -d -u`, the configurations in an order that turns each round.

The value of a run is the median (or the 95th percentile) of its frames; a configuration's change is the median over rounds of its run divided by the run of before in the same round, with the range over rounds in brackets.

**Instructions retired per frame**, the one measure that the load does not move (millions; change against before):

| | before | after | cgu1 | ws |
|---|---|---|---|---|
| Courtyard, 8 rounds | 62.2 | +3.3 % [+1.2, +6.7] | | |
| Courtyard, 5 rounds | 61.8 | +3.8 % [+0.9, +5.8] | +0.0 % [−5.0, +1.7] | +2.2 % [−4.0, +3.6] |
| Courtyard, 8 more rounds | 62.1 | | −0.5 % [−4.5, +3.1] | |
| Room, 8 rounds | 28.9 | +3.4 % [−1.0, +6.0] | | |
| Room, 5 rounds | 29.4 | −0.2 % [−5.7, +4.6] | −0.7 % [−7.7, +3.8] | +0.2 % [−5.8, +3.7] |
| Editor, 8 rounds | 81.1 | +5.6 % [+3.8, +6.4] | | |
| Editor, 5 rounds | 80.4 | +5.2 % [+2.2, +7.2] | +1.4 % [−1.8, +2.2] | +2.6 % [+0.8, +3.5] |

`lto = "off"` alone costs 3 to 6 % more work in a frame, most of it in the dependencies (ws, which keeps their ThinLTO, costs about half), and the editor, whose frame is mostly its interface library, the most. With one unit per dependency the work is that of before.

**Time between frames**, ms, median of the run medians (range of the runs), and the change:

| | before | after | cgu1 | ws |
|---|---|---|---|---|
| Courtyard, 5 rounds | 18.3 (17.8–37.1) | 33.5 (22.6–47.5), +24 % [−30, +167] | 21.2 (20.1–49.0), +11 % [−45, +176] | 28.7 (19.7–49.4), +58 % [−47, +178] |
| Courtyard, 8 more rounds | 40.1 (18.0–66.4) | | 41.5 (17.8–66.0), −0.4 % [−63, +169] | |
| Room, 5 rounds | 35.4 (20.5–38.1) | 27.6 (18.6–33.8), −4.4 % [−51, +16] | 33.3 (18.2–41.7), −1.8 % [−52, +75] | 33.1 (17.5–48.8), −2.3 % [−52, +105] |
| Editor, 5 rounds | 17.7 (16.7–34.6) | 16.7 (16.7–29.0), −4.7 % [−52, +0.2] | 16.8 (16.7–33.5), −0.2 % [−52, +0.4] | 16.8 (16.7–34.3), +0.1 % [−51, +21] |

The time between frames cannot show a change of a few percent on this machine. A run sits at about 18, 34, 48 or 66 ms (the demo; the editor at 16.7 or 33.4 ms, its vertical sync), and which one depends on what the other sessions drew on the GPU at that time, not on the build, nor on the load average: at a load of 3 to 5 the same program gave 18 ms in one run and 49 ms in the next. The CPU time of a frame (process: 8 to 13 ms in the Courtyard, 5 to 7 ms in the Room, 9 to 15 ms in the editor; main thread 2 to 9 ms) is below the time of a frame and moved by 10 to 50 % between runs of the same program, as the threads went to performance or efficiency cores.

**Decision**: cgu1, committed. A change of `vibe-engine` builds in 1.35 s instead of 2.93 s, the work of a frame is unchanged within ±3 %, and every crate builds sooner. `lto = "off"` alone was over the limit for the editor (+5.2 to 5.6 %).

The pictures of the Courtyard and the Room at frame 300 from the two programs of `vibe-demo` show the same picture; they differ only by the noise of the probes.
