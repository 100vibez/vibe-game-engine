# CLAUDE.md - Agent Instructions

Rules for AI agents working on the Vibe Game Engine.

---

## Reference Documents

| Document | Purpose |
|----------|---------|
| `CONTRIBUTING.md` | Code style, quality gates, CI requirements |
| `GIT_WORKFLOW.md` | Branching strategy, worktrees, merge process |
| `devlog/README.md` | Current status, roadmaps, task tracking |
| `devlog/process/sdlc.md` | Lifecycle phases, quality gates, parallel work |
| `docs/requirements/README.md` | How requirements are written |

**Read these before starting work.**

---

## DO

### Git & Commits
- Work on `develop` or feature branches (never `main`)
- Commit frequently with clear messages: `type(scope): description`
- Push before context ends to preserve work
- Run before committing: `cargo fmt --all && cargo clippy --all-targets --all-features -- -D warnings && cargo test`

### Code Quality
- Keep files < 500 lines, functions < 50 lines, nesting <= 4 levels
- Use `.expect("reason")` or `?` instead of `.unwrap()`
- Use early returns to reduce nesting
- Add doc comments to public APIs

### Task Management
- Check `devlog/status/` before starting work
- Update status files as you work
- Stay within your assigned scope

### Parallel Work

Several sessions work on this repository at the same time. Every piece of work belongs to a
GitHub issue.

1. **Before starting**: `git fetch`, then read the open issues and pull requests
   (`gh issue list`, `gh pr list`). If an issue for the work has the label
   `status: in-progress`, another session has it: do not start.
2. **Claim**: open the issue if none exists, add `status: in-progress`, and comment with the
   branch name. Adding the label assigns the issue to you automatically. All sessions share one
   GitHub user, so the branch comment is what tells them apart.
3. **Branch**: `type/<issue>-short-name` from an up-to-date `develop`, for example
   `fix/42-external-force`. On a machine shared with other sessions, use one git worktree per
   issue (see `GIT_WORKFLOW.md`); never work in a directory another session is using.
4. **Progress**: comment on the issue when something is done, when the plan changes and when
   blocked (`status: blocked` plus the reason). A session that stops must leave the issue in a
   state another session can continue from.
5. **Before describing existing code** in a requirement, a decision record or documentation,
   check it against the current `develop`, not against what was read earlier.
6. **Finish**: the pull request says `Closes #N`. Merging closes the issue and a workflow
   removes its status labels. If the pull request says `Refs #N` and the issue stays open,
   remove `status: in-progress` yourself when you stop working on it.

Shared files (`.github/`, the root `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml`) are changed
under their own issue, not as a side effect of other work.

### Waiting for a Pull Request

The maintainer reviews, comments and merges on GitHub, not in the terminal. After opening a
pull request, **always** start `python3 scripts/watch_pr.py <number>` in the background (Bash
tool, `run_in_background: true`). It exits when the pull request is merged or closed, gets a
comment or review, fails a check or conflicts with `develop`. Act on what it prints, reply on the
pull request, then start it again until the pull request is merged or closed. After the merge,
remove the worktree. Every comment a session writes on GitHub ends with the line
`<!-- session -->`, so the watch does not wake on it. Details: `GIT_WORKFLOW.md`, "Waiting for a
Pull Request".

---

## DO NOT

### Git & Commits
- **NEVER** commit directly to `main`
- **NEVER** add Claude/AI attribution to commit messages
- **NEVER** merge to `develop` without PR review
- **NEVER** use `git push --force` without explicit permission

### Code Quality
- **NEVER** use bare `.unwrap()` in library code
- **NEVER** leave `TODO` or `FIXME` without explanation
- **NEVER** add unused dependencies or dead code
- **NEVER** skip `cargo fmt` or ignore clippy warnings
- **NEVER** name another game engine or a product of one, in code, comments, documents, issues or pull requests (`CONTRIBUTING.md`, 6.4)

### Scope
- **NEVER** modify files outside your assigned task
- **NEVER** make "improvements" not requested
- **NEVER** refactor unrelated code while fixing bugs

---

## Commit Message Format

```
type(scope): description

Types: feat, fix, refactor, docs, test, chore
```

Examples:
- `feat(renderer): add contact shadows`
- `fix(ui): prevent panel resize flicker`
- `docs(readme): update build instructions`

---

## Quick Commands

```bash
# Before committing
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings   # as CI runs it
cargo test
python3 scripts/code_standards.py   # file, function, nesting and unwrap limits

# Check current branch
git branch --show-current

# Push new branch
git push -u origin $(git branch --show-current)
```

---

## Crate Structure

```
vibe-engine (umbrella)
├── vibe-core       # App, phases of the frame, transforms, time; shows the ECS as vibe_core::ecs
│   └── vibe-ecs    # The ECS and the border to the ECS library; only vibe-core depends on it
├── vibe-renderer   # WebGPU, PBR, post-processing
├── vibe-input      # Keyboard, mouse, touch
├── vibe-physics    # Rapier3D integration
├── vibe-audio      # Sound playback
├── vibe-assets     # GLTF, textures
├── vibe-scene      # Scene serialization
└── vibe-text       # Fonts and text layout

vibe-editor         # Visual editor, on egui; a program of its own, not part of the umbrella
```

---

*See CONTRIBUTING.md for detailed policies.*
