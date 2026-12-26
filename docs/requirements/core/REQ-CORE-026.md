# REQ-CORE-026: A game in the editor's Viewport reads again a file that the editor says changed

| Field | Value |
|---|---|
| ID | REQ-CORE-026 |
| Area | Core |
| Priority | High |
| Status | Implemented |
| Source | Issue #924; ADR-0115, step 5; ADR-0120, "Step 5: assets read again". Criterion 5: issue #1465, accepted with the merge of its pull request |
| Crates | `vibe-engine` |

## Requirement

A game made with `Game` that plays in the editor's Viewport SHALL, for each `ToGame::AssetChanged` of the channel, read the named file again on a thread of its own and put its assets in place before a later frame (REQ-ASSET-029), without stopping its frames; and the editor SHALL refuse a game of version 6 of the channel.

## Rationale

A picture of 4096 by 4096 pixels takes tens of milliseconds to decode; read between two frames it would stop the game for that long. Loading reads files on threads (REQ-ASSET-009); a file read again does the same. A game of version 6 cannot read the message, writes it to its log as a line that is not a message, and the user sees nothing change, so version 7 makes the editor refuse it, and Play builds it anew.

## Acceptance criteria

1. After `AssetChanged` with the name of a file of a picture that the game has, the picture in the store is that of the file now, under the same handle, and the game writes a line that says so to its output, which the editor's Console shows.
2. A name that the game has no asset of is passed over.
3. The game goes on drawing frames while the file is read.
4. The message is a line of JSON, `{"AssetChanged":{"path":"Content/Textures/wall.png"}}`; `CHANNEL_VERSION` is 7 or later, and a hello of version 6 is refused with a message that says to build the game.
5. After `IdentitiesChanged`, which the editor sends when a `.vmeta` file of the content was made, changed, moved or removed, the game reads the identities of its assets again on a thread of its own, and finds each name with an identity at the path that the asset has now (REQ-ASSET-014). A file that changed in the same step is read after them, for the asset that has its path then. An asset that failed for its unknown identity is loaded when a `.vmeta` has it. An asset that is loaded stays as it is, under its handle, also when it moved or its `.vmeta` is gone.

## Verification

`req_core_026_*` in `crates/vibe-engine/src/editor_channel/reread_tests.rs`, with a `Game` and the loop's `Player`. Criterion 3 by inspection of `Rereads` in `crates/vibe-engine/src/editor_channel/rereads.rs`, which the loop asks for what was read without waiting.
