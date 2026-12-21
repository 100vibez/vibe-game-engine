# ADR-0050: Import copies files into the folder that the Assets pane shows

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#712) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-EDITOR-133. Issue #667; `docs/editor/design.md`, "Assets" |

## Context

The design of the Assets pane has an Import button in its toolbar, and the empty state of a folder says "Drop files here or Import". The editor had no import: a user put files into the content folder with the system's file manager and pressed Refresh.

Assets of a project are files under its content folder; the asset registry gives each one an id in a `.vmeta` file beside it, and scenes and materials name them by their path in the project. A model in glTF form is often several files: the `.gltf` JSON, a `.bin` buffer and images, which the JSON names by paths relative to itself.

What an import has to give:

- The files are in the project afterwards, so that the project can be moved, built and shared alone.
- A model keeps working: the files it names are where it looks for them.
- Nothing in the project is overwritten.
- The originals are left as they are.

## Options considered

1. **Reference the files where they are.** Nothing is copied, but the project then depends on folders outside it; a build or another machine does not find them.
2. **Move the files into the project.** The originals disappear from where the user keeps them, which a drop from a download folder does not expect.
3. **Copy the files into the folder shown, as they are.** Simple, and right for a texture or a sound. A `.gltf` copied alone loses its buffer and images; copied with them into the same folder, its companions can meet files of the same name, such as `textures/` of another model.
4. **Copy, and copy a `.gltf` with the files it names into a folder of its own.** The relative paths in the JSON stay valid, and its files meet no other file. The model is then one folder, as the demo project keeps its models.
5. **Convert on import** (a `.gltf` to a `.glb`, images to a compressed format). That is the work of an import pipeline with settings per file (ADR-0026), not of copying.

## Decision

Option 4. Import copies each chosen file or folder into the folder that the Assets pane shows. A folder is copied with everything in it. A `.gltf` file that names files beside it by relative URIs (its `buffers` and `images`; `data:` URIs and paths that leave its folder are not followed) is copied with them into a new folder named after the model, keeping their relative paths. A name that is taken gets a number: `crate 2.png`, `wooden_crate 2/`. Files dropped on the editor's window are imported the same way as files chosen in the dialog of Import.

After the copy, the content folders are scanned again so that the new files have ids in the asset registry, the pane reads its folder again, and the first file made is selected. Each source that cannot be copied is reported in the Console; the others are still copied.

The file dialog of the shell's `FilePicker` gains `pick_many`, for a dialog in which several files are chosen. Its default answers with `pick`, so existing pickers, such as those of the tests, work unchanged.

## Consequences

- Import is undone by deleting the files; there is no step of undo for it, as there is none for changes of files in the Assets pane yet.
- A model whose buffers or images lie outside its folder (`../shared.bin`) is copied without them and shows as broken until they are copied too.
- Large files are copied on the interface thread, which stops the editor while it copies. The demo's largest file is 6 MB; a progress of the copy in the status bar belongs with the notifications of long work (#669).
