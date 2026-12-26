# ADR-0142: Moving an asset and its references

| Field | Value |
|---|---|
| Status | Proposed. Rewritten on 26 December 2026 to its first option, by the maintainer's decision |
| Date | 2026-12-20, rewritten 2026-12-26 |
| Serves | [REQ-EDITOR-276](../requirements/editor/REQ-EDITOR-276.md), [#932](https://github.com/100vibez/vibe-game-engine/issues/932), #1376 |
| Rests on | [ADR-0189](ADR-0189-assets-are-named-by-identity.md) |

## Context

A model can keep its GUID and still break a game, when scenes and packs name it by its path. Another file at the old path makes the mistake harder to see.

## Options considered

1. **Name everything by identity.** A move changes the file and its `.vmeta`. It needs a resolver in the engine, a table in a pack, and a conversion of the scenes that name paths.
2. **Rename first and repair references as they are found.** A late file that cannot be read leaves a mixed project.
3. **Plan the whole change, stage the new files, and keep the old ones until all are in place.** Every scene, open tab, recovery copy, sheet, setting and undo step that names the asset is rewritten. It needs locks between editors, a record for the recovery after a crash, and a rule for each of about 25 kinds of data, now and for every kind to come.

## Decision

**Option 1.** The first form of this record chose option 3. It is not built. The text is in the history of this file, up to commit `84b498a2`.

The reason: option 3 makes each move expensive and risky for good, and still misses what is not on the disk of the person who moves, such as the branch of another. Option 1 costs its work once, in steps 1 and 2 of ADR-0189.

What is left for a move, in step 3:

- **What moves**: the file, its `.vmeta`, and for a glTF model the buffers and pictures that only it uses, with the links in the model.
- **Before the move**, a list of what still names the file by its path. It only reads. The person decides.
- **After a write that failed**, the files are where they were.
- **The state of the editor**: open tabs, their recovery copies, the views of a scene, the recent files, the selection and the start scene of the project hold paths of scenes, and follow.
- **Names**: which are refused, and when two are the same on another system.

REQ-EDITOR-276 is changed to this with step 3.

## Consequences

- No transaction over a project, no locks between editors and no new dependency for them.
- What names an asset by its path is not repaired by a move. The list says what that is, and the command of step 2 converts it.
