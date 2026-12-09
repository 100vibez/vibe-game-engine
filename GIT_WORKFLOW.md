# Git Workflow

How branches, worktrees and pull requests are used in this repository. Several sessions, human
or AI, work on it at the same time; `CLAUDE.md` ("Parallel Work") and
`devlog/process/sdlc.md` (section 4.9) give the rules for sharing the work, and this page gives
the commands.

---

## Branches

| Branch | Purpose | Created from | Merges to |
|---|---|---|---|
| `main` | Releases. It does not exist yet: it is created from `develop` at the first release | `develop` | - |
| `develop` | Integration of finished work. The default branch | - | `main`, at a release |
| `type/<issue>-short-name` | The work of one issue | `origin/develop` | `develop`, by a pull request |

`type` is one of the commit types: `feat`, `fix`, `refactor`, `docs`, `test`, `chore`. The
number is the issue's, so the branch leads to the issue and back. Examples:
`fix/42-external-force`, `docs/333-decisions-process-devlog`.

## Rules

1. **Never commit to `main` or `develop`.** Every change reaches `develop` through a pull request.
   Branch protection requires it and blocks direct pushes and force pushes.
2. **One issue, one branch, one worktree.** Claim the issue first (`CLAUDE.md`, "Parallel Work").
   Never work in a directory that another session uses.
3. **Bring `develop` in by merging, not by rebasing.** `git fetch origin && git merge origin/develop`.
   A rebase rewrites commits that are already pushed and then needs a force push, which is not
   done without the maintainer's permission.
4. **Pull requests are merged by squash**, by the maintainer. The pull request becomes one commit
   on `develop` with its title as the subject. A session does not merge.
5. **Push before a session ends**, and leave the issue in a state that another session can
   continue from.

---

## Worktrees

Each issue gets its own git worktree, next to the main checkout:

```
~/Developer/Projects/100vibez/
├── vibe-game-engine/          ← main checkout, on develop
├── vibe-game-engine-42/       ← fix/42-external-force
└── vibe-game-engine-333/      ← docs/333-decisions-process-devlog
```

| Action | Command |
|---|---|
| Create, with a new branch | `git worktree add -b <branch> ../vibe-game-engine-<issue> origin/develop` |
| Create, for a branch that exists on GitHub | `git worktree add ../vibe-game-engine-<issue> <branch>` |
| List | `git worktree list` |
| Remove, after the merge | `git worktree remove ../vibe-game-engine-<issue>` |
| Clean up a directory deleted by hand | `git worktree prune` |

A worktree is removed when its pull request is merged, not before.

---

## Common Workflows

### Starting Work on an Issue

```bash
cd ~/Developer/Projects/100vibez/vibe-game-engine
git fetch origin
gh issue list && gh pr list            # is the work already claimed or done?

# Claim the issue; the comment tells sessions apart, since all share one GitHub user
gh issue edit 42 --add-label "status: in-progress"
gh issue comment 42 --body "Branch: \`fix/42-external-force\`, worktree \`vibe-game-engine-42\`.

<!-- session -->"

# Branch and worktree in one command, from the newest develop
git worktree add -b fix/42-external-force ../vibe-game-engine-42 origin/develop
cd ../vibe-game-engine-42
```

### Committing

```bash
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo test
python3 scripts/code_standards.py

git add <files>
git commit -m "fix(physics): apply external forces every step"
```

Messages are `type(scope): description`, without AI attribution: the pull request check
rejects it.

### Keeping a Branch Up to Date

```bash
git fetch origin
git merge origin/develop       # resolve conflicts, run the checks again, push
```

### Opening a Pull Request

```bash
git push -u origin $(git branch --show-current)
gh pr create --base develop
```

The description follows `.github/pull_request_template.md`: it says `Closes #N` (or `Refs #N`
when the issue stays open), and names the requirements or says `No requirement: <reason>`.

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

`main` does not exist yet. At the first release it is created from `develop` and gets the same
branch protection (`devlog/process/sdlc.md`, section 4.7). A release is a pull request from
`develop` into `main`, merged with a merge commit so that the history of pull requests is kept,
and a tag on `main`:

```bash
gh pr create --base main --head develop --title "chore(release): v0.2.0"
# after the maintainer merged it
git fetch origin
git tag -a v0.2.0 origin/main -m "Release v0.2.0"
git push origin v0.2.0
```

### Hotfix on a Released Version

A fix that cannot wait for the next release is branched from `main`, as
`fix/<issue>-short-name`, and merged into `main` by a pull request. A second pull request then
merges `main` into `develop`, so that the fix is not lost at the next release.

---

## Quick Reference

| Action | Command |
|---|---|
| Create branch and worktree | `git worktree add -b <type>/<issue>-<name> ../vibe-game-engine-<issue> origin/develop` |
| List worktrees | `git worktree list` |
| Update from develop | `git fetch origin && git merge origin/develop` |
| Push a new branch | `git push -u origin $(git branch --show-current)` |
| Open a pull request | `gh pr create --base develop` |
| Watch a pull request | `python3 scripts/watch_pr.py <number>`, in the background |
| After the merge | `git worktree remove ../vibe-game-engine-<issue>` and `git branch -D <branch>` |

---

*Last updated: 2026-12-09*
