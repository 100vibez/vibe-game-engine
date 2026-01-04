# CLAUDE.md - Agent Instructions

Rules for AI agents working on the Vibe Game Engine.

---

## Reference Documents

| Document | Purpose |
|----------|---------|
| `CONTRIBUTING.md` | Code style, quality gates, CI requirements |
| `GIT_WORKFLOW.md` | Branching strategy, worktrees, merge process |
| `devlog/README.md` | Current status, roadmaps, task tracking |

**Read these before starting work.**

---

## DO

### Git & Commits
- Work on `develop` or feature branches (never `main`)
- Commit frequently with clear messages: `type(scope): description`
- Push before context ends to preserve work
- Run before committing: `cargo fmt && cargo clippy --all-targets && cargo test`

### Code Quality
- Keep files < 500 lines, functions < 50 lines, nesting <= 4 levels
- Use `.expect("reason")` or `?` instead of `.unwrap()`
- Use early returns to reduce nesting
- Add doc comments to public APIs

### Task Management
- Check `devlog/status/` before starting work
- Update status files as you work
- Stay within your assigned scope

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
cargo clippy --all-targets
cargo test

# Check current branch
git branch --show-current

# Push new branch
git push -u origin $(git branch --show-current)
```

---

## Crate Structure

```
vibe-engine (umbrella)
├── vibe-core       # ECS, transforms, time
├── vibe-renderer   # WebGPU, PBR, post-processing
├── vibe-input      # Keyboard, mouse, touch
├── vibe-physics    # Rapier3D integration
├── vibe-audio      # Sound playback
├── vibe-assets     # GLTF, textures
├── vibe-scene      # Scene serialization
├── vibe-ui         # Immediate-mode UI
└── vibe-editor     # Visual editor
```

---

*See CONTRIBUTING.md for detailed policies.*
