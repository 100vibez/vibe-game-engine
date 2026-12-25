# ADR-0053: Hidden and locked are states of the editor's view, kept with the open scene

| Field | Value |
|---|---|
| Status | Accepted by the maintainer on 2026-12-25. Built with #704, the pull request that added this record |
| Date | 2026-12-14 |
| Serves | [Editor Interface Design](../editor/design.md), "Hierarchy"; issue #665; REQ-EDITOR-113, REQ-EDITOR-114 |

## Context

Each row of the Hierarchy gets an eye and a lock (design page, "Hierarchy"). The eye hides an entity in the viewport, so that the user can see and reach what is behind it; the lock keeps a click in the viewport from selecting it, so that a floor or a wall is not picked by mistake while the user works on what stands on it.

A scene already has a flag that looks like the eye: `enabled` of an entity (`crates/vibe-scene/src/entity.rs`). A game leaves out an entity that is not enabled, with everything under it. Hiding something to work behind it must not change the game, so the eye is not that flag.

The question is where the two new states are kept, and what they change.

## Options

| | Kept in | Saved | Shared with the team | Undo | Marks the scene as changed |
|---|---|---|---|---|---|
| A | Fields of each entity in the scene file | yes | yes, through version control | yes | yes |
| B | The open scene in the editor | no | no | no | no |
| C | B, and a file per user in the project's `.vibe/Saved` folder | yes | no | no | no |

- **A** changes the scene format (`vibe-scene`, a crate the game reads) for states that the game never uses. Hiding a wall to look behind it becomes a change of the scene, which a save writes, version control shows and a colleague receives. Every click on an eye is a step of undo between the steps that changed the scene.
- **B** keeps the states with the selection and the undo history of the open scene (`OpenScene`). Nothing is written; closing the scene or the editor shows and unlocks everything again.
- **C** is B, plus the states written per scene to the folder that already holds the list of open scenes of one user (`open_scenes.json`, generated and not kept in version control).

## Decision

**B**, with C as a later step if users ask for the states to last.

The editor keeps, for each open scene, the entities that the user hid and those that the user locked (`crate::scene::ViewFlags`). An entity under a hidden or locked entity follows it, as an entity under a disabled entity does in a game. The states:

- change only the editor's viewport: a hidden entity is not drawn (it is drawn as not enabled), has no marker and cannot be clicked; a locked entity is drawn and cannot be clicked. The Hierarchy still selects both;
- are not written to the scene file, are not a step of undo, and do not mark the scene as changed;
- do not reach a game started with Play, which reads the scene file.

B needs no change of the scene format and no new file, and it can grow into C without a change of what the user sees, since C only adds the saving.

## Consequences

- A user who hides something and closes the scene finds it shown again the next time. The eye in the Hierarchy is the only place that shows the state, and it is shown whenever the state is not the default, so nothing stays hidden without a sign.
- A hidden light does not light the viewport, as it is not drawn; a hidden sky is not drawn either. This is what hiding means in the editors this one is compared with.
- The renderer of the viewport is given a copy of the scene with the hidden entities disabled when something is hidden, and the scene itself otherwise. Toggling the eye respawns the scene in the viewport, as toggling `enabled` does.
