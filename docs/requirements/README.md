# Requirements

This section holds the engine's requirements: statements of what the engine must do, each with
criteria that can be checked and a named way to verify it.

The files here are the source of truth. GitHub issues track the work and link back to a
requirement; they do not restate it.

The full list is the *Index* page of the built book. It is generated from these files and is
not committed; see "Building the index" below.

## What a requirement is

A requirement says what must be true, not what is wrong today and not how to build it.

| | Example |
|---|---|
| Finding | "Camera rotation is ignored; every camera looks at the world origin." |
| Requirement | "The renderer SHALL derive the view matrix from the camera's `GlobalTransform`." |
| Design | "Invert the `GlobalTransform` matrix in `collect_camera_data`." |

A finding is recorded in the requirement's *Rationale*. Design belongs in the pull request that
implements it, or in an architecture decision record when the choice is significant.

Each requirement must be:

- **Singular**: one behaviour. If the statement needs "and" between unrelated behaviours, split it.
- **Verifiable**: every acceptance criterion can be decided true or false by a test or an inspection.
- **Stable**: it stays true after it is implemented. It is not a task that gets closed.

## File layout

One file per requirement, in a folder per area:

```
docs/requirements/
├── README.md         this page
├── TEMPLATE.md       copy this to start a new requirement
├── catalog.md        the index; generated, not committed
├── assets/           REQ-ASSET-NNN.md
├── audio/            REQ-AUDIO-NNN.md
├── core/             REQ-CORE-NNN.md
├── demo/             REQ-DEMO-NNN.md
├── editor/           REQ-EDITOR-NNN.md
├── input/            REQ-INPUT-NNN.md
├── physics/          REQ-PHYS-NNN.md
├── rendering/        REQ-RND-NNN.md
├── scene/            REQ-SCENE-NNN.md
├── text/             REQ-TEXT-NNN.md
└── ui/               REQ-UI-NNN.md
```

## Identifiers

`REQ-<AREA>-<NNN>`, numbered from 001 within each area. An identifier is never reused or
renumbered, even when the requirement is rejected or superseded.

| Area | Folder | Covers |
|---|---|---|
| `ASSET` | `assets/` | Names of assets, handles, loading, state, removal |
| `AUDIO` | `audio/` | Sounds and music, volumes, sound placed in the world |
| `CORE` | `core/` | App loop, schedules, time, transforms, hierarchy |
| `DEMO` | `demo/` | The demo game in `demo/`: its levels and the tools for looking at them |
| `EDITOR` | `editor/` | The editor application: its state, operations and interface |
| `INPUT` | `input/` | Keyboard, mouse, touch, gamepad |
| `PHYS` | `physics/` | Rigid bodies, colliders, simulation, queries |
| `RND` | `rendering/` | Renderer, lighting, shading, post-processing |
| `SCENE` | `scene/` | Scene documents, loading, spawning, saving |
| `TEXT` | `text/` | Fonts, layout and drawing of text |
| `UI` | `ui/` | Menus of games: layout, focus, input that a menu takes, drawing |

New areas are added to this table when their first requirement is written.

## Fields

Every requirement starts with a field table. The index is generated from it, so the field names
and the allowed values are fixed.

| Field | Allowed values |
|---|---|
| ID | The identifier; must match the file name |
| Area | The area's display name |
| Priority | `Critical`, `High`, `Medium`, `Low` |
| Status | `Proposed`, `Accepted`, `Implemented`, `Verified`, `Rejected`, `Superseded` |
| Source | Where the requirement came from: a review finding, an issue, a decision record |
| Crates | The crates expected to change |

### Priority

| Priority | Meaning |
|---|---|
| Critical | Without it the output is wrong, data is lost, or a documented feature does not function |
| High | A significant defect or gap with no acceptable workaround |
| Medium | A defect or gap with a workaround, or a maintainability problem |
| Low | An improvement |

### Status

| Status | Meaning | Who changes it |
|---|---|---|
| Proposed | Written, not yet agreed | Author, in the pull request that adds it |
| Accepted | Agreed; work may start | Maintainer, when that pull request is merged or later |
| Implemented | Code merged; verification not yet complete | The implementing pull request |
| Verified | Every acceptance criterion is covered by the named verification | The pull request that completes verification |
| Rejected | Decided against; the file stays, with the reason in *Notes* | Maintainer |
| Superseded | Replaced; *Notes* names the replacement | Author of the replacement |

The check of the requirement files (`scripts/requirements_index.py`) fails when a `Verified` requirement names, in backticks, a file or folder under `crates/`, `examples/`, `tools/` or `scripts/` that does not exist. A requirement that is not yet verified may name the test file it plans.

## Adding or changing a requirement

1. Copy `TEMPLATE.md` into the area's folder under the next free identifier.
2. Fill in every section. Leave *Notes* out if there is nothing to say.
3. Run `python3 scripts/requirements_index.py --check` to validate the file.
4. Open a pull request. The requirement is reviewed like code.

Changing the *Requirement* or *Acceptance criteria* of an `Accepted` requirement also needs a
pull request. If the change alters what must be built, set the status back to `Accepted`.

## Building the index

`catalog.md` and the book's table of contents (`docs/SUMMARY.md`) are generated, ignored by git
and never edited by hand. Two pull requests that add requirements therefore never conflict in them.

```bash
scripts/docs.sh          # generate, then serve the book locally and open it
scripts/docs.sh build    # generate, then build the site into target/book
```

The book is published at <https://100vibez.github.io/vibe-game-engine/> from every push to
`develop` that changes the documentation.

Pages of the book outside this section are listed by hand in `docs/SUMMARY.in.md`.

Both commands, and CI, also run `scripts/check_links.py`, which fails when a relative link in
any page points at a file that does not exist or that is outside `docs/`.

## Traceability

- A pull request that implements a requirement names its identifier in the description.
- A test that verifies an acceptance criterion names the identifier in a comment or in its name.
- The issue that tracks the work on a requirement names its identifier and links to its file.

Searching the repository for an identifier therefore finds the requirement, the code review that
implemented it and the tests that verify it.
