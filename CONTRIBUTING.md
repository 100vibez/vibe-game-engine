# Development Lifecycle & Quality Assurance Process (Rust)

## 1. Purpose

This document defines the **mandatory development process, tooling, and quality gates** used to ensure:

- High code quality and maintainability
- Strong correctness and safety guarantees
- Consistent architecture and design discipline
- Secure and auditable dependency management
- Reproducible and enforceable standards via CI/CD

All contributors **must follow this process**.
Any deviation requires explicit approval from the maintainers.

---

## 2. Core Principles

1. **Automation over convention**
   All rules must be enforced by tools, not human discipline.

2. **Fail fast, fail early**
   Errors must be caught at commit time or CI time — never during integration.

3. **Unsafe code is exceptional**
   Unsafe Rust is allowed only where justified, isolated, and reviewed.

4. **Architecture is enforced structurally**
   Crate boundaries, dependency direction, and API exposure are intentional.

5. **CI is the source of truth**
   If CI fails, the code is not considered valid.

---

## 3. Repository & Workspace Structure

### 3.1 Workspace Organization

- The project is organized as a **Cargo workspace**
- Each architectural layer should be its **own crate**
- Dependency direction must be strictly controlled

The crates are listed in `AGENTS.md`, section "Crate Structure".

### 3.3 Files of Games

The models and pictures of a game are under `games/`, not in a crate, and the large ones are kept by Git LFS. Install it once with `git lfs install`; without it a checkout has pointers in the place of those files, the programs draw their plain fallback, and `git add` of a new model would put the whole file into git. No test reads `games/`, and CI does not fetch the files of Git LFS. The layout and the rules are in [`games/README.md`](games/README.md).

### 3.2 Unsafe Code Policy

- `unsafe` is used only where nothing else works. Today that is the border to the ECS library in
  `crates/vibe-ecs/` ([ADR-0012](docs/decisions/ADR-0012-ecs-border.md)), the
  creation of the window surface in `crates/vibe-renderer/src/context.rs`, and the frames of a
  game that the editor shows as IOSurfaces on macOS, in
  `crates/vibe-engine/src/editor_channel/surface_frames/`: calls of `objc2-metal`,
  `objc2-io-surface` and `mach2` that those crates mark unsafe, and two functions of IOSurface
  that they do not cover without other features
  ([ADR-0137](docs/decisions/ADR-0137-frames-as-iosurfaces-on-macos.md)), and shared Vulkan
  frames on Linux in `crates/vibe-engine/src/editor_channel/vulkan_frames/`: Vulkan image
  allocation and ownership barriers through `ash` and descriptor transport through `libc`
  ([ADR-0169](docs/decisions/ADR-0169-frames-as-shared-vulkan-memory-on-linux.md)), and the
  experimental ray-query feature opt-in in `crates/vibe-renderer/src/rays/hardware.rs`
  ([ADR-0170](docs/decisions/ADR-0170-renderer-ray-queries-and-scene.md))
- No tool enforces this; review does
- Unsafe usage must include:

  - Safety invariants documentation
  - Dedicated tests
  - Code review by a maintainer

---

## 4. Development Workflow

### 4.1 Local Development (Mandatory)

Before pushing any commit, developers **must run**:

```bash
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo test
python3 scripts/code_standards.py
```

