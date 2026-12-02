# Software Development Lifecycle

Internal document. It describes how a change moves from an idea to a release, what each phase
produces, and the quality gate that must be passed before the next phase starts.

Status: **draft for review**. Sections marked *Open decision* need a maintainer's answer.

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

An AI agent may act as author and may assist a review, but the approval that passes a gate is
given by a person.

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
| The file passes `scripts/requirements_index.py --check` (fields, sections, index up to date) | CI |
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
  GPU-driven renderer or delete it; keep `vibe-ui` or adopt another toolkit);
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

- Branch from `develop`: `feature/…`, `fix/…`, `docs/…`, `chore/…`.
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
| Tests (`cargo nextest run --all-features`) | Enforced in CI |
| API docs (`cargo doc` with warnings denied) | Enforced in CI |
| Security and licences (`cargo audit`, `cargo deny check`) | Enforced in CI |
| Doctests (`cargo test --doc`) | **To add**: nextest does not run doctests |
| Requirements index valid and up to date | **To add** |
| Book builds (`mdbook build docs`) | **To add** |
| Pull request title matches `type(scope): description` | **To add** |
| No AI attribution in commit messages | **To add** |
| Description references a requirement or states an exemption | **To add** |
| 2D physics backend builds and tests (REQ-PHYS-007) | **To add** |

Manual checks:

| Check | By |
|---|---|
| Each acceptance criterion of the referenced requirements is met, and a test shows it | Reviewer |
| New tests would fail without the change | Reviewer |
| No unrelated changes | Reviewer |
| Public API changes and new dependencies have an accepted decision record | Reviewer |
| `unsafe` code has a `SAFETY` comment and explicit approval | Maintainer |
| The requirement's status in the diff matches what was delivered | Reviewer |
| At least one approval from someone other than the author | GitHub |

A pull request is merged only when every automated check is green and every manual check is
ticked. The author does not merge their own pull request without an approval.

### 4.6 Integration

**Purpose.** Confirm the change holds on `develop` together with everything else.

**Activities**

- CI runs on the merge commit on `develop`.
- The nightly workflow runs Miri on the pure-logic crates and `cargo udeps`.
- A nightly failure is an intake item of the highest priority: it is fixed or the change that
  caused it is reverted before other work is merged.

**Gate G6: Release readiness**

| Check | By |
|---|---|
| CI on the head of `develop` is green | CI |
| The last nightly run is green | CI |
| No open requirement with priority `Critical` is targeted at this release | Maintainer |
| Every requirement delivered in this release has status `Verified` | Script, **to add** |
| `CHANGELOG.md` lists the user-visible changes, by requirement identifier | Maintainer |
| The getting-started guide compiles and runs against this version | CI, **to add** |

### 4.7 Release

**Activities**

- Merge `develop` into the release branch, tag the version, publish release notes generated
  from the changelog.

*Open decision.* The documents describe a `main` branch that does not exist; `develop` is the
default branch and the only one. Either create `main` as the release branch, or declare that
releases are tags on `develop` and remove `main` from the documents and from CI triggers.

### 4.8 Maintenance

- A bug report is an intake item. If it shows that a `Verified` requirement is not met, the
  requirement's status goes back to `Accepted` and the fix adds the missing test.
- Periodic reviews (architecture, dependencies, documentation) are scheduled work and produce
  intake items in bulk.

---

## 5. What is enforced today

As of 2026-12-03:

| Mechanism | State |
|---|---|
| CI on pull requests | Runs. Five jobs: format, lint, tests, docs, security. |
| CI on pushes to `develop` | **Does not run.** The workflow triggers on pushes to `main` only. |
| Required status checks | **None.** `develop` has no branch protection; a red pull request can be merged. |
| Required review | **None.** Direct pushes to `develop` are possible. |
| Pull request template | **None.** |
| Nightly workflow | Runs. Results are not connected to any gate. |

Until branch protection is on, G5 depends on discipline. Enabling it is the single change that
turns this document from a description into a process.

*Open decision.* The repository is private. Branch protection on private repositories depends
on the GitHub plan of the organisation; confirm it is available, or accept that enforcement
starts when the repository becomes public.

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
| 1 | Branch protection on `develop` | G5 | Require the CI jobs and one approval; block direct pushes. |
| 2 | Run CI on pushes to `develop` | G6 | Makes "CI on the head of `develop` is green" checkable. |
| 3 | Requirements job in CI | G2, G5 | `scripts/requirements_index.py --check` and `mdbook build docs`. |
| 4 | Pull request template | G4 | The G4 and G5 manual checklists, a "Requirements" field, a "Scope" field. |
| 5 | Pull request metadata check | G5 | Title format; a `REQ-…` identifier or an explicit exemption in the description; no AI attribution in commit messages. |
| 6 | Doctest job | G5 | `cargo test --doc --all-features`. |
| 7 | `CODEOWNERS` | G5 | Routes review; makes "maintainer approval for `unsafe` and public API" enforceable per path. |
| 8 | 2D physics job | G5 | Implements REQ-PHYS-007. |
| 9 | Requirement status checks | G6 | Script mode that fails when a requirement is `Verified` but no test names its identifier. |
| 10 | Issue sync | G1 | Create or update one issue per requirement from the requirement files. |

Not proposed for automation: judging whether acceptance criteria are the right ones, whether a
test proves its criterion, and whether a design is sound. Those stay with the reviewer.

## 8. Open decisions

1. **Release branch.** Create `main`, or release from tags on `develop` (section 4.7).
2. **Branch protection.** Available on the current plan, or deferred until the repository is
   public (section 5).
3. **Review with one maintainer.** With a single human contributor, "approval from someone other
   than the author" cannot be met for the maintainer's own pull requests. Options: an AI review
   as the independent read with the maintainer approving, or a second human reviewer.
4. **Merge method.** Merge commits, squash or rebase. Squash gives one commit per pull request
   and makes the title check sufficient; merge commits keep the author's history.
5. **Existing rules in `CONTRIBUTING.md` that nothing enforces** (file and function length
   limits, `#![forbid(unsafe_code)]`, coverage, fuzzing). Decide for each: enforce it, or remove
   it from the document.
