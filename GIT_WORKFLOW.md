# Git Workflow & Branching Strategy

This document defines the git workflow for Vibe Game Engine development, designed to support parallel development by humans and AI agents.

---

## Branch Structure

```
main (stable)
  │
  └── develop (integration)
        │
        ├── feature/phase2-csm
        ├── feature/phase2-ssr
        ├── feature/clustered-lighting
        │
        └── fix/shadow-acne
```

### Branch Types

| Branch | Purpose | Created From | Merges To |
|--------|---------|--------------|-----------|
| `main` | Stable, tested releases | - | - |
| `develop` | Integration of completed work | `main` | `main` (release) |
| `feature/*` | New features | `develop` | `develop` |
| `fix/*` | Bug fixes | `develop` | `develop` |
| `hotfix/*` | Urgent production fixes | `main` | `main` + `develop` |

---

## Workflow Rules

### 1. Never commit directly to `main`
- All changes go through `develop` first
- Releases are merged from `develop` → `main` via PR

### 2. Feature branches for parallel work
- Create from `develop`: `git checkout -b feature/my-feature develop`
- Keep focused on single feature/task
- Merge back to `develop` when complete

### 3. Keep branches up to date
- Regularly rebase/merge from `develop` to avoid conflicts
- `git fetch origin && git rebase origin/develop`

---

## Git Worktrees for Parallel Development

Git worktrees allow multiple working directories from the same repository. This enables:
- AI agents working on different features simultaneously
- Human + AI parallel development
- Testing one branch while developing another

### Directory Structure

```
~/Developer/Playground/
├── vibe-game-engine/              ← Primary worktree (develop)
├── vibe-game-engine-csm/          ← feature/phase2-csm
├── vibe-game-engine-ssr/          ← feature/phase2-ssr
└── vibe-game-engine-hotfix/       ← hotfix/critical-bug
```

### Worktree Commands

#### Create a new worktree for a feature

```bash
# From primary repo directory
cd ~/Developer/Playground/vibe-game-engine

# Create feature branch and worktree in one command
git worktree add ../vibe-game-engine-csm -b feature/phase2-csm develop

# Or for an existing branch
git worktree add ../vibe-game-engine-ssr feature/phase2-ssr
```

#### List all worktrees

```bash
git worktree list
```

Output:
```
/Users/you/Developer/Playground/vibe-game-engine         abc1234 [develop]
/Users/you/Developer/Playground/vibe-game-engine-csm     def5678 [feature/phase2-csm]
/Users/you/Developer/Playground/vibe-game-engine-ssr     ghi9012 [feature/phase2-ssr]
```

#### Remove a worktree (after merging)

```bash
# Remove the worktree directory
git worktree remove ../vibe-game-engine-csm

# Or if you deleted it manually, clean up
git worktree prune
```

---

## Common Workflows

### Starting a New Feature

```bash
# 1. Make sure develop is up to date
git checkout develop
git pull origin develop

# 2. Create feature branch and worktree
git worktree add ../vibe-game-engine-myfeature -b feature/my-feature develop

# 3. Work in the new directory
cd ../vibe-game-engine-myfeature

# 4. Make commits as usual
git add .
git commit -m "feat(module): add new feature"

# 5. Push branch
git push -u origin feature/my-feature
```

### Keeping Feature Branch Updated

```bash
# From feature worktree
cd ../vibe-game-engine-myfeature

# Fetch and rebase
git fetch origin
git rebase origin/develop

# Or merge (creates merge commit)
git merge origin/develop
```

### Completing a Feature

```bash
# 1. Push final changes
git push origin feature/my-feature

# 2. Create PR: feature/my-feature → develop

# 3. After PR merged, clean up worktree
cd ../vibe-game-engine
git worktree remove ../vibe-game-engine-myfeature
git branch -d feature/my-feature
```

### Waiting for a Pull Request

The maintainer reviews, comments and merges on GitHub, from any device, and does not come
back to the terminal to tell the session. So a session that opened a pull request watches it
in the background and acts by itself.

**Start the watch** right after the pull request is open, and again after handling each event.
With Claude Code, run it with the Bash tool and `run_in_background: true`; the session is woken
when it exits:

```bash
python3 scripts/watch_pr.py <number>
```

