# ADR-0066: The Inspector changes several entities by the places that changed, as one command

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#724) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-EDITOR-124. Issues #666, #672 |

## Context

With several entities selected the Inspector showed "N entities selected" and nothing else. The demo's courtyard has eight walls with one material, and each had to be changed alone. The editors of shipped engines and the design of the editor (`docs/editor/design.md`, "Inspector") show the components that the selected entities share, with a value in which they differ shown as mixed, and set a value on all of them.

Three things had to be decided: what a field of several entities shows, what a change writes into each entity, and how many undo steps it is.

## Decision

**The fields show the first entity, and mark the places where the others differ.** The pane makes a view of the selection: the first entity with only the components that all have, each with the fields that its type leaves out filled from the default of the type, and the set of places (paths of names, down to the element of a list) where any other entity differs. A field at such a place shows "—". The other choice was a merged value per field type, with a "mixed" state in every kind of field; the set of places needs no change in the fields but one flag, and the comparison is the same for every kind of value, also for the values of the game's components that the editor knows only as JSON.

**A change writes only the places that changed.** The field code changes the data of the view as it changes the data of one entity. For several, the data before and after are compared, and only the leaves that differ (a number, one element of a vector or a colour, a text) are written into the data of each entity. Setting the roughness of the eight walls leaves the colour of each wall; setting X of their scale leaves Y and Z of each. The other choice, writing the whole component of the view into every entity, is simpler and wrong: it copies the values of the first entity into all, also those that the user did not touch. A list whose length differs is one place, and is set whole.

**The transform is changed per axis.** A change of one number of the position, rotation or scale sets that number of each entity. The rotation is set as an angle in degrees about one axis, from the Euler angles of each entity, as the Inspector shows it for one.

**One command for all.** `SetEntityValuesCommand`, which changed the values of one entity, holds the values before and after of a list of entities; `EditorSession::set_values_of_entities` makes one from a change applied to each. A change of several is one undo step, and the frames of one drag merge into one step, as they do for one entity. The other choice, one command per entity grouped by a new command of commands, would have given the history a second way to merge.

## Consequences

- The session's operation is `pub(crate)`: the shell is its only user, and the type of the change it takes (`EntityValues`) is not public.
- What is not shared is not shown: a component that one entity lacks, the names and the tags. Add Component adds to one entity.
- A value of the first entity is what a drag starts from when the entities differ, as in the editors of shipped engines.
