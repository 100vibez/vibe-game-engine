# REQ-EDITOR-131: A tile of the Assets pane shows a thumbnail card, the name and the kind

| Field | Value |
|---|---|
| ID | REQ-EDITOR-131 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #667; `docs/editor/design.md`, "Assets" |
| Crates | `vibe-editor` |

## Requirement

A tile of a file in the grid of the Assets pane SHALL show a card with the file's picture or the icon of its kind and a strip of the kind's colour, the file's name on up to two lines that keep its start and its end, and its kind; a tile of a folder SHALL show a large folder icon without a card.

## Rationale

Tiles were coloured squares with the kind's name written on them (Model, Image, File) and one line of name cut at its end. The textures of the demo differ only at the end of their names (`metal_plate_diff_1k`, `metal_plate_nor_gl_1k`, `metal_plate_arm_1k`), which all showed as `metal_plate_…`. Sounds, skies and every other file looked alike.

## Acceptance criteria

1. The kinds are Folder, Model (`.gltf`, `.glb`), Texture (`.png`, `.jpg`, `.jpeg`), Sky (`.hdr`, `.exr`), Sound (`.ogg`, `.wav`, `.mp3`, `.flac`), Scene (REQ-EDITOR-060) and other files. Each has an icon of the generated table and a colour token of the design page; the kind of another file is written as its extension, as "TXT file", or "File" without one.
2. The card is square, on `bg.input`, with a strip of 2 points of the kind's colour along its bottom. An image, model or scene with a picture shows it fitted into the card; any other file shows the kind's icon in the kind's colour.
3. The name of a file of a known kind is shown without its extension; another file and a folder show their whole name. The accessible name of the tile is the whole file name, and its tooltip gives the whole name, the kind and the path in the content folder.
4. A name that fits the tile is one line. A longer one breaks after a separator (`_`, `-`, `.` or a space) near the end of the first line, or else where the line is full; when the rest is too long for the second line, that line is an ellipsis and as much of the end of the name as fits.
5. Under the name, the kind in small text of `text.secondary`.
6. A selected tile has the fill of `selection`; a tile under the pointer, `bg.hover`.

## Verification

`req_editor_131_*` in `crates/vibe-editor/src/shell/assets/name_fit.rs` (criterion 4) and `crates/vibe-editor/src/shell/assets/tests.rs` (criteria 1 and 3). The look (criteria 2, 5 and 6) is in the snapshot `assets_pane` (REQ-EDITOR-019) and is judged by eye with screenshots of the real editor and the demo project.
