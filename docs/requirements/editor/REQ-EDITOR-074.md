# REQ-EDITOR-074: The Inspector changes each field of a described component with a field of its kind

| Field | Value |
|---|---|
| ID | REQ-EDITOR-074 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #573; ADR-0028 |
| Crates | `vibe-editor`, `vibe-scene` |

## Requirement

For a component whose type the editor knows, the Inspector SHALL show every field of the type with a field that fits what it holds: a number, a whole number, a flag, a text, a choice from a list, a vector, a colour, a list of numbers, or the fields of a field that has fields, so that a game reads every value that is set there.

## Rationale

The Inspector showed a value by what its JSON is (REQ-EDITOR-014). A variant of an enum is a text there, and a colour and a position are lists of numbers with no names, so a typed text that is not a variant gave a component that a game cannot read. A field that the scene left out was not shown at all. A type that the game or the engine describes (ADR-0028) says what each field holds.

## Acceptance criteria

1. A field that the type describes as a choice is a list of its texts, which shows the current one. A click on another sets it.
2. A vector has a number field for each number, named X, Y, Z and W after the name of the field.
3. A colour has a button that shows the colour and opens a colour picker, and a number field from 0 to 1 for each part, named R, G, B and, for four parts, A. Every change made in one opening of the picker is one undo step.
4. A list of numbers has a number field for each number, a button that adds a number at the end (a copy of the last), and a button that removes the last. A list of whole numbers stays whole.
5. A field with fields of its own, such as the look of a text, shows a row for each of them, with the field of its kind.
6. A field that the scene leaves out shows the default of the type. A change of one field writes that field and leaves the others as they are.
7. A number, a whole number, a flag and a text are changed as REQ-EDITOR-014 says.
8. A game that spawns the scene after any of these changes reads the component with the value set, and reports no problem.
9. Each choice, typed number, click and text is one undo step, and so is one drag. In play mode the fields are disabled.
10. The built-in components of the engine are described too: `TextOnScreen` has a list for its place and for the alignment of its text, and a colour for its text.

## Verification

Tests in `crates/vibe-editor/tests/game_components/kinds.rs`, named `req_editor_074_*`, with `egui_kittest` and the type `Door` of the game made in the test, which has a field of each kind. Criterion 8 is checked by spawning the scene after the changes. The part of criterion 3 about the picker is checked by inspection: the picker is egui's, and its changes carry one drag id per opening, as a drag on a number field does (`crates/vibe-editor/src/shell/inspector/kinds.rs`).

## Notes

An entity is REQ-EDITOR-075 and the path of an asset REQ-EDITOR-076. A long name of a field is cut short with an ellipsis; a vector and a colour are one row (REQ-EDITOR-121). A range for a number, an enum with data and a list of vectors are not kinds yet; such a field is shown by its value. `RigidBody` and `Collider` keep the fields of REQ-EDITOR-072.
