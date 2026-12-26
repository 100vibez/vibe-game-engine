# ADR-0210: Undo of file operations

| Field | Value |
|---|---|
| Status | Proposed. Built with the pull request that adds this record (#1380) |
| Date | 2026-12-26 |
| Serves | [REQ-EDITOR-304](../requirements/editor/REQ-EDITOR-304.md), issue #1380 |
| Rests on | [ADR-0142](ADR-0142-moving-an-asset-and-its-references.md), [ADR-0209](ADR-0209-deleted-assets-go-to-the-trash-of-the-system.md) |

## Context

Rename, move, New Folder, Duplicate and Delete change files of the project. Each scene has a history of its own (`crates/vibe-editor/src/commands/`), whose commands change one scene and cannot fail. A step of files belongs to no scene, can fail, and other programs change the same files. Two questions follow: where the steps are kept, and what the one key for Undo acts on.

## Options considered

What Undo acts on:

1. **The pane that was used last.** After a press in the Assets pane it is the files, else the active scene.
2. **One order over all.** Always the last thing done. A person who undoes in a scene then moves files without a look at the pane. The scenes have an order each, so a closed scene or a change of the tab leaves holes in it.
3. **Items of its own in the menu of the pane.** The key does nothing for files, where people press it first.

How a step goes back:

1. **By a new plan**, as if the person moved the file back. A model would then take along the files that only it uses now, which need not be those that came with it, and links would keep a new form that leads to the same file.
2. **By the steps that were taken, in reverse**, without a check. It writes over what changed since.
3. **By the checks of a new move, with the files of the old one.** The same code refuses the same things, and the texts of before are written where a file still has the text that the move gave it.

## Decision

- The session has one history for files, `FileHistory` in `crates/vibe-editor/src/session/move_asset/undo.rs`, beside the histories of the scenes. It has 50 steps, is not written to the disk, and goes with the project.
- Undo follows the pane that was used last (option 1). The Edit menu says which step it acts on, so that nobody has to know the rule.
- A move goes back by the checks of a move with the files of the old one (option 3).
- A copy goes to the trash and comes back from it on Redo. Making it again would give it a new identity. A deletion comes back from the trash. For both the step keeps where the files are.
- A step checks the identity of the asset, not its bytes: a picture that was painted over since is still the asset that moved. A copy that was changed goes to the trash as it is, and comes back so.
- A refused step stays in the history.

## Consequences

- With the Assets pane used last and no step of files, the key does nothing, also when the scene has a step. A press in the scene changes that.
- After a step that failed and could not put back all files, the history is empty: no step knows the files any more.
- Emptying the trash ends the steps that need it.
- Saves of a shared material (REQ-EDITOR-290, criterion 6) can be a step of the same history: a write with the bytes before and after. That is decided with #671.
