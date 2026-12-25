# Software Development Lifecycle

Internal document. It describes how a change moves from an idea to a release, what each phase
produces, and the quality gate that must be passed before the next phase starts.

Status: **draft for review**.

Related documents:

- `CONTRIBUTING.md`: code standards and tooling. This document says *when* they are checked.
- `GIT_WORKFLOW.md`: branch and worktree mechanics.
- `docs/requirements/README.md`: how requirements are written.

---

## 1. Principles

1. **Nothing is built without a requirement.** Every behavioural change traces to a requirement
   in `docs/requirements/`. Pure maintenance (formatting, dependency bumps, CI) is exempt and
   says so in the pull request.
2. **A gate is a list of checks that can be decided.** Each check is either run by a machine or
   ticked by a named role. "Looks good" is not a check.
3. **Automate what can be decided by a machine.** Reviewer time is spent on what cannot:
   whether the requirement is right, whether the design is sound, whether the tests prove it.
4. **A gate that is not enforced does not exist.** Checks that are advisory today are listed as
   such in section 5, with what it takes to enforce them.
5. **Small batches.** One requirement, or a few closely related ones, per pull request.

## 2. Roles

| Role | Responsibility |
|---|---|
| Author | Writes the requirement, the design or the code. May be a person or an AI agent. |
| Reviewer | Reviews a pull request. Never the author of that pull request. |
| Maintainer | Accepts requirements and decision records, approves releases, owns this process. |

An AI agent may act as author and as reviewer. The decision that passes a gate is made by a
person: the maintainer reads the review and performs the merge.

The organisation has one member, and GitHub does not let an author approve their own pull
request. Independent review is therefore provided by an automated AI review that reports as a
status check and as comments on the pull request, not by a required approval.

## 3. Lifecycle overview

```
 Intake ──G1──▶ Requirement ──G2──▶ Design ──G3──▶ Implementation ──G4──▶ Review
                                                                             │
                                                                            G5
                                                                             ▼
                 Maintenance ◀──────── Release ◀──G6── Integration (develop)
```

| # | Phase | Output | Gate to leave it |
|---|---|---|---|
| 1 | Intake | An issue describing a finding, a bug or an idea | G1 Triage |
| 2 | Requirement | A requirement file with status `Accepted` | G2 Requirement accepted |
| 3 | Design | A decision record, when one is needed | G3 Design accepted |
| 4 | Implementation | A branch with code and tests | G4 Ready for review |
| 5 | Review | An approved pull request | G5 Merge |
| 6 | Integration | The change on `develop`, verified | G6 Release readiness |
| 7 | Release | A tagged version | none; feeds Maintenance |
| 8 | Maintenance | Findings and bugs, which re-enter at Intake | none |

Not every change passes through every phase. Section 6 lists the shortened paths.

---

## 4. Phases and gates

### 4.1 Intake

**Purpose.** Capture a problem or an idea before deciding anything about it.

**Activities**

- Record the item as a GitHub issue: what was observed or what is wanted, and where.
- Reviews and audits (for example `devlog/research/engine-review-2026-12-02.md`) are intake in
  bulk: each finding is an intake item.

**Gate G1: Triage**

| Check | By |
|---|---|
| The item is not a duplicate of an existing issue or requirement | Maintainer |
| It is classified: defect, gap, improvement, or maintenance | Maintainer |
| It is either rejected with a reason, or assigned to be written as a requirement | Maintainer |

### 4.2 Requirement

**Purpose.** State what must be true and how it will be checked, before any design.

**Activities**

- Write one or more requirement files from the template. A finding that describes several
  behaviours becomes several requirements.
- Set priority. Record dependencies on other requirements in *Notes*.
- Open a pull request with the requirement at status `Proposed`.

**Gate G2: Requirement accepted**

| Check | By |
|---|---|
| The file passes `scripts/requirements_index.py --check` (fields, sections, allowed values) | CI |
| The statement describes one behaviour and does not prescribe an implementation | Reviewer |
| Every acceptance criterion can be decided true or false | Reviewer |
| The verification method is named and is feasible | Reviewer |
| Priority is set according to the definitions in the requirements guide | Maintainer |
| Status is changed to `Accepted` | Maintainer |

