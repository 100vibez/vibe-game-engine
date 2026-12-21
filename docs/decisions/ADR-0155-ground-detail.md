# ADR-0155: A material can draw ground detail without an image

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1213) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | Issue #1031, REQ-EDITOR-289, REQ-EDITOR-097, REQ-RND-046 |

## Context

A new floor needs a sense of scale even with the grid off. There may be no project to hold a file. The same floor has to appear in the game and after a save. Identifying it by its name, size or colour would change existing scenes. Drawing an editor overlay would lose the effect in the game. A picture shipped with the editor would need a way to travel with builds and to avoid a visible repeat.

## Decision

Append `Ground` to `TextureMapping`. Only the daylight starter opts in. Keep `Mesh` as the default. Like `Box`, the new mapping uses object axes measured in metres (ADR-0041). The third coordinate of the mapping uniform selects 2 for Ground. No layout or binding changes. The registry offers all three choices.

In both forward and deferred shading, blend hashed grey samples spaced 20 cm apart and vary the base colour by up to 5%. Fade the variation as a pixel covers more of a cell so that distant samples cannot flash during a turn. In the deferred path, stagger red and blue in opposite directions by up to 0.3% before storing the colour. Otherwise a single step in the eight-bit colour buffer can change all three channels together and exceed the motion limit. Keep the sum of those offsets zero on a grey floor. Do not change alpha, normals, lighting, shadows or geometry.

## Consequences

The mapping travels in the existing material field in text and packed scenes. No asset, importer, download or new component field is needed. The document format stays at version 2. Existing mapping names and binary indices keep their meanings. Older readers cannot decode a material using the new choice. Select Mesh and save again before using that scene with an older build. Code matching every mapping must handle the extra variant. Ground uses the same UV scale as Box, so changing the scale changes the grain as well.

The Environment pane continues to edit the same entities under ADR-0127. REQ-EDITOR-288 changes which rows it presents, without changing how the sky or exposure is rendered.
