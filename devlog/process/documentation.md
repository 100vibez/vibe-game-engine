# The manual and the engineering handbook

Proposed publication plan for [#1045](https://github.com/100vibez/vibe-game-engine/issues/1045).
The current book still includes requirements. Keep it online until the replacement passes
the checks below. The [lifecycle](sdlc.md) governs changes and release approval.

## Where to change a fact

A game developer needs the command, the result and a way to recover when it fails.
An engine contributor needs the contract, the reason for it and evidence from a particular
revision. Keep both in the engine repository so a change can update them in one pull request.

| Question | Edit here | Derive or link from there |
|---|---|---|
| How do I do it? | One task in the manual, with a working example under `examples/` | Lessons, Markdown for agents, search and the example gallery |
| What can I import? | Rust exports, doc comments and Cargo manifests | rustdoc, supported feature combinations and the crate graph |
| What must happen? | [One requirement](../../docs/requirements/README.md) with numbered criteria | Catalog and release coverage |
| Why this design? | [Decision record](../../docs/decisions/) with acceptance evidence and successors | Links from the subsystem overview and review |
| How does it work now? | A subsystem map checked against the code | Current architecture overview |
| What might change? | Design or research with its question, date and limits | Links to adopted decisions or remaining questions |
| Who has the work? | Issue, claim comment, milestone and PR | Saved GitHub searches with refresh time |
| What passed? | Named tests or inspections and retained results | Coverage by criterion, target and revision |
| What ships? | Reviewed release scope and changelog | Support matrix, migration notes and release feed |

Keep the current paths of requirements and decisions through the first release. Give
the handbook its own navigation without renaming files referenced in issues and code.
Keep licenses with their assets. A future marketing site can own announcements and
showcases separately and consume release links from the engine.

## How to document a change

1. Claim the issue following the [Git workflow](../../GIT_WORKFLOW.md). For a behaviour
   change, follow the requirement and design gates in the lifecycle. A correction to
   documentation uses the maintenance path.
2. Check current code and tests. Put the procedure in one guide. Include the working
   directory, prerequisites, feature flags, external downloads, code execution or
   file replacement, the expected result and recovery. Take code from a compiled
   example where possible. Label incomplete fragments.
3. Link the relevant issue, decisions and requirements in the PR. Identify the affected
   guide or explain why user instructions stay the same. Keep review and assignments
   on GitHub. Move lasting decisions into the repository.
4. Run `scripts/docs.sh build` and inspect the rendered page, its links and the
   corresponding example. Check the user task from an external package as well as
   inside the workspace. A feature enabled by another crate can mask a missing dependency.
5. On a confirmed regression follow section 4.8 of the lifecycle. Return a Verified
   requirement to Accepted and add the missing test. Keep earlier run evidence dated.

## Example of a trace

Run the [guide checks](../testing/guide-checks.md) to compile the independent
examples and retain a revision-specific log of the Play tests.

A user asks how to undo edits made while playing in the Viewport. Explain the default
and the point at which the undo command expires in the guide. The handbook should
show how a reviewer can check that answer.

- [Issue #920](https://github.com/100vibez/vibe-game-engine/issues/920) and
  [PR #952](https://github.com/100vibez/vibe-game-engine/pull/952) identify the work.
- [ADR-0115](../../docs/decisions/ADR-0115-changes-to-a-scene-reach-the-running-game.md)
  records the direction. [ADR-0120](../../docs/decisions/ADR-0120-the-edit-message-and-what-stop-does-with-edits.md)
  describes the history during Play. Its original status mentions acceptance on merge.
  Check adoption against the PR before treating that field as a definitive state.
- [REQ-EDITOR-262](../../docs/requirements/editor/REQ-EDITOR-262.md) defines the criteria.
  [Live edits](../../crates/vibe-editor/tests/play_game/live_edits.rs) checks retention,
  undo, the effect of a later change and opting out. [Preferences](../../crates/vibe-editor/src/preferences/play.rs)
  and the [top bar tests](../../crates/vibe-editor/tests/top_bar.rs) cover the default and control.
- The release report needs the actual result for each criterion on the candidate.
  A matching function name or a closed issue alone cannot establish that the check passed.

## Publication contract

The [renderer proposal](../../docs/decisions/ADR-0134-documentation-builds.md) describes the trial.
Use one stable logical identifier per guide, independent of title and filename. Keep
REQ and ADR identifiers and reject ambiguous references. Generate backlinks from
declared links. Preserve a replacement link for a superseded record.

- **Manual** starts with a first 2D and 3D game, editor projects and shipping.
  Follow with concepts, task guides, formats, troubleshooting, API and migrations.
  A user must be able to finish a task without opening engineering records.
- **Handbook** starts with the subsystem map and release gaps. Link to requirements,
  decisions, designs, verification, delivery, process and research. Make archive search
  opt-in. Keep the handbook local or in CI artifacts until its readership is decided.
  Separate indexes alone cannot enforce access restrictions.
- **Agents** get a versioned `llms.txt`, a task index and clean Markdown from the
  same inputs as the reader. Include exact URLs, revision, prerequisites, argument
  list, side effects, expected result and whether the example was compiled or observed.
  Keep contributor instructions and internal evidence out of the public output.
- **Versions** use `next/` for develop and immutable version paths for tags. Include
  matching rustdoc. Introduce `stable/` only on the first approved release. Resolve
  a version switch by logical ID, with an explicit unavailable result if absent.

## Before changing the published site

1. Build both outputs in clean directories from explicit inputs. Check every old route
   and heading under the configured Pages prefix. For a moved page provide an equivalent
   guide or a reviewed transition notice. Decide whether existing requirement links
   can go to a public handbook before redirecting them.
2. Crawl the built files and check local targets and anchors. Inspect HTML, search,
   scripts, raw downloads and feeds for material from the wrong audience. Exercise
   keyboard navigation, small screens and reading with scripts disabled.
3. Ask a reader and an agent to run a sample, add a 2D collider and recover edits
   after Play. Check that the instructions work at the selected version. Verify
   the actual rendered result separately from compilation.
4. At G6 join the reviewed release scope to each criterion and target. Record the
   revision, operating system, backend, features, check result and durable artifact
   location. Pending scope or missing, stale, skipped or failing required evidence
   blocks promotion. Give exclusions a reason and show the behaviour is outside
   the delivered contract.
5. Rehearse restoring the previous site and search index. Publish immutable files,
   verify them, then change the stable pointer. Retire the old build only after a
   successful cutover and rollback rehearsal.
