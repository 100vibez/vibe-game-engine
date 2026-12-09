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

Example:

```text
engine-core/
engine-render/
engine-platform/
engine-editor/
engine-unsafe/   # Explicit unsafe isolation
```

### 3.2 Unsafe Code Policy

- `unsafe` is **forbidden by default**
- All crates must declare:

```rust
#![forbid(unsafe_code)]
```

- Unsafe code is allowed **only** in explicitly named crates/modules
- Unsafe usage must include:

  - Safety invariants documentation
  - Dedicated tests
  - Code review by a maintainer

---

## 4. Development Workflow

### 4.1 Local Development (Mandatory)

Before pushing any commit, developers **must run**:

```bash
cargo fmt
cargo clippy --all-targets --all-features
cargo test
```

Optionally via:

- `just ci`
- `cargo xtask ci`
- pre-commit hooks

> CI will enforce the same steps. Skipping locally only delays failure.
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

The same check holds the border of [ADR-0012](docs/decisions/ADR-0012-ecs-border.md): the ECS library is named only in the module `crates/vibe-core/src/ecs/` and in the manifest of `vibe-core`. Every other crate takes its ECS names from `vibe_core::ecs`, and declares its types with `component!`, `resource!` and `event!`. A line of another file that names the library counts as a violation of the rule `ecs_library`.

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
- `pedantic` and `nursery` lints are enabled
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
cargo doc --no-deps -D warnings
```

Missing documentation is treated as a quality defect.

---

## 7. Testing Strategy

### 7.1 Unit & Integration Tests

**Tool:** `cargo test` or `cargo nextest`

Policy:

- All public behavior must be tested
- Tests must be deterministic and fast
- Flaky tests are unacceptable

CI:

```bash
cargo nextest run --all-features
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

Policy:

- Required for crates containing unsafe code
- Run regularly in CI (nightly or scheduled)

CI:

```bash
cargo +nightly miri test
```

---

### 7.4 Fuzz Testing

**Tool:** `cargo-fuzz`

Required for:

- Parsers
- File formats
- Network protocols
- User-provided data paths

Policy:

- Fuzz targets must exist for risky code
- CI runs limited iterations; extended runs are scheduled

---

### 7.5 Interface Tests and Snapshots of the Editor

**Tool:** `egui_kittest`, in `crates/vibe-editor/tests/`

The tests drive the editor's interface without a window: they find widgets by their accessible name, click and type, and check the editor's state. Some compare a picture of the interface with a picture stored in `crates/vibe-editor/tests/snapshots/`. They run with the other tests, locally and in the CI job `Tests`, which uses Mesa's software Vulkan driver.

Rules for a snapshot test:

- Call `harness.remove_cursor(); harness.run();` before `harness.snapshot("name")`.
- Show nothing that differs between runs or machines: no temporary paths, dates or times.
- Run a new snapshot test several times before committing its picture.

When a snapshot test fails, it writes `name.new.png` (what it got) and `name.diff.png` (the difference) next to the stored picture. In CI these are in the artifact `snapshot-failures` of the run. Git ignores them.

To update a picture after an intended change of the interface:

```bash
UPDATE_SNAPSHOTS=1 cargo test -p vibe-editor
```

Then look at every changed picture before committing it, and name the changed pictures in the pull request. A picture that changed without an intended change of the interface is a defect, not a reason to update.

The test `window` opens a real window (REQ-EDITOR-005). It is reported as ignored when there is no display; CI gives it a virtual display.

---

### 7.6 Test Naming & Organization

**Naming Convention:**

```rust
#[test]
fn test_{function}_{scenario}_{expected}() {
    // test_parse_config_missing_field_returns_error
}
```

**Organization:**
- **Unit tests:** Inline with `#[cfg(test)] mod tests`
- **Integration tests:** In `tests/` directory
- **Doc tests:** In documentation comments

**Coverage Goals:**
- Core logic: > 80%
- Edge cases: Document and test
- Error paths: Test all error conditions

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
- Banned crates
- No unapproved git dependencies
- Controlled duplication

CI:

```bash
cargo deny check
```

---

### 8.3 Dependency Hygiene

Optional but recommended:

- `cargo-udeps` (unused dependencies)
- `cargo-outdated` (scheduled)

---

## 9. API Stability & Compatibility

For public crates:

**Tool:** `cargo-semver-checks`

Policy:

- Breaking changes require explicit version bumps
- CI validates semver correctness

CI:

```bash
cargo semver-checks check-release
```

---

## 10. Coverage (Informational)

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

## 11. CI/CD Pipeline Requirements

### 11.1 Mandatory on Every Commit / PR