See [section 10.1](#101-checks-by-event) for the checks CI runs on each event.

### 4.2 Debug Information

Development builds keep little debug information, so that the `target` directory stays small (about 5 GB for the tests of the workspace instead of 23 GB):

- The workspace's own code has line tables only. A panic or a backtrace names file and line, but a debugger shows no variables.
- Dependencies have no debug information. Their frames in a backtrace have no file and line.

For a debugging session, build with full debug information for the workspace, and for dependencies too if needed:

```bash
CARGO_PROFILE_DEV_DEBUG=true cargo test -p vibe-editor
CARGO_PROFILE_DEV_DEBUG=true cargo test -p vibe-editor --config 'profile.dev.package."*".debug=true'
```

This rebuilds what it changes and adds to `target`; `cargo clean` afterwards gives the space back. The profiles are defined in the root `Cargo.toml` only.

Development builds are optimised, the workspace's own code at `opt-level = 1` and dependencies at `opt-level = 2`, without link-time optimisation (`lto = "off"`): rustc otherwise runs ThinLTO over the codegen units of each optimised crate, and that was most of the time of a rebuild after a change of an engine crate (1.35 s instead of 2.9 s for `vibe-engine`). Dependencies are compiled in one codegen unit each instead, so that they run as fast as they did with ThinLTO. Measured in ADR-0115, step 6.

Build output that no build uses any more stays on disk: the `target` directory of a worktree whose directory was left behind after git stopped listing it, and output of a toolchain that was updated or removed. `python3 scripts/stale_build_output.py` lists both with their sizes and changes nothing; with `--remove` it removes what it listed. It looks only at the default `target` directory of each worktree, and removes nothing a build of an installed toolchain could still use.

Release builds (`--release`) are optimised for speed and keep their symbols, so that times measured with them are the times of the engine and a profiler can name the functions. A wasm build that is to be small uses `--profile wasm-release`.

---

## 5. Code Style Guidelines

### 5.1 File & Function Length

| Measure | Target | Maximum |
|---------|--------|---------|
| File length | < 500 lines | 1000 lines (requires justification) |
| Function length | < 50 lines | 100 lines (requires justification) |
| Nesting depth | <= 4 levels | Extract helpers or use early returns |

CI checks these limits, and the rule against `.unwrap()` outside tests, with `python3 scripts/code_standards.py`. Code written before the check breaks them, so the violations of each file are recorded in `scripts/code_standards_baseline.json`:

- New code has to keep the limits. A file may not get more violations than its baseline, and a file over 500 lines may not grow.
- A change that removes violations lowers the baseline: run `python3 scripts/code_standards.py --update` and commit the file.
- The baseline of a pull request may not allow more anywhere than the baseline of its base branch.

The same check holds the border of [ADR-0012](docs/decisions/ADR-0012-ecs-border.md), with three rules:

- `ecs_library`: the ECS library is named only in the crate `crates/vibe-ecs/`, whose manifest lists the names that are private to it. A line of any other `.rs` or `.toml` file that names the library counts as a violation.
- `ecs_crate`: only `vibe-core` depends on `vibe-ecs`. Every other crate takes its ECS names from `vibe_core::ecs`, and declares its types with `component!`, `resource!` and `event!`. A line outside the two crates and the root manifest that names `vibe-ecs` counts as a violation.
- `ecs_library_shown`: the items of the library that `vibe-ecs` shows as they are (`pub use`) are counted. Their number may not change without the baseline.

When files grow large, split into submodules:

```text
# Before: Single large file
src/asset_browser.rs  (2000+ lines)

# After: Module directory
src/asset_browser/
├── mod.rs        # Public API, re-exports
├── types.rs      # Data structures, enums
├── widget.rs     # Main widget implementation
└── helpers.rs    # Utility functions
```

### 5.2 Nesting Depth

```rust
// Before (6 levels deep)
if condition {
    if another {
        for item in items {
            if check {
                match value {
                    Some(v) => { /* depth 6 */ }
                }
            }
        }
    }
}

// After (3 levels)
if !condition || !another {
    return;
}
for item in items {
    let Some(v) = check_and_get(item) else { continue };
    process(v);
}
```

### 5.3 Match Statement Organization

- Keep match arms short (< 5 lines)
- Extract complex logic to helper functions
- Group related patterns

### 5.4 Error Handling Patterns

- Use `.expect("reason")` for programmer errors (should never happen)
- Use `Result<T, E>` for recoverable errors
- Use `thiserror` for custom error types
- Avoid bare `.unwrap()` in library code

```rust
// Bad
let value = something.unwrap();

// Good - with context
let value = something.expect("config file must exist after init");

// Good - propagate error
let value = something?;

// Good - provide default
let value = something.unwrap_or_default();
```

### 5.5 Clone Reduction

- Prefer references where possible
- Use `Cow<str>` for strings that may or may not need cloning
- Transfer ownership instead of clone + use

---

## 6. Code Quality Enforcement

### 6.1 Formatting

**Tool:** `rustfmt`
**Policy:** Zero tolerance for formatting drift

CI:

```bash
cargo fmt --all -- --check
```

---

### 6.2 Linting & Best Practices

**Tool:** `clippy`

Global rules:

- All warnings are treated as errors
- Local suppression must be justified and scoped

CI:

```bash
cargo clippy --all-targets --all-features -- -D warnings
```

Workspace-level lint configuration must be defined in `Cargo.toml`.

---

### 6.3 Documentation Quality

Public APIs **must be documented**.

CI:

```bash
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
```

Review public items for missing documentation, units and defaults. The rustdoc
command fails on warnings but does not check every item for missing comments.

Use the [documentation maintenance guide](devlog/process/documentation.md)
to choose the source, reproduce screenshots and check the rendered manual and
handbook before review.

### 6.4 No Names of Other Engines

This repository names no other game engine and no product of one. The rule holds for code and its comments, documents, requirements, decision records, commit messages, issues and pull requests.

- **A technique is named by what it does.** Its source is the paper: author, year and venue.
- **What other engines have is not written here.** A decision record says which ways were looked at and what each costs, without saying whose they are. Comparisons with other engines, and their results, are kept outside this repository.
- **The ECS library is the one exception.** It is named in the crate `crates/vibe-ecs/`, in its code and in its manifest ([ADR-0012](docs/decisions/ADR-0012-ecs-border.md)). Everywhere else it is "the ECS library".
- **A library that the engine is built on is not an engine.** It is named as any dependency is.

No check holds this rule yet, so the author and the reviewer look for it.

---

## 7. Testing Strategy

### 7.1 Unit & Integration Tests

**Tool:** `cargo test` or `cargo nextest`

Policy:

- All public behavior must be tested
- Tests must be deterministic and fast
- Flaky tests are unacceptable

The basic tests for pull requests selected by CI (sections 7.7 and 10.1) run with this command.
It is the command of `.github/workflows/ci.yml`; change both together.

```bash
cargo nextest run --all-features --profile pr --workspace --tests
```

---

### 7.2 Property-Based Testing

Recommended for:

- Math
- Serialization
- Asset pipelines
- ECS systems
- Deterministic simulations

Tools:

- `proptest`
- `quickcheck`

---

### 7.3 Undefined Behavior Detection

**Tool:** `miri` (nightly)

The nightly workflow runs Miri on `vibe-ecs`, `vibe-core`, `vibe-input`, `vibe-scene` and `vibe-physics`. Each crate has a job of its own with a time limit, so that a test that fails or does not end in one crate does not hide the tests of the others:

```bash
MIRIFLAGS=-Zmiri-deterministic-floats cargo +nightly miri test -p <crate> --no-fail-fast
```

The job looks for undefined behaviour. Miri also gives the functions of numbers whose precision the language does not fix, such as `hypot` and `sin`, a small error that differs from call to call. The setting turns that off, because tests of the engine check that the same input gives the same bits.

A test that Miri cannot run says so with its reason, `#[cfg_attr(miri, ignore = "...")]`: a test that writes or reads a file, one that measures time, and one that takes hours under Miri. A file of tests that all do so has `#![cfg(not(miri))]`.

All `unsafe` code of these crates is in `vibe-ecs`. The other four run under Miri for the code that they call.

Of `vibe-physics`, Miri runs only the unit tests (`--lib`). The tests of its `tests/` step the simulation. Under Miri they take more than 9 hours together, most of it in the code of the physics library, and a job of the workflow can run for 6 hours.

The `unsafe` in `vibe-renderer` (the window surface) needs a GPU and a window, which Miri cannot run.

---

### 7.4 Interface Tests and Snapshots of the Editor

**Tool:** `egui_kittest`, in `crates/vibe-editor/tests/`

The tests drive the editor's interface without a window: they find widgets by their accessible name, click and type, and check the editor's state. Some compare a picture of the interface with a picture stored in `crates/vibe-editor/tests/snapshots/`. They run with the other tests on your machine, and in the workflow `Full tests` on Mesa's software Vulkan driver. A pull request runs only those that need no graphics driver.

Rules for a snapshot test:

- Call `harness.remove_cursor(); harness.run();` before `harness.snapshot("name")`.
- Show nothing that differs between runs or machines: no temporary paths, dates or times.
- Run a new snapshot test several times before committing its picture.

When a snapshot test fails, it writes `name.new.png` (what it got) and `name.diff.png` (the difference) next to the stored picture. In the workflow `Full tests` these are in the artifact `snapshot-failures` of the run. Git ignores them.

To update a picture after an intended change of the interface, on a Mac:

```bash
UPDATE_SNAPSHOTS=1 cargo test -p vibe-editor
```

The stored pictures are drawn on a Mac. Another driver shades the edges of letters a little differently. The tests allow for that on Linux only (`crates/vibe-editor/kittest.toml`), so a picture that was drawn on Linux passes there and in `Full tests`, and fails on every Mac. With `UPDATE_SNAPSHOTS` set, these tests therefore refuse to draw on any other system. Do not put a `name.new.png` of another system, or of `Full tests`, in the place of the stored picture either. If you have no Mac, ask in the pull request for the pictures.

Then look at every changed picture before committing it, and name the changed pictures in the pull request. A picture that changed without an intended change of the interface is a defect, not a reason to update.

The test `window` opens a real window (REQ-EDITOR-005). It is reported as ignored when there is no display; the workflow `Full tests` gives it a virtual display.

---

### 7.5 Test Organization

- **Unit tests:** Inline with `#[cfg(test)] mod tests`
- **Integration tests:** In `tests/` directory
- **Doc tests:** In documentation comments

---

### 7.6 Counts of the Renderer's Work

**Tool:** `vibe-benchmark counts`, in `tools/benchmark/`

The check draws the smallest size of each generated scene of the benchmark, at 320×180: one frame, then 30 frames along the camera path. It counts what the renderer gave the GPU (REQ-RND-013): draw calls, triangles, the buffers, textures, bind groups and pipelines it created, and the bytes it uploaded. It compares them with `tools/benchmark/counts.json` and fails naming each count that differs. It measures no time, and the counts do not depend on the GPU: CI runs it on Mesa's software Vulkan driver, in the job `Renderer counts`, on each pull request that changes `vibe-renderer`, `vibe-engine`, the benchmark, the lock file or the workflow, and after each merge to `develop`.

CI:

```bash
cargo run --all-features --bin vibe-benchmark -- counts --check tools/benchmark/counts.json
```

The check writes what it counted to `target/benchmark/counts.json`; in CI that file is in the artifact `renderer-counts` of a failed run. When a change of the counts is intended, for example fewer objects created per frame, run the check locally, copy `target/benchmark/counts.json` to `tools/benchmark/counts.json`, and say in the pull request which counts changed and why. A count that changed without an intended change is a defect, not a reason to update the file.

---

## 8. Dependency & Supply Chain Governance

### 8.1 Vulnerability Scanning

**Tool:** `cargo-audit`

CI:

```bash
cargo audit
```

Build fails on:

- Known vulnerabilities
- Unpatched critical advisories

---

### 8.2 License & Dependency Policy

**Tool:** `cargo-deny`

Enforced rules:

- Approved license list
- Known advisories

Several versions of one crate are reported as a warning, and do not fail the check.

CI:

```bash
cargo deny check
```

Every exception in `deny.toml` (an ignored advisory, an extra license, a skipped duplicate,
an allowed git source) names something in `Cargo.lock`. When `cargo deny check` reports an
exception as not encountered, the exception is removed. No dependency comes from git: a new
one needs its own entry in `deny.toml`, under its own issue.

---

### 8.3 Dependency Hygiene

- **Unused dependencies.** The nightly workflow runs `cargo +nightly udeps --all-targets`.
  An unused dependency is removed.
- **Versions behind.** The workflow `.github/workflows/dependencies.yml` runs every Monday,
  and by hand from the Actions tab. `scripts/dependency_report.py` lists the direct
  dependencies that have a newer version, and the packages that `cargo update` would move. The
  report goes to the summary of the run and into one issue, "Dependencies: weekly report of
  versions behind", which each run edits. The same script runs locally:
  `python3 scripts/dependency_report.py`.

The maintainer reads the report once a week and plans from it:

- The compatible updates of `Cargo.lock` are taken together, in one pull request that runs
  `cargo update`. A yanked version in the report is taken that week.
- Each breaking upgrade of a direct dependency gets its own issue and pull request, with the
  changes of code it needs. Crates that are released together (`rapier2d` and `rapier3d`) are
  one upgrade.
- An upgrade of `wgpu` is larger than the others: it changes the API that the renderer and the
  editor use, and it can change what the renderer draws. It is planned as its own piece of work,
  changes the editor's egui painter (`crates/vibe-editor/src/window/egui_painter/`, ADR-0015) and
  the GPU texture encoder (`crates/vibe-engine/src/render/gpu_encoder/`, ADR-0016) in the same
  pull request, and is checked on the GPU with `scripts/same_pictures.sh`, the encoder's tests
  and the editor's picture snapshots.

**No dependency from outside the workspace depends on `wgpu`** (ADR-0016), so that a `wgpu`
upgrade waits for no other crate: `cargo tree -i wgpu --all-features -e normal,build,dev` lists
only crates of the workspace. When a new dependency would take the engine's `wgpu` types, its
GPU part is brought into the workspace, with its licence notice, or the dependency is not taken.
The weekly report names every package from outside the workspace that depends on `wgpu`.

---

### 7.7 Which Tests Run When

A pull request waits a few minutes, not for every test.

| When | What |
|---|---|
| Pull requests selected for Rust checks (section 10.1) | Every test program except the two named below, without a graphics driver: tests that draw skip themselves. The command is in section 7.1 |
| Each merge to `develop` | The same, the documentation tests and the renderer counts |
| Every two hours, if `develop` has a new commit | Every test, on Mesa's software Vulkan driver: the workflow `Full tests` |

- **Run the tests of what you change before you push**, on a machine with a graphics card. For the renderer that is `cargo test -p vibe-engine --test render_features`. The pull request does not draw a picture.
- **A change to a scene or content file** (`*.vscene` and the other files under `demo/project/` or `assets/`) can break any test that reads it: run the command of section 7.1 before you push. The pull request runs it too: these folders select the Rust checks.
- A new test program runs in pull requests without being listed. One is left out only by the filter of the `pr` profile in `.config/nextest.toml`, with its time and the reason here. `Full tests` runs these two:
  - `vibe-audio --test impacts`: one test takes about 27 s on CI, close to the limit of 30 s.
  - `vibe-demo --test playthrough`: about 70 s of tests, too long for a pull request.
- A test of a pull request that takes 30 seconds is stopped and fails (`.config/nextest.toml`).
- When `Full tests` fails, it opens the issue "Full tests: tests fail on develop", or comments on it. That issue comes before other work.
- When a job of `CI` fails after a merge, it does the same with the issue "CI: the checks of develop fail".
- When a run of `Full tests` is stopped before the limit of its job and no test failed, it opens "Full tests: a run on develop is cut off", or comments on it. That commit was not fully tested, and the schedule may not run it again: start a run with `gh workflow run full-tests.yml --ref develop`. If runs keep being cut off, a part has too many slow tests: change the split, as the next point says.
- `Full tests` runs in eight parts at the same time, each on a runner of its own with a limit of 60 minutes. `scripts/full_tests_part.sh` says which tests a part runs: one group of slow tests of `render_features`, given to it by the names of their modules, and, for parts 2 to 5 and 8, a fifth of every other test, by the hash of its name. `scripts/full_tests_part.sh --show <part>` prints the filters. The split is by time because a few tests take most of it: on the software driver, the 51 tests of the light probes (`probe_*`) and of the lens (`camera_lens`) take about 64 % of the time of all 5,147, and the longest takes 14 to 21 minutes. The first five parts took 19 to 25 minutes on 26 December 2026 (run 51887951715). Parts 6 and 7 have the tests of bounced light that changes evenly.
  - **The runners differ.** The same tests took 13 minutes in one run and 23 in another, and the build 4:44 and 7:35. A part that takes 25 minutes on one day can take 35 on another.
  - **A pull request that adds tests which draw many frames gives them their place itself.** It starts `Full tests` on its branch (`gh workflow run full-tests.yml --ref <branch>`) and reads the time of each new test from the logs. If the tests take minutes, it adds their modules to a slow group of that script, or adds a group, and names in its description the run that ended with every part well inside the limit. A module that is not named there is shared out by the hash of its tests' names, which can put all of them into one part. On a slow runner a frame with light probes takes about 0.6 seconds when four such tests run at once, and a frame of 1920 by 1080 pixels more than a second.
  - **When a part takes more than 40 minutes**, change the split in that script: move a module to the slow group of a shorter part, or add a group, which adds a part. The workflow asks the script which parts there are.
  - A new module `probe_*` joins the slow group of part 5. Every other new test is shared out by the hash of its name.
- To run every test on a branch, start the workflow by hand: `gh workflow run full-tests.yml --ref <branch>`.

### 7.8 Ignored Tests

A test is ignored only when it cannot be a check of every run, because it:

- measures;
- writes a file on purpose;
- needs content, a device, a display or a tool that a test run does not have.

A slow test is not ignored: it runs in "Full tests" (section 7.7).

- **The reason goes in the attribute**, `#[ignore = "..."]` or `#[cfg_attr(miri, ignore = "...")]`, so that `cargo test` prints it.
- **Every ignored test, every test skipped under Miri or without a display, and every `ignore` documentation example is listed** in [devlog/testing/ignored-tests.md](devlog/testing/ignored-tests.md). The entry gives:
  - why it is ignored;
  - what it needs;
  - the command that runs it;
  - the issue or pull request of the decision;
  - when to look at it again.
- **The pull request that ignores a test adds it there.** The one that removes the ignore removes the entry.
- **`python3 scripts/ignored_tests.py` checks the page against the code.** CI runs it for every pull request.
  - With `--find '<test name, file or log line>'` it shows the decision for a test.
  - With `--log <file>` it checks a saved test log.
- **An ignored test that was started without what it needs fails.** It does not return early and pass.
- **A run of an ignored measurement is not a passed check.** Its numbers are read against the notes of the requirement that asked for them.

---

## 9. Coverage (Informational)

**Tool:** `cargo llvm-cov`

Coverage is **measured, not gamed**.
Low coverage is acceptable if justified.

The nightly workflow has a job, Coverage, that runs the tests under `cargo llvm-cov` and writes the line coverage of each crate to the summary of the run. It is a report: no number fails a pull request.

To measure locally (install once with `cargo install cargo-llvm-cov --locked` and `rustup component add llvm-tools-preview`):

```bash
cargo llvm-cov --workspace --all-features --json --summary-only --output-path cov.json
python3 scripts/coverage_summary.py cov.json
```

The measurement builds into `target/llvm-cov-target`, about 5 GB, apart from the normal build. A covered line is a line that a test ran; it does not show that a test checks its result. The lines of the unit tests inside `src/` are counted too.

---

## 10. CI/CD Pipeline Requirements

### 10.1 Checks by Event

| Event | Checks |
|---|---|
| Pull request | [PR metadata](.github/workflows/pr-check.yml), requirements and book |
| Pull request selected by the [CI path filter](.github/workflows/ci.yml) | Also format, lint, code limits, basic tests (section 7.7), rustdoc, security and licences. With a change that can reach the renderer, also the renderer counts (section 7.6) |
| Push to `develop` or `main` | Requirements and book, all the Rust checks above, doctests and renderer counts (section 7.6) |
| Pull request or push to `develop` or `main` that changes `vibe-text`, the fonts of its tests or the build settings | [Text on every system](.github/workflows/text-platforms.yml): the test of REQ-TEXT-001 criterion 2 on Linux, macOS and Windows |
| Pull request or push to `develop` or `main` that changes a crate, an example, a manifest, the lock file, the toolchain file or the Cargo settings | [Web target](.github/workflows/web-target.yml): the crates of the engine and one example compile for a browser (`wasm32-unknown-unknown`) without a warning (REQ-CORE-033) |

The check of the web target fails a pull request whose code does not compile for a browser,
or leaves an import or an item unused only there. To run it before pushing:

```bash
WEB='target.wasm32-unknown-unknown.rustflags=["-D","warnings"]'
cargo check --locked --target wasm32-unknown-unknown --config "$WEB" \
  -p vibe-ecs -p vibe-core -p vibe-renderer -p vibe-input -p vibe-physics \
  -p vibe-physics-2d -p vibe-audio -p vibe-assets -p vibe-scene -p vibe-text \
  -p vibe-engine -p simple-scene
cargo check --locked --target wasm32-unknown-unknown --config "$WEB" \
  -p vibe-engine --all-features
```

`rust-toolchain.toml` installs the target. `zstd` compiles C code for it, so the computer
needs a `clang` that can build for WebAssembly.

A pull request that changes only handbook prose under `devlog/` skips the Rust
jobs in CI. Changes under `tools/` trigger them, including the site builder, and so do
changes to the scenes and content under `demo/project/` and `assets/`.
[Documentation candidates](.github/workflows/docs-preview.yml) runs separately
on pull requests and pushes to `develop`, including documentation-only changes.

### 10.2 Scheduled / Nightly Jobs

- `cargo +nightly miri test`, for `vibe-ecs`, `vibe-core`, `vibe-input`, `vibe-scene` and the unit tests of `vibe-physics`, each in a job of its own (section 7.3)
- `cargo +nightly udeps --all-targets`
- Every test, every two hours (section 7.7)
- Coverage with `cargo llvm-cov` (section 9)

---

## 11. Review & Merge Policy

- All changes require PR review
- CI **must be green**
- Unsafe code changes require explicit approval
- Architectural changes require maintainer sign-off

---

## 12. Definition of Done

A change is considered **done** only if:

- All CI checks pass
- Code is formatted and lint-clean
- Tests cover new behavior
- Documentation is updated
- Dependency policy is respected

---

## 13. Final Note

This process is intentionally strict.

It exists to ensure:

- Long-term maintainability
- Predictable evolution
- Professional-grade Rust engineering

If a rule becomes painful, **improve the tooling — don’t bypass the process**.

---

## 14. Dead Code Detection & Prevention Policy

### 14.1 Scope

This section defines how the project detects and prevents **unused internal code**, including:

- Leftover functions after refactoring
- Unused structs, enums, and fields
- Obsolete subsystems
- Forgotten helpers and utilities
- Legacy paths hidden behind configuration or abstraction

This policy applies primarily to **internal implementation code**, not to public API evolution.

---

## 14.2 Compiler-Enforced Rules (Primary Line of Defense)

The compiler warns about unused code, imports, variables and `mut` by default, and CI runs clippy
with `-D warnings`, so each of them fails the build. No crate turns these warnings off with a
crate-wide `#![allow(dead_code)]`; an `#[allow(dead_code)]` on one item needs a comment that
says why.

---

## 14.3 Clippy-Based Dead Code Signals

Clippy is a required secondary signal.

CI MUST run:

```bash
cargo clippy --all-targets --all-features -- -D warnings
```

Clippy detects:

- Struct fields that are written but never read
- Redundant branches
- Redundant clones
- Unnecessary allocations
- Dead patterns after refactoring

Suppressions:

- Must be scoped (`#[allow(...)]`)
- Must include a justification comment

---

## 14.4 Dependency-Level Dead Code

### 14.4.1 Unused Dependencies

**Tool:** `cargo-udeps` (nightly)

Policy:

- Unused dependencies MUST be removed
- False positives must be documented

CI (nightly or scheduled):

```bash
cargo +nightly udeps
```

This is mandatory after major refactors.

---

## 14.5 Feature Flag Hygiene

Feature flags are a common source of dead code.

### 14.5.1 Rules

- All features must be documented
- Feature-only code must be tested
- Orphaned feature code is considered dead code

---

## 14.6 Coverage-Guided Dead Code Detection

### 14.6.1 Coverage as a Signal (Not a Metric)

**Tool:** `cargo llvm-cov`

Policy:

- Code paths with **0% coverage** must be reviewed
- Especially for:

  - Internal helpers
  - Systems logic
  - Pipeline stages

CI (optional but recommended):

```bash
cargo llvm-cov --all-features --workspace
```

Coverage is used to **identify suspicious code**, not to chase percentages.

---

## 14.7 Unsafe Code & Dead Code

Unsafe code is especially prone to becoming obsolete.

Policy:

- Unsafe blocks must be periodically reviewed
- Any unsafe code not exercised by tests is considered **high risk**
- Miri runs on the crates that it can run (section 7.3)

Unused unsafe code MUST be removed aggressively.

---

## 14.8 Acceptable Exceptions

The following cases MAY legitimately appear unused:

- Trait methods used via dynamic dispatch
- Serialization hooks (e.g. `serde` derives)
- Plugin registration code
- Editor-only or tooling-only code

In such cases:

- Add explicit documentation
- Prefer feature-gated modules
- Avoid keeping “just-in-case” logic indefinitely

---

## 14.9 Review Checklist (Dead Code)

Every PR review MUST consider:

- ❓ Does this introduce new unused helpers?
- ❓ Could an existing function/struct be removed?
- ❓ Are new fields actually read?
- ❓ Are feature flags still justified?
- ❓ Could this live in a smaller crate?

Dead code is treated as **technical debt**, not harmless clutter.

---

## 14.10 Definition of Clean Codebase (Dead Code)

A codebase is considered clean when:

- `dead_code` is denied in internal crates
- `cargo udeps` reports no unused dependencies
- No large untested or uncovered internal modules exist
- Feature-minimal builds succeed
- Unsafe code is minimal, justified, and exercised