It polls every minute and exits as soon as something needs the session, one block per event,
then `WATCH-END <reason>`. What was reported is kept in `.git/pr-watch/<number>.json`, so a new
start never reports it twice.

**Mark what a session writes.** All sessions and the maintainer share one GitHub user. Every
comment, review or reply that a session writes on GitHub ends with the line
`<!-- session -->`; the watch ignores those. Comments without it come from the maintainer.

| Event | What the session does |
|---|---|
| `COMMENT`, `REVIEW`, `LINE_COMMENT` | Read it in full (`gh pr view <n> --comments`, `gh api repos/{owner}/{repo}/pulls/<n>/comments`). Do what it asks inside the scope of the issue, push, and reply on the pull request with what changed. A question gets its answer there. A decision only the maintainer can make is asked there, and also as a desktop notification. |
| `REVIEW APPROVED` | Nothing: the maintainer merges. |
| `CHECK_FAILED` | Read the log (`gh run view <run> --log-failed`), fix, push. |
| `CONFLICT` | `git fetch && git merge origin/develop`, resolve, run the checks, push. Never force-push. |
| `MERGED` | Clean up: see below. The watch is over. |
| `CLOSED` | Read the last comments for the reason, remove `status: in-progress` from the issue, and say on it what is left. The watch is over. |
| `WATCH-END error` | Check `gh auth status`, then start the watch again. |

**After the merge**, from the main checkout:

```bash
cd ~/Developer/Projects/100vibez/vibe-game-engine
git pull --ff-only
git worktree remove ../vibe-game-engine-<issue>
git branch -D <branch>          # squash merges are not ancestors, so -d refuses
rm -f .git/pr-watch/<number>.json
```

If the pull request said `Refs #N`, also remove `status: in-progress` from the issue.

**A session that stops** before the merge loses its watch. It comments on the issue that the
pull request waits for review. The session that continues runs
`python3 scripts/watch_pr.py <number> --once` first, handles what it prints, then starts the
watch. `--baseline` marks everything present as seen without printing it.

### Creating a Release

```bash
# 1. Ensure develop is stable and tested
git checkout develop
git pull origin develop

# 2. Merge to main
git checkout main
git merge develop

# 3. Tag the release
git tag -a v0.2.0 -m "Release v0.2.0: GPU-driven rendering"

# 4. Push
git push origin main --tags
```

### Hotfix for Production

```bash
# 1. Create hotfix from main
git worktree add ../vibe-game-engine-hotfix -b hotfix/critical-bug main

# 2. Fix the bug
cd ../vibe-game-engine-hotfix
# ... make changes ...
git commit -m "fix(module): critical bug fix"

# 3. Merge to main AND develop
git checkout main
git merge hotfix/critical-bug
git checkout develop
git merge hotfix/critical-bug

# 4. Clean up
git worktree remove ../vibe-game-engine-hotfix
git branch -d hotfix/critical-bug
```

---

## Branch Naming Conventions

### Features
```
feature/phase2-csm           # Phase-based features
feature/clustered-lighting   # Specific feature
feature/ui-docking           # Module features
```

### Fixes
```
fix/shadow-acne              # Bug fix
fix/taa-ghosting             # Specific issue
```

### Hotfixes
```
hotfix/crash-on-resize       # Critical production fix
```

---

## AI Agent Guidelines

When AI agents work on features:

1. **Create dedicated worktree** for each task
2. **Stay on assigned branch** - don't switch branches
3. **Commit frequently** with clear messages
4. **Push before context ends** to preserve work
5. **Don't merge to develop** - create PR for human review

### Example AI Session Start

```bash
# Human sets up worktree for AI
git worktree add ../vibe-game-engine-ai-task -b feature/ai-task develop

# AI works in that directory
cd ../vibe-game-engine-ai-task
# ... AI does work ...
git add . && git commit -m "feat(x): description"
git push -u origin feature/ai-task
```

---

## Quick Reference

| Action | Command |
|--------|---------|
| Create worktree | `git worktree add ../path -b branch-name develop` |
| List worktrees | `git worktree list` |
| Remove worktree | `git worktree remove ../path` |
| Switch to develop | `git checkout develop` |
| Update from develop | `git fetch origin && git rebase origin/develop` |
| Push new branch | `git push -u origin branch-name` |

---

*Last Updated: January 2026*