1. `cargo fmt --check`
2. `cargo clippy -D warnings`
3. `cargo nextest run`
4. `cargo doc -D warnings`
5. `cargo audit`
6. `cargo deny check`

### 11.2 Scheduled / Nightly Jobs

- `cargo +nightly miri test`
- Fuzzing
- Dependency freshness checks
- `cargo udeps`

---

## 12. Review & Merge Policy

- All changes require PR review
- CI **must be green**
- Unsafe code changes require explicit approval
- Architectural changes require maintainer sign-off

---

## 13. Definition of Done

A change is considered **done** only if:

- All CI checks pass
- Code is formatted and lint-clean
- Tests cover new behavior
- Documentation is updated
- Dependency policy is respected

---

## 14. Final Note

This process is intentionally strict.

It exists to ensure:

- Long-term maintainability
- Predictable evolution
- Professional-grade Rust engineering

If a rule becomes painful, **improve the tooling — don’t bypass the process**.

Perfect 👍
Below is a **drop-in update** to your existing document.
You can **paste this as a new section** (recommended after Testing or Architecture), or I can later re-emit the _full merged document_ if you want a clean single file.

---

## 15. Dead Code Detection & Prevention Policy

### 15.1 Scope

This section defines how the project detects and prevents **unused internal code**, including:

- Leftover functions after refactoring
- Unused structs, enums, and fields
- Obsolete subsystems
- Forgotten helpers and utilities
- Legacy paths hidden behind configuration or abstraction

This policy applies primarily to **internal implementation code**, not to public API evolution.

---

## 15.2 Compiler-Enforced Rules (Primary Line of Defense)

### 15.2.1 Internal Crate Policy (Strict)

All **internal / implementation crates** MUST enforce:

```rust
#![deny(dead_code)]
#![deny(unused_imports)]
#![deny(unused_variables)]
#![deny(unused_mut)]
```

Rationale:

- Refactoring leftovers fail immediately
- Dead code cannot accumulate silently
- Encourages smaller, intentional modules

Any violation **fails the build**.

---

### 15.2.2 Public API Crate Policy (Relaxed)

Crates exposing public APIs MAY use:

```rust
#![warn(dead_code)]
```

Rationale:

- Public APIs evolve over time
- Temporary unused items may be intentional
- Removal is often delayed for compatibility reasons

---

## 15.3 Crate Boundary Strategy (Architectural Enforcement)

Dead code detection is strongest **across crate boundaries**.

### 15.3.1 Mandatory Architectural Rule

> **Subsystems MUST be separated into distinct crates.**

Examples:

- Rendering passes
- Asset importers
- ECS systems
- Platform abstractions
- Tooling/editor subsystems

Benefits:

- The compiler aggressively flags unused code
- Accidental coupling is prevented
- Refactoring becomes safer and cleaner

Large “god crates” are explicitly discouraged.

---

## 15.4 Clippy-Based Dead Code Signals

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

## 15.5 Dependency-Level Dead Code

### 15.5.1 Unused Dependencies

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

## 15.6 Feature Flag Hygiene

Feature flags are a common source of dead code.

### 15.6.1 Mandatory Checks

CI MUST validate:

```bash
cargo build --no-default-features
cargo test  --no-default-features
```

Additionally:

- All features must be documented
- Feature-only code must be tested
- Orphaned feature code is considered dead code

---

## 15.7 Coverage-Guided Dead Code Detection

### 15.7.1 Coverage as a Signal (Not a Metric)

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

## 15.8 Unsafe Code & Dead Code

Unsafe code is especially prone to becoming obsolete.

Policy:

- Unsafe blocks must be periodically reviewed
- Any unsafe code not exercised by tests is considered **high risk**
- Miri MUST be run on crates containing unsafe code

CI (nightly):

```bash
cargo +nightly miri test
```

Unused unsafe code MUST be removed aggressively.

---

## 15.9 Acceptable Exceptions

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

## 15.10 Review Checklist (Dead Code)

Every PR review MUST consider:

- ❓ Does this introduce new unused helpers?
- ❓ Could an existing function/struct be removed?
- ❓ Are new fields actually read?
- ❓ Are feature flags still justified?
- ❓ Could this live in a smaller crate?

Dead code is treated as **technical debt**, not harmless clutter.

---

## 15.11 Definition of Clean Codebase (Dead Code)

A codebase is considered clean when:

- `dead_code` is denied in internal crates
- `cargo udeps` reports no unused dependencies
- No large untested or uncovered internal modules exist
- Feature-minimal builds succeed
- Unsafe code is minimal, justified, and exercised