Work does not start on a requirement that is still `Proposed`.

### 4.3 Design

**Purpose.** Decide *how*, when the choice is expensive to reverse.

A decision record is required when a change does any of the following:

- adds, removes or changes the dependency direction between crates;
- changes a public API of a crate, a file format or a shader interface;
- adds a dependency;
- chooses between alternatives that were both seriously considered (for example: wire in the
  GPU-driven renderer or delete it; finish the editor's own UI toolkit or adopt egui);
- adds `unsafe` code.

Otherwise the design is described in the pull request and this phase is skipped.

**Activities**

- Write `docs/decisions/ADR-NNNN-title.md`: context, options considered, decision, consequences,
  and the requirements it serves.

**Gate G3: Design accepted**

| Check | By |
|---|---|
| The record names the requirements it serves | Reviewer |
| At least two options are described, with the reason for the choice | Reviewer |
| Consequences include what becomes harder | Reviewer |
| The decision is accepted | Maintainer |

### 4.4 Implementation

**Purpose.** Build the change with the tests that verify it.

**Activities**

- Branch from `develop` as `type/<issue>-short-name`, where `type` is one of the commit types
  (`feat`, `fix`, `refactor`, `docs`, `test`, `chore`); see `GIT_WORKFLOW.md`.
- Write the tests named in the requirement's *Verification* section. Each test that verifies an
  acceptance criterion names the requirement identifier.
- Update user documentation that the change makes wrong.
- Set the requirement's status to `Implemented`, or to `Verified` when every acceptance
  criterion has a test.
- Keep commits in the form `type(scope): description`, without AI attribution.

**Gate G4: Ready for review**

The author confirms these before opening the pull request (or before marking a draft as ready).

| Check | By |
|---|---|
| `cargo fmt --all -- --check` is clean | Author, then CI |
| `cargo clippy --all-targets --all-features -- -D warnings` is clean | Author, then CI |
| `cargo test --workspace --all-features` passes | Author, then CI |
| The pull request description is filled in from the template | Author |
| The description names the requirement identifiers, or states why none applies | Author, then CI |
| The description references the issue | Author, then CI |
| The change contains nothing outside its stated scope | Author |

### 4.5 Review

**Purpose.** Independently confirm the change does what the requirement says, and nothing else.

**Activities**

- CI runs every automated check.
- The reviewer reads the diff against the requirement's acceptance criteria.
- Review comments are resolved by a change or by an answer; none are left open.

**Gate G5: Merge**

Automated checks:

| Check | State |
|---|---|
| Format (`cargo fmt --check`) | Enforced in CI |
| Lint (`cargo clippy -D warnings`) | Enforced in CI |
| The basic tests (`CONTRIBUTING.md` 7.7) | Enforced in CI |
| API docs (`cargo doc` with warnings denied) | Enforced in CI |
| Security and licences (`cargo audit`, `cargo deny check`) | Enforced in CI |
| AI review | **To add**; see section 7 |
| Doctests (`cargo test --doc`) | Enforced in CI |
| Requirements index valid and up to date | Enforced in CI |
| Book builds (`mdbook build docs`) | Enforced in CI |
| Pull request title matches `type(scope): description` | Enforced in CI |
| No AI attribution in commit messages | Enforced in CI |
| Description references a requirement or states an exemption | Enforced in CI |
| Description references an issue | Enforced in CI |
| 2D physics backend builds and tests (REQ-PHYS-007) | Enforced in CI: `vibe-physics-2d` is a crate of the workspace, built by clippy and tested by the basic tests |

Manual checks:

| Check | By |
|---|---|
| Each acceptance criterion of the referenced requirements is met, and a test shows it | Reviewer |
| New tests would fail without the change | Reviewer |
| No unrelated changes | Reviewer |
| Public API changes and new dependencies have an accepted decision record | Reviewer |
| `unsafe` code has a `SAFETY` comment and explicit approval | Maintainer |
| The requirement's status in the diff matches what was delivered | Reviewer |
| The AI review has run on the final commit and every comment it raised is resolved | Maintainer |

A pull request is merged only when every automated check is green and every manual check is
ticked. Merging is by squash: the pull request becomes one commit on `develop`, with the pull
request's title as the subject and its description as the body. The individual commits stay
visible on the pull request page.

### 4.6 Integration

**Purpose.** Confirm the change holds on `develop` together with everything else.

**Activities**

- CI runs on the merge commit on `develop`.
- The workflow `Full tests` runs every test every two hours, when `develop` has a new commit.
  When a test fails it opens an issue (`CONTRIBUTING.md` 7.7).
- The nightly workflow runs Miri on the pure-logic crates, `cargo udeps`, and the tests under
  `cargo llvm-cov` for a report of coverage.
- A failure of either is an intake item of the highest priority: it is fixed or the change that
  caused it is reverted before other work is merged.

**Gate G6: Release readiness**

| Check | By |
|---|---|
| CI on the head of `develop` is green | CI |
| The last `Full tests` and nightly runs are green | CI |
| No open requirement with priority `Critical` is targeted at this release | Maintainer |
| Every requirement delivered in this release has status `Verified` | Script, **to add** |
| `CHANGELOG.md` lists the user-visible changes, by requirement identifier | Maintainer |
| The getting-started guide compiles and runs against this version | CI, **to add** |

### 4.7 Release

**Activities**

- Merge `develop` into the release branch `main` with a merge commit, so the history of pull
  requests is kept. Tag the version on `main` and publish release notes generated from the
  changelog.

`main` does not exist yet. It is created from `develop` at the first release and gets the same
branch protection. Merge commits are disabled in the repository settings today; they are enabled
for the release merge.

### 4.8 Maintenance

- A bug report is an intake item. If it shows that a `Verified` requirement is not met, the
  requirement's status goes back to `Accepted` and the fix adds the missing test.
- Periodic reviews (architecture, dependencies, documentation) are scheduled work and produce
  intake items in bulk.

---

## 4.9 Parallel work

Several sessions, human or AI, work on the repository at the same time. The unit of
coordination is the GitHub issue: every piece of work belongs to one, and the issue shows who
has it and how far it is.

| Rule | Why |
|---|---|
| Before starting, fetch and read the open issues and pull requests | Finds work already claimed or already done |
| Claim an issue with the label `status: in-progress` and a comment naming the branch; a workflow then assigns it to whoever added the label | The assignee shows who has the issue in GitHub's own views. All sessions act as the same GitHub user, so the branch comment is what tells them apart |
| Do not start an issue that already carries `status: in-progress` | Prevents two sessions doing the same work |
| Name the branch `type/<issue>-short-name` | The branch leads to the issue and back |
| One git worktree per issue on a shared machine | Two sessions in one directory overwrite each other's files |
| Record progress, changes of plan and blockers as issue comments | Another session can continue from the issue alone |
| Check existing code against the current `develop` before describing it | A description written from an earlier read can be out of date within the hour |
| The pull request says `Closes #N` | Merging closes the issue; a workflow then removes its status labels |
| Change shared files (`.github/`, root `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml`) under their own issue | These are where unrelated work collides |
| Generated files are not committed | `docs/requirements/catalog.md` and `docs/SUMMARY.md` changed in every requirements pull request and conflicted |
| The number of requirements of a status is not written in a document; `python3 scripts/requirements_index.py --check` prints it | The numbers in the development log put six pull requests in conflict at the same time, and were wrong after some merges |

An issue is a unit of work and is closed when the work is merged. A requirement is a statement
that stays true and is never closed. An issue for requirement work names the requirement and
links to its file; it does not restate it.

Labels: `status: in-progress`, `status: blocked`, and one `area: …` label per area. Issue types
(Task, Bug, Feature) are the organisation's defaults. Issue templates exist for a finding, for
requirement work and for maintenance.

## 5. What is enforced today

As of 2026-12-13:

| Mechanism | State |
|---|---|
| CI on pull requests | Runs: format, lint, code limits, basic tests, API docs, security, requirements and book, pull request metadata. Doctests and renderer counts run after the merge; a pull request skips them, which counts as passed. |
| Branch protection on `develop` | **On.** A pull request is required; direct pushes, force pushes and deletion are blocked; the rules apply to administrators. |
| Required status checks | **On.** Ten checks: format, lint, code limits, tests, doctests, renderer counts, API docs, security, requirements and book, pull request metadata. |
| Required approvals | 0, by decision; see section 2. |
| Merge method | Squash only. Subject is the pull request title, body is its description. |
| CI on pushes to `develop` | Runs. |
| Interface tests of the editor | Interaction tests run in the job `Tests`. Picture snapshots, on the software Vulkan driver, and the window test, on a virtual display, run in the workflow `Full tests`. A failed snapshot uploads its pictures as the artifact `snapshot-failures`. How to update a snapshot: `CONTRIBUTING.md` 7.4. |
| Pull request template | In place, with the G4 and G5 checklists. |
| AI review | **Not set up.** |
| `Full tests` workflow | Runs every two hours on `develop`. A failed test opens an issue. |
| Nightly workflow | Runs. Results are not connected to any gate. |

A new CI job becomes a gate only when it is added to the required status checks. Add it after
it has run on `develop`, otherwise every open pull request is blocked waiting for a check that
never reports.

## 6. Shortened paths

| Kind of change | Phases | Notes |
|---|---|---|
| Behaviour change | All | The default. |
| Requirement-only pull request | Intake → Requirement → Review | Adds or edits requirement files. Passes G2 and the automated part of G5. |
| Defect in a `Verified` requirement | Intake → Implementation → Review | The requirement exists; the fix adds the missing test. |
| Maintenance (CI, formatting, dependency patch bumps) | Implementation → Review | The description states "No requirement: maintenance". |
| Documentation fix | Implementation → Review | Same exemption. |
| Hotfix on a released version | Implementation → Review → Release | Intake and requirement are written afterwards, within the same week. |

## 7. Proposed automation

In order of value for effort. Each item is small enough for one pull request.

| # | Item | Gate | What it does |
|---|---|---|---|
| 1 | Branch protection on `develop` | G5 | **Done.** Requires the CI jobs and a pull request; blocks direct pushes. |
| 2 | Run CI on pushes to `develop` | G6 | **Done.** Makes "CI on the head of `develop` is green" checkable. |
| 3 | Requirements job in CI | G2, G5 | **Done.** `scripts/requirements_index.py --check` and `mdbook build docs`. |
| 4 | Pull request template | G4 | **Done.** The G4 and G5 manual checklists, a "Requirements" field, a "Scope" field. |
| 5 | Pull request metadata check | G5 | **Done.** Title format; a `REQ-…` identifier or an explicit exemption in the description; no AI attribution in commit messages. |
| 6 | Doctest job | G5 | **Done.** `cargo test --doc --all-features`. |
| 7 | AI review on pull requests | G5 | A workflow reviews each pull request on open and on every push, and posts its findings as comments on the changed lines. |
| 8 | 2D physics job | G5 | **Not needed** (#633). The 2D backend is the crate `vibe-physics-2d`, which the jobs of the workspace build and test (REQ-PHYS-007, ADR-0079). |
| 9 | Requirement status checks | G6 | Script mode that fails when a requirement is `Verified` but no test names its identifier. |
| 10 | Issue sync | G1 | Create or update one issue per requirement from the requirement files. |
| 11 | Code standards ratchet | G5 | **Done** (#196). Enforces the `CONTRIBUTING.md` limits against a baseline; see section 8. |

Not proposed for automation: judging whether acceptance criteria are the right ones, whether a
test proves its criterion, and whether a design is sound. Those stay with the reviewer.

## 8. Enforcing the code standards

`CONTRIBUTING.md` set limits that nothing checked. Each can be checked by a machine. The table
was the proposal; what is built is said in its rows and below it.

| Rule | Mechanism |
|---|---|
| Functions under 50 lines, nesting of 4 or less | Clippy `too_many_lines` and `excessive_nesting`, thresholds in `clippy.toml`. **Done**: run by `scripts/code_standards.py` (below) |
| Files under 500 lines | A script in CI; clippy has no such lint. **Done**: `scripts/code_standards.py` |
| No bare `.unwrap()` in library code | Clippy `unwrap_used`, allowed in tests. **Done**: `scripts/code_standards.py` |
| No `unsafe` | `unsafe_code = "forbid"` for the workspace, with explicit exceptions for the renderer's one block and for the border to the ECS library in `crates/vibe-ecs` (ADR-0012). Not built |
| No dead code | Remove the crate-wide `allow(dead_code)`; the compiler then reports it. **Done** (#260, step 1 of ADR-0010) |
| No unused dependencies | `cargo udeps` runs nightly; a faster check can run on pull requests |
| Commit format, no AI attribution | A script in CI. **Done**: the job "PR metadata" |
| Coverage | `cargo-llvm-cov` in CI |
| Fuzzing | A nightly job, once fuzz targets exist for the pack reader and the scene parser |
| Property tests | Not automatable; checked in review |

The existing code already breaks several of these (84 files over 500 lines, about 278 functions
over 50 lines, 46 bare `unwrap` calls). Turning the checks on as they are would fail every pull
request. They are introduced as a **ratchet**:

1. Record today's violations in a baseline file in the repository.
2. CI fails when a change adds a violation or makes an existing one worse.
3. A change that removes a violation also removes it from the baseline.
4. The baseline never grows. A rule is fully enforced when its baseline is empty.

Built on 2026-12-05 (issue #196) for the length of files and functions, nesting and `unwrap`:
`scripts/code_standards.py` with the baseline `scripts/code_standards_baseline.json`, run by the
CI job "Code limits (ratchet)". The baseline of that day, over all targets: 68 files over 500
lines, 121 functions over 50 lines, 200 places nested deeper than 4, 35 `unwrap` calls outside
tests. The numbers in the paragraph above are an earlier count made by another method.

Coverage follows the same idea: no fixed target at first, only that it does not decrease.

## 9. Decisions

| Date | Decision |
|---|---|
| 2026-12-03 | A release branch `main` will exist; releases are merge commits from `develop` (section 4.7). |
| 2026-12-03 | Branch protection is on for `develop`: pull request and the five CI jobs required, no required approvals, rules apply to administrators. |
| 2026-12-03 | Independent review is an automated AI review reporting as a check and as comments; the maintainer resolves the comments and merges. |
| 2026-12-03 | Squash is the only merge method for pull requests into `develop`. |
| 2026-12-03 | The `CONTRIBUTING.md` limits are enforced by a ratchet against a baseline, not removed. |
| 2026-12-05 | The job "Code limits (ratchet)" is a required status check of `develop`, after it passed on `develop` (section 8). |
| 2026-12-13 | The job "Renderer counts" is a required status check of `develop`, after it passed on `develop`. A change that alters the counts on purpose updates `tools/benchmark/counts.json` in the same pull request. |
| 2026-12-21 | A decision record (section 4.3) and the code that builds it go in one pull request. Merging it accepts the record and the code together; rejecting the record rejects the change. |
| 2026-12-21 | A change gets at most two review rounds: one independent review and one recheck of the fixes. The coordinator decides what is left after that. Small fixes of tests, lints and formatting need no further review. |
| 2026-12-21 | Studies are paused. The work goes to issues that can be closed. |
| 2026-12-25 | Two sessions work on each machine at the same time, plus a coordinator. |
| 2026-12-25 | The first priority is the stability of the moving picture (tracker #1353), then the finish of the picture (tracker #1329). |
| 2026-12-25 | OpenGL is not supported: the engine draws with Vulkan, DirectX 12 and Metal, and with WebGPU in a browser (#1268). The web with WebGPU is a target of the engine (#1264). |
