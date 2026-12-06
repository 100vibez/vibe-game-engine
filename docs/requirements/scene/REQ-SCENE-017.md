# REQ-SCENE-017: Writing a scene that was not changed gives the same bytes

| Field | Value |
|---|---|
| ID | REQ-SCENE-017 |
| Area | Scene |
| Priority | High |
| Status | Verified |
| Source | Issue #239; decision 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md`; the measurement in `devlog/research/study-scenes-and-large-worlds.md` |
| Crates | `vibe-scene`, `vibe-editor` |

## Requirement

Writing a scene document SHALL give the same text whenever the document has the same content, whatever the order in which its components and metadata were added.

## Rationale

The components of an entity and the metadata of a scene were kept in hash maps, and a hash map gives its entries in an order that changes from one run to the next. The study measured it: the same scene, written twice, gave two different files in every case. In git, a scene that was opened and saved shows as changed, a change of one value moves other lines, and two people who each changed one entity get a conflict. ADR-0011 keeps scenes as text so that a change can be reviewed and merged; that needs a file that changes only where the scene changed.

## Acceptance criteria

1. A scene that is written, read and written again gives the same bytes, for the indented and for the compact text.
2. The components of an entity are written sorted by name. So is the metadata of a scene.
3. Two documents with the same content, whose components were added in different orders, are written as the same text.
4. The entities of a scene and the tags of an entity are written in the order that the document has them: their order has a meaning (REQ-SCENE-005, REQ-SCENE-007).
5. A number of a transform that is written and read has the same bits as before.

## Verification

Tests named `req_scene_017_*` in `crates/vibe-scene/tests/format.rs`, on a scene of nine entities with eight components each, tags, a parent and metadata: five rounds of reading and writing (criterion 1), the compact text (1), the order of the component names and of the metadata in the text (2), two orders of insertion (3), the order of entities and tags (4), and seven `f32` values that are hard to write, such as 0.1, 1/3 and the largest value (5).

## Notes

`EntityData::components` and `SceneDocument::metadata` are sorted maps. The type of the first has the name `vibe_scene::Components`; the editor uses it where it named the hash map.

The fields inside the data of one component are sorted by name as well, because that is how `serde_json` keeps an object when its feature `preserve_order` is off, as it is in this workspace. Criterion 1 holds with either setting.

Files that were written before this are still read. The first save by the editor writes them in the fixed order, once.

Not covered: the order in which the editor adds entities to a scene, and a fixed form for numbers that are not transforms, which are written as the scene has them.
