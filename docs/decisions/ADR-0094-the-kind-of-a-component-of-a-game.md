# ADR-0094: A game names the icon and the colour of the kind of its component

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#823) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | [Editor Interface Design](../editor/design.md), "Design language" and "Viewport"; issue #794; REQ-EDITOR-220 |

## Context

The editor shows the kind of an entity with an icon on its row in the Hierarchy and, for an entity that the engine draws nothing for, with a marker in the viewport: the icon of the kind on a disc of the kind's colour (REQ-EDITOR-110, REQ-EDITOR-147). The kind comes from the components (`crates/vibe-editor/src/shell/hierarchy/kind.rs`). The engine's components each say a kind: a camera, a light, a sky. A component of a game says nothing: every entity whose kind comes from a component of the game is one kind, drawn with the script icon on a grey disc. In the demo's courtyard the door, the pressure plate, the pickups and the exit therefore look alike, and like nothing the design page draws (issue #794).

The editor does not run the code of a game. It learns the components of a game from the description that the game writes into its project, `Components.vtypes` (ADR-0028). Whatever the game says about the kind of its component has to be in that description.

The kinds are part of the theme: each colour of a kind meets 3:1 on the panel and carries `text.on-kind` at 4.5:1 or more (`docs/editor/design.md`, "Colour"; `crates/vibe-editor/tests/theme.rs`). The icons are the editor's icon font, Phosphor 2.1.2, and the editor names only the icons that its table lists (`scripts/editor_icons.py`, ADR-0037).

## Options

1. **The game names an icon and a colour of the editor.** The description of a component gets an optional `kind` with `icon`, the official name of an icon of the editor's table (`door-open`, `coin`), and `color`, the name of a colour of a kind of the theme (`gameplay`, `light`). The editor looks both up; a name it does not know falls back to the default. Every colour that can appear has passed the theme's contrast test, and every icon has been drawn on the contact sheet.
2. **The game gives a picture and any colour.** The description names an image file of the project and an RGB colour. A game can draw what it likes, but the editor has to load pictures for rows and markers, a picture can be of any size and weight, and nothing keeps its colour readable on the panel or under `text.on-kind`.
3. **The game names one of the editor's kinds.** A closed list such as `trigger`, `pickup`, `door`. Simple, but the editor has to guess every game's kinds; a kind that it lacks cannot be said.
4. **The editor guesses from the name of the component.** `Door` gets a door. A rule of names in the editor, wrong for any name it did not foresee.

## Decision

Option 1.

- `ComponentType` (in `vibe-scene`) gets `kind: Option<ComponentKind>`, and `ComponentKind` has `icon` and `color`, both texts. `ComponentType::shown_as(icon, color)` sets it. The field is left out of the file when it is `None`, and a reader that does not know it ignores it, so the version of the file stays 1.
- The editor knows, for a kind of a game, every icon of its table by its official name; its table gains a group of icons for things of games (a door that opens, a key, a coin, a flag, a heart, a target and others). It knows the colours of the kinds by the names of their tokens without `kind.`: `mesh`, `light`, `camera`, `sky`, `character`, `material`, `sound`, `scene`, `gameplay`, `physics`, `other`.
- **The default.** A component of a game that names no kind, or a name that the editor does not know, gives the puzzle piece on `kind.gameplay`, a colour of its own for the things of a game: triggers and components of the game. A collider without anything that is drawn gets `kind.physics`. No kind is grey any more except an empty entity.
- **Which kind wins.** The kind that a game names comes after the camera, the lights, the sky and the character, and before the trigger, the instance of a scene and the mesh: the game said what the entity is. Of two components of the game that name a kind, the first by name decides.

## Consequences

- A game says the kind of a component in one call: `ComponentType::of::<Door>("Door").shown_as("door-open", "gameplay")`, given to `Game::describe_component`. A component that is only registered, as the demo's are today, is shown with the default.
- The kind reaches the editor when the game writes its description again (ADR-0028: Play and Build do, or `VIBE_WRITE_COMPONENT_TYPES`).
- A game is limited to the icons of the editor's table. A wanted icon is one line in the table of the script and a new contact sheet; the font already has it.
- A misspelt name shows the default, without an error: the row and the marker still say "a component of the game".

## Not decided here

- Whether the Inspector shows the kind beside the name of a component (issue #793 decides how the Inspector shows kinds, with this table as the one source).
- Kinds for the engine's own components that have none today (`AudioSource`, `RigidBody` alone).
