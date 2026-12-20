# REQ-AUDIO-015: A piece loads with all the instruments its patterns need

| Field | Value |
|---|---|
| ID | REQ-AUDIO-015 |
| Area | Audio |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #939, step 3 of proposed ADR-0118 |
| Crates | `vibe-audio`, `vibe-assets`, `vibe-engine` |

## Requirement

An `AudioSource` naming a `.vmusic` file SHALL become ready only when the piece and its instruments are usable, with the same music available from a project and its pack.

## Rationale

At `7e714a48`, `crates/vibe-engine/src/scene_assets.rs` collects the sound named by an entity. A piece can name more files. Shipping only the top-level file would leave a track silent in the built game.

## Acceptance criteria

1. A piece is TOML with a positive finite tempo in beats per minute, a positive integer number of steps per beat, instruments, named patterns, a nonempty order of pattern occurrences, a loop start identifying an occurrence and named layers of tracks. The same pattern may occur twice. Each pattern supplies the same set of one to five named tracks, each with the same positive step count within that pattern. Steps are note names, `x`, `.` or `-` as defined in REQ-AUDIO-016 and 019. Whitespace separates tokens. A standalone `|` separates bars for reading only and consumes no step. Each track names an instrument. A track belongs to at most one layer. Unassigned tracks play independently.
2. An instrument is either a description inline or a path to a `.vsound`. Inline fields, defaults, validation and seeded sound match REQ-AUDIO-009 and 011. Resolve paths from the piece's folder within the asset root. Equivalent paths share the asset under REQ-ASSET-002. Reject absolute paths and escapes. Case of the file extension does not matter.
3. Reject malformed TOML, unknown fields, wrong types, invalid timing (including zero steps per beat), unequal track lengths, unknown step tokens, duplicate layer membership, unresolved names and ambiguous or missing loop targets. Reject a sixth track at load, naming the piece, actual count and maximum. Identify the piece, reason and offending line where present. For a failed instrument include its name and path where applicable. A failed dependency fails the piece once, ends waiting and plays nothing, even on valid tracks.
4. Loading and validation run off the game and audio threads. A blocked instrument read leaves the source waiting while game frames and other sounds continue. Normal and streamed requests use the same piece. Holds retain dependencies. Apply the wait, cancellation, failure, no-output and release rules of REQ-AUDIO-005 to 007 and 011.
5. The scene asset list and pack contain the piece and its external instruments, including a file named only by the piece. Shared paths occur once. Inline instruments need no extra file. A missing dependency fails the build with its path and referring piece. A changed instrument updates the next build under REQ-ASSET-012.
6. In editor Play, reread a changed piece or referenced instrument under the same handle (REQ-ASSET-029 and REQ-AUDIO-011 criterion 7). The next play after successful reload uses the new piece and dependencies together. An active play, including later loops, retains its original score and instruments. A failed reload warns once with path and reason and keeps the last good version. Repairing a failed initial load makes the next explicit play possible.

## Verification

Planned `req_audio_015_*` tests in `vibe-audio` and `vibe-engine`.

- **1–3** — Parse a table of valid and invalid pieces, including five and six tracks, a bar separator, an empty bar-only pattern, repeated order entries, missing fields, invalid inline keys, path traversal and a malformed external file. Check diagnostics and compare inline and external samples with identical seeds.
- **4** — Extend the cases of `crates/vibe-engine/tests/vsound_assets.rs` with a gated reader, two sources and a hold. Check read counts, stop and despawn before release, missing output, failure once and eviction after the last reference.
- **5** — Extend `crates/vibe-engine/tests/scene_assets.rs` and `crates/vibe-engine/tests/scene_pack.rs`. Load an autoplay source from text and a runtime scene under REQ-AUDIO-004. Inspect entries, rebuild after a change, try a missing file and play offline from the pack alone against the loose recording.
- **6** — Extend `crates/vibe-engine/src/asset_reload/tests.rs`. Change the pattern, change a shared instrument and redirect its path separately. Compare the ongoing loop and new offline plays, handle identity and held dependencies. Break and repair each file.

## Notes

The path base and layer membership are proposed author-facing rules. Five tracks cover the lead, bass, kick, snare and hats of the ADR-0118 study. The feasibility study in REQ-AUDIO-016 criterion 6 must pass before G3 acceptance. A failure returns the proposal to G2 to lower the track cap or count tracks against the voice limit. G3 must settle remaining spelling, limits, representations and compatibility. No file version, public interface, or editor authoring (#943) is decided here.
