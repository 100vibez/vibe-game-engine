# Demo Game Plan

A small game, made in the editor and run by the engine, that is as close to a real game as the
engine can make it. It shows what the engine and the editor can do, and it finds what they
cannot: every gap it meets becomes an issue with requirements, as any other work does.

The tracker on GitHub is #558. This page says what the game is, what it needs that does not
exist yet, and in which order the work is done. It does not decide how each part is built: the
parts that need a decision record get one before their code.

**Last updated:** 2026-12-15 (#558, #561, #569, #573, #579, #599, #600, #608, #612, #660, #795)

---

## Decided

With the maintainer, on 2026-12-13:

| Question | Answer | Why |
|---|---|---|
| Genre | First-person puzzles | It shows the renderer, the light and the physics, and needs no visible character: skinning and animation, which do not exist at all, are not on its path. |
| Game logic | Rust, in a crate of the demo | Games already add plugins, systems and components (`Game::register_component`, `crates/vibe-engine/src/game.rs`). A scripting language would be a new subsystem, and the demo would wait for it. |
| Content | CC0 models, materials and sounds | Real files test the importers and make it look like a game. They are fetched by a script, as Sponza is (`scripts/fetch_sponza.py`), and not kept in git. |

## The game

The player walks through three levels and solves a few physical puzzles in each: carry boxes
onto plates, open doors, turn the power back on, climb. Each level ends at an exit that loads
the next.

| Scene | What happens | What it shows |
|---|---|---|
| Main menu | Title, Start, Quit; a slow camera over level 1 behind it | Game UI, a scene in the background, the change to a level |
| 1. Courtyard | Outdoors by day. Learn to walk, look, jump and carry. A box on a plate opens the gate. | Sky, sun and cascaded shadows, fog, vegetation from models, the character, pickup, a sensor and a door |
| 2. Archive | Indoors and dark. Two plates need two boxes; a lever turns the power on and the lamps light up one after another. | Many point and spot lights and their shadows, indirect light, lights changed by the game, sounds in 3D |
| 3. Tower | Climb by stacking boxes and riding a moving platform to the top, where the last switch ends the game. | Stacks of bodies, a kinematic platform, height and a far view |
| End | Thanks, and the authors of the content | Text, the list of CC0 sources |

Esc shows a pause menu over any level: Resume, Restart level, Main menu, Quit.

The demo defines its own components, which the levels are built from in the editor:
`Player`, `Pickup`, `PressurePlate` (which door it opens), `Door`, `Lever`, `PoweredLight`,
`MovingPlatform` (its stops), `LevelExit` (the next scene) and `SoundSource` until the engine
has one. Links between them are `EntityRef` fields, which the scene format already resolves
(`crates/vibe-scene/src/entity_ref.rs`).

## What exists

Checked on `develop` at b3f5d8d (2026-12-13).

- **Scenes.** Text `.vscene` files with nested instances (prefabs) and overrides, binary packs
  built from them, and a stamp that refuses a pack built for other component types (#519, #531,
  #541). A game loads one scene and changes to another (`Scenes::change_to`,
  `crates/vibe-engine/src/scenes.rs`), but no example does.
- **Renderer.** PBR, deferred and forward, clustered lights, cascaded and point and spot
  shadows, ambient occlusion, TAA, bloom, auto-exposure, fog, sky and IBL, text on the screen
  and in the world (`docs/rendering/feature-matrix.md`).
- **Physics.** Rapier 0.36: bodies of every kind, colliders, sensors with events, ray casts
  without normals or filters (`crates/vibe-physics/`). Rapier itself has a kinematic character
  controller (`rapier3d::control::KinematicCharacterController`), which the engine does not
  use yet.
- **Input.** Keyboard, mouse with raw motion, touch, and actions that are pressed or not
  (`crates/vibe-input/src/action.rs`).
- **Assets.** glTF meshes, materials and textures, compressed textures, asset packs, the
  project file and the registry (`crates/vibe-assets/`).
- **Editor.** Scene tabs, the engine's renderer in the viewport (#518), nine components to add
  in the Inspector, models dropped from the Assets pane, and projects that open with their last
  scenes (#549).

## What is missing

Each line is a piece of work for an issue. ADR means that the process asks for a decision
record first (`devlog/process/sdlc.md`, section 4.3): a new dependency, a new public API or a
choice between real alternatives.

| # | Work | Why the demo needs it | ADR |
|---|---|---|---|
| G1 | **Demo project and crate**: a project folder with its `.vproject`, scenes and fetched content, and a crate that runs it. **Done** (#561, pull request #568): `demo/project/` and the crate `vibe-demo` in `demo/game/`, [ADR-0023](../../docs/decisions/ADR-0023-demo-and-game-projects.md) | Somewhere for the demo to live. A new workspace member changes the root `Cargo.toml`, so it has its own issue. | Yes: where it lives, and how a game finds its project |
| G2 | **The engine reads the project**: start scene and content folders from the `.vproject`. **Done** (#561, pull request #568): `Project::open` and `Game::project`, REQ-ASSET-019 to 021 | Until #561 only the editor read it (`crates/vibe-editor/src/project.rs`) | With G1 |
| G3 | **Character controller**: a capsule that walks, climbs steps and slopes, falls and jumps, on top of Rapier's | The player | Yes: [ADR-0025](../../docs/decisions/ADR-0025-character-controller.md). Built in #570 (issue #563): REQ-PHYS-020 to REQ-PHYS-024 |
| G4 | **Ray casts with normals and filters**, and shape casts. **Done** (#567). The demo picks up with a ray cast and finds what is on a plate with a shape cast (#599) | Picking up and using things; the ground under the player | No |
| G5 | **Axis input and mouse look**: actions with a value, relative mouse mode, actions from a file. Issue #564, pull request #569: REQ-INPUT-008 to 012 | Walking and looking; keys the player can change later | Written: `docs/decisions/ADR-0024-actions-with-a-value.md`, because the public API of `vibe-input` changes (`devlog/process/sdlc.md`, 4.3) |
| G6 | **Colliders from models**: a triangle or convex collider made from a glTF mesh | Walls and floors of real models. Today a triangle collider lists its points in the scene. | Yes: [ADR-0030](../../docs/decisions/ADR-0030-colliders-from-models.md). Built in #583 (issue #582): REQ-PHYS-025 to REQ-PHYS-028 |
| G7 | **Game components in the editor**: add and edit components that a game registers, `EntityRef` fields, tags | Levels are built from the demo's components | Yes: [ADR-0028](../../docs/decisions/ADR-0028-game-types-in-the-editor.md), the game writes `Components.vtypes`. In review: #580 (REQ-EDITOR-073 to 077) |
| G8 | **Play mode that runs the game** in the editor: physics and the game's systems, and back to the scene as it was | Trying a level where it is made | Decided in ADR-0028: the editor starts the program of the game on the scene. How it names and starts the program: [ADR-0033](../../docs/decisions/ADR-0033-play-starts-the-program-of-the-game.md), the section `[game]` of the project file and `VIBE_START_SCENE`. Done in #611 (issue #608; REQ-ASSET-022, 023, REQ-EDITOR-078 to 081); `demo/project` names `vibe-demo` |
| G9 | **Build from the editor**: scene and asset packs of the project, and a run of the game | The demo as players get it | Decided in [ADR-0034](../../docs/decisions/ADR-0034-a-build-of-the-project.md): File > Build makes `Build/` in the project with the release program, `Scenes.vpack` and `Assets.vpack` written by the program with its own types, and the project file; File > Run Build starts it. In review (issue #623; REQ-ASSET-024 to 026, REQ-EDITOR-082, 083) |
| G10 | **Audio**: sounds and music, volume, sounds placed in 3D | Done in #577: rodio, [ADR-0027](../../docs/decisions/ADR-0027-sound.md), REQ-AUDIO-001 to 005 | Yes: which library |
| G11 | **Game UI**: menus with buttons and focus, a HUD, a prompt to use a thing. Issue #579, in the pull request that closes it: REQ-UI-001 to 007 | The main and pause menus | Written: `docs/decisions/ADR-0029-game-ui.md`, the engine's own menus on `vibe-text` and the renderer |
| G12 | **Loading without a frozen frame**: a loading screen, or scenes read on a thread | `Scenes::change_to` blocks the frame | Shared with the streaming of ADR-0011 step 3 |
| G13 | **Lights and entities changed at run time**: switch lights and enable entities | The power coming back; doors that appear | No |
| G14 | **Content**: a set of CC0 models, materials and sounds, a fetch script with checksums, and the list of authors. Issue #612: `scripts/fetch_demo_content.py` fetches 71 files (about 32 MB), listed with their sizes and SHA-256 in `scripts/fetch_demo_content.json`, into `demo/project/Content/Fetched/`: five Poly Haven models (a crate, an iron gate, a manhole cover for the plates, a power box for the lever, a wall lamp), four Poly Haven materials (two concretes, a metal plate, wooden planks), a Poly Haven sky, and 28 sounds from OpenGameArt (Kenney's RPG sounds, rubberduck's wood and metal sounds, two ambient loops). The authors are in `demo/project/CREDITS.md`, written from the manifest. `cargo test -p vibe-demo --test fetched_content -- --ignored` reads each file with the engine's loaders and plays each sound in the demo game. The courtyard and the room are made of them (#660): floors, walls and curbs of scaled cubes with the four materials, placed at their size in metres ([REQ-RND-046](../../docs/requirements/rendering/REQ-RND-046.md), [ADR-0041](../../docs/decisions/ADR-0041-textures-at-their-size.md)), the crate as the box, the manhole cover as the plate, the iron gate, wall lamps, the power box, and the sky in the `Skybox`. The box, the plate and the gate keep colliders of primitives, so that the playthrough is the same without the content; the model is drawn by a child entity. Without the content the game says in its log how to fetch it, and `tests/levels.rs` checks that a build packs it **Art pass, #795:** the levels were made again as a game level: a courtyard in a warm late afternoon (Poly Haven sky `qwantani_late_afternoon_puresky`) with plaster walls on stone plinths and cornices, an arcade of stone piers with hanging lamps that glow, a paved walk, a well, houses with tiled roofs over the walls, a roofed passage lit by lamps and a door at the exit; and the room as a room, with a ceiling and beams, a window that the sun comes through, a lamp, furniture and a door. Entities are grouped under `Walls`, `Floor`, `Lighting`, `Props` and `Gameplay`; the pieces keep colliders of primitives (REQ-DEMO-003). The fetch grows to 188 files, about 71 MB; each material has its size in metres in the manifest. `VIBE_DEMO_VIEW` holds the eye for pictures of the game (REQ-DEMO-001). Missing for a look of a shipped game: decals (#818), the glow of model lamps (#819), glass (#820), reflection probes indoors (#763) | The look of a game | No |
| G15 | **Recorded input**: record what the player does and play it back with a fixed time step. Done in #598 (issue #565): REQ-INPUT-013 to 017 | The playthrough tests of every milestone | Written: [ADR-0031](../../docs/decisions/ADR-0031-recorded-input.md), because the public API of `vibe-input` and a file format are new (`devlog/process/sdlc.md`, 4.3) |

Not needed for this demo: skinning and animation, scripting, particles, gamepads, networking,
saved games. Each may follow later; the demo does not wait for them.

## Order of the work

Each milestone ends with something that can be played, and its checks pass before the next
starts.

### M1: A level in grey boxes

The courtyard, built from primitives, played with `cargo run`.

- G1, G2 (the project and the crate), G3 (character), G4 (ray casts), G5 (input),
  G15 (recorded input), the demo's pickup, plate, door and exit, and the change to a second
  grey level.
- **The level, issue #599.** The crate `vibe-demo` has the components `Player`, `Pickup`,
  `PressurePlate`, `Door` and `LevelExit`, which the scenes name. The start scene of the
  project is `Content/Scenes/Courtyard.vscene` (it was `Grey.vscene`): walk to a ledge, jump
  onto it, pick up the box, carry it onto the plate, and the gate sinks into the ground; behind
  it, the exit changes to `Content/Scenes/Room.vscene`, a grey room whose exit leads back. The
  actions Move, Look, Jump, Use and Throw have defaults in code and in
  `Config/Bindings.json` of the project, which a player changes. Tests in `demo/game/tests/`
  run the game without a window, one fixed step in each frame, with keys and mouse motion
  given frame by frame: each piece alone (`pieces.rs`) and the whole level from the start to
  the exit (`playthrough.rs`).
- **The recorded playthrough, issue #605.** `playthrough.rs` plays
  `demo/game/tests/recordings/courtyard.json` with `InputPlayer` and checks that the player
  reaches the ledge, the box, the plate, the open gate and the room, in that order, and that
  two runs of the recording in one process end the same. The file is made from the acts
  written in the test by `InputRecorder`, and made again with
  `cargo test -p vibe-demo --test playthrough -- --ignored make_the_recording`; a test fails
  when the file is not the recording of the acts.
- **Processors of another kind, issue #600.** Rapier's `enhanced-determinism` stays off. The
  recording gives the same run to the bit on the same kind of processor, and on x86 it
  reaches the same steps; the test checks the steps (REQ-INPUT-017, criterion 4).
- **Check:** a test plays the level from recorded input, from the start to the exit, and
  passes in CI.

### M2: Made in the editor

The same level, built and played in the editor.

- G7 (game components), G8 (play mode), G9 (build and run).
- **Check:** the courtyard is made in the editor only, without editing a scene file by hand,
  and runs the same from the editor and from the build.

### M3: It looks and sounds like a game

All scenes, with real content.

- G6, G10, G11, G12, G13, G14, then the archive, the tower, the menus and the end.
- **Pictures of the levels, issue #660.** `demo/game/tests/pictures.rs` draws each level from
  a fixed view, as the game draws it, and compares a small version of the picture with the one
  kept in `demo/game/tests/pictures/`. It needs the fetched content and a GPU, so it is run by
  hand (`-- --ignored`) and not in CI; `make_the_pictures` makes the kept pictures again.
- **Check:** the whole game is played from the main menu to the end by recorded input in CI,
  and each level has a picture compared with a stored one.

### M4: Measured

- Time per frame of each level on the M5 and the RTX machine, with limits taken from what
  shipped engines reach on the same machines, in the same way as the renderer's limits
  (`devlog/roadmap/render-engine.md`, step 1).
- A list of what the demo found, each with an issue.

## How it is checked

- **Playthrough tests.** The game reads recorded input and a fixed time step, so a level is
  played the same way each time. A test fails when the exit is not reached, or a puzzle state
  is not what the recording expects.
- **Pictures.** One fixed view per level, compared with a stored picture, as the render tests
  do (`crates/vibe-engine/tests/render_features/`).
- **Frame time.** Measured as in M4; a level that goes over its limit is a finding, and the
  limit is not raised to fit.
- **The editor.** M2's check is done by a person, once, and written down; what it finds
  becomes issues.

## Open questions

These are answered in the decision records named above, not here:

- ~~Where the demo lives in the repository (a `demo/` folder, or under `examples/`), and whether
  its project folder is the one the editor opens.~~ In `demo/`: the project that the editor
  opens is `demo/project/`, the crate is `demo/game/` (ADR-0023).
- How the editor learns the components of a game, and whether play mode runs inside the
  editor's process: answered by ADR-0028. The game writes a description of its components into
  its project, and play mode starts the program of the game.
- ~~Which audio library, and which UI toolkit for games.~~ The audio library is rodio
  (ADR-0027); menus are the engine's own, on `vibe-text` and the renderer (ADR-0029).
