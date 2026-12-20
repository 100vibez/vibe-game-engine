# ADR-0142: Moving an asset and its references

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-20 |
| Serves | [REQ-EDITOR-276](../requirements/editor/REQ-EDITOR-276.md), [#932](https://github.com/100vibez/vibe-game-engine/issues/932) |
| Affected by the proposed writer rules | [REQ-EDITOR-034](../requirements/editor/REQ-EDITOR-034.md), [REQ-EDITOR-046](../requirements/editor/REQ-EDITOR-046.md), [REQ-EDITOR-051](../requirements/editor/REQ-EDITOR-051.md), [REQ-EDITOR-052](../requirements/editor/REQ-EDITOR-052.md), [REQ-EDITOR-065](../requirements/editor/REQ-EDITOR-065.md), [REQ-EDITOR-191](../requirements/editor/REQ-EDITOR-191.md), [REQ-EDITOR-192](../requirements/editor/REQ-EDITOR-192.md) |

## Context

A model can keep its GUID and still break a game. The editor indexes paths and GUIDs,
but scenes and packs name files by path. A replacement at the old name makes the mistake
harder to see. The test is which vertices, pixels, samples and entities load after reuse.

The [accepted scope](https://github.com/100vibez/vibe-game-engine/issues/932#issuecomment-7880487472)
is one registered file in one content folder. A single move can affect another model,
a closed scene, two independently edited tabs, project settings and preferences on
another volume. No single filesystem rename covers that set.

## Options considered

1. **Resolve everything by GUID.** This would make later moves cheaper. It requires a
   migration of existing path readers, packs and external model links. It still leaves
   recovery copies and editor preferences to update. [REQ-ASSET-014](../requirements/assets/REQ-ASSET-014.md)
   is a proposal.
2. **Rename first and fix references as they are found.** This takes little scratch space.
   A late unreadable sheet or an out-of-space error leaves a mixed project. An inverse
   rename cannot reconstruct overwritten text or independent edits.
3. **Plan the complete change, stage replacements and keep originals until commit.**
   This costs a project scan and temporary storage. It lets us refuse a conflict before
   writing and recover the exact previous bytes after an ordinary write failure.

## Decision proposed for review

Choose option 3. Add one synchronous public operation to `vibe_editor::session::EditorSession`,
`move_asset(&mut self, source: &Path, destination: &Path) -> Result<MoveOutcome, AssetMoveError>`.
Both paths identify files relative to the single content folder. The destination includes
the leaf name. A rename changes that name, a move changes its parent, and either may
change both. An identical validated path succeeds without writes. A spelling-only
collision is refused. No public prepare token, path redirects or history entry.

Return `Unchanged`, `Moved` or `MovedWithCleanupPending` with the retained paths in
the last case. The last two mean the move committed. Never retry a committed move
to remove scratch files. Expose an error with a reason, affected paths and, for
failed recovery, each unresolved path paired with its recoverable copy if any.
Distinguish refusal, write failure with
successful rollback and incomplete recovery. Keep the planner and writer private to
the editor. Reuse the existing asset and scene readers in their dependency direction.
No change to the runtime lookup contract, scene schema or public asset formats.

### Writer lifetime and retry

Keep stable lock files under `.vibe/Saved` and beside user preferences. Establish
them at project activation and editor initialization respectively, never during
move preflight. File existence says nothing about ownership. Take exclusive OS
locks on open handles plus an in-process guard **per operation**. Acquire only the
stores involved, user before project, without waiting or upgrading a held lock.
The move takes both before reading and releases them on refusal, return from
rollback or completion of the cleanup attempt. An unresolved receipt blocks
new writes even after
the handles close. Process death releases the locks. Never delete a lock file to
break contention.

All cooperating writers check pending recovery under the same locks. Store a move
generation separately from the lock file and advance it with the other replacements.
Remember it at project load. Reject an older generation before writing or publishing
a queued result. Compare preferences against the last observed bytes as well. A
busy writer can retry after the current operation finishes. A stale editor must
preserve its edits, export wanted work to a separate safe location and reopen the
project before retrying. Never reapply old paths automatically. For incomplete
recovery show the recorded locations, keep both versions and retry recovery on
reopen after the user has safeguarded and resolved the conflicting files.

* Save keeps the worker and half-second status rule of [REQ-EDITOR-191](../requirements/editor/REQ-EDITOR-191.md).
  Acquire all required guards in order in the worker before writing. Return them
  with the result and retain them through completion, including
  removal of the autosave. Nested writes reuse the operation's guards. A busy or stale save fails
  without replacement, keeps the dirty mark and reports the affected file and remedy.
* Autosave takes the project guard for the round. Recovery and discard take it
  separately when handling a copy. Report blocked copies individually.
  Leave the round due on contention. After a successful move, resolve the new paths
  before running an overdue round. A stale session must reopen first.
* A preferences write takes the user guard. If busy, keep the pending change visible
  and report failure. Retry explicitly after release. Reload changed preferences
  before reapplying a choice. Never flush a stale recent list on exit.

These are proposed coordination rules. Before implementation return to G2 for
the extra Save failure reasons and safeguarding stale edits before reopening
(191, 034), autosave retry and recovery timing (046,
051, 052), immediate preference writes (052, 065) and any new project-open
failure or recovery interaction (192). Preserve existing behavior until reconciled.
This record changes none of those requirements.

### Read-only plan

Check queued requests as well as running jobs for Save, Open Project, Play, import,
Build and Run Build. Block their admission and autosave publication through commit
or rollback. Background compilation alone may continue. Keep a session revision and
invalidate queued path-dependent results after success. No changes to the clipboard,
either history stack in any tab or `live_edits.kept`. Refuse if replaying any of them,
including a copied descendant, could bring back an old path. An opaque record that
cannot be ruled out is unsafe. Explain how to save wanted edits and reopen.

1. Capture the source and sidecar identities and bytes at entry. Require the registered
   GUID and type to agree with the parsed sidecar. Never repair it during discovery.
   `AssetRegistry::scan_directory` can create missing metadata. Use a read-only walk
   instead. Preserve import settings and GUID, rewrite the sidecar source path with
   content-relative slashes and invalidate derived import data affected by the move.
2. Resolve existing parents and aliases before testing containment. Reject escapes,
   ambiguous links, cycles, unsupported file kinds and destinations under hidden
   build-excluded folders. Apply the requirement's naming rules to every new component.
   Check exact extension, host restrictions and all siblings, including planned names,
   metadata and autosaves. Compare canonical decompositions before and after full
   default Unicode case folding. Preserve original spelling for output. Propose
   `icu_normalizer` and `icu_casemap` with matching Unicode data in the editor for this
   comparison. Lowercasing alone misses collisions such as `Straße` and `STRASSE`.
3. Index incoming edges by resolved file across the entire project. Include unused
   sheets, closed scenes, recovery copies and unregistered referrers. Parse declared
   file fields, never search and replace arbitrary strings. An unreadable potential
   referrer or uncertain target blocks the move and names its path. Compare the
   inventory, parent identities, source and sidecar and every input again before
   staging. Detect same-size edits as well as additions, removals and replacements.
4. Compute final paths, bytes, registry and session changes in memory. Reparse planned
   documents against the proposed tree and verify each resolved edge, including
   unrelated values and absence of duplicate GUIDs. Refuse all known conflicts here,
   including occupied recovery names and sidecars. Do not create destination folders
   for the primary file. Track any missing companion subdirectories for rollback.

### What follows the move

| Data | Rule |
|---|---|
| Model companions | Resolve percent-escaped external buffer and image URIs relative to the containing model. Leave inline data alone. Move each exclusive file once, preserving its relative subtree under the new parent. A rename in place need not rename its companions. Keep shared files where they are. Recompute relative URIs from every affected model's final directory and escape each component. A shared image moved directly updates all owners. |
| Ownership | Count distinct owners, including non-model users of images. A registered moving image keeps its own sidecar and GUID. An unregistered buffer acquires neither. Do not infer ownership from the [listing filter](../requirements/editor/REQ-EDITOR-130.md). Refuse unsupported URI or container rewrites if any target would change. |
| Scene documents | Visit nested scenes, overrides, described game asset fields, inline textures, sprites, skyboxes and audio sources. Use each reader's path base. Keep [model paths](../requirements/scene/REQ-SCENE-011.md) project-relative with forward slashes. Preserve ordinary text equal to the old path. Exclude game code. Do not infer new registered types from proposed features. |
| Tabs and recovery | Transform the saved version, each live tab and each autosave independently. Keep dirty flags, tab identities, selection and order. Redirect future saves. Move the scene's hidden `.Name.vscene.autosave` to the corresponding new name. Discard must expose the rewritten saved version. |
| Project and user state | Resolve relative `startup.default_scene` and `startup.editor_startup_map` from the content folder. Update both independently. Restore remembered tabs before the default scene. The stored editor startup map does not select the scene. Update `open_scenes.json`, its in-memory mirror, recent files in preferences and `selected_asset_path`. Never redirect these to a replacement at the old path. |
| Scene views | Rekey open and closed scenes by project-relative path in `scene_views.json`. Compare a stale destination against the source's effective mode, using its saved key first, legacy `metadata.editor_view` of `2d` next and otherwise 3D. Coalesce equal modes, remove the old key and refuse a conflict naming both modes and paths. |
| Registry | Build a replacement registry from validated entries, removing old path mappings before inserting new ones. Stage its binary cache with the documents. Preserve the previous cache or its absence for rollback. Verify restart both with this cache and after a fresh scan. |

For a hand-written `.vsheet`, use the same `toml` 1 parser as `vibe-assets` through a
direct editor dependency. The public sheet reader gives the picture name but drops
the span. Check the full sheet with that reader, then locate the unique TOML `picture`
value as a spanned string. Check that the selected bytes are exactly one string token,
without trailing comments or whitespace, by parsing the isolated assignment and
checking the returned value span against its full length. Replace only that token
with a TOML-escaped path and parse again. Require identical
bytes outside the span and identical remaining values. For example, move the target of
`picture = "Content/a.png" # keep this note` in a valid sheet with a rectangle.
Keep the comment and a preceding comment exactly. Quoted keys, escaped paths and
multiline strings follow the same rule when the token is provable. A valid scalar
contains no TOML comments inside its token. A `#` inside the string is data.
Never fall back to serializing the whole sheet.

[The handoff in #1135](https://github.com/100vibez/vibe-game-engine/pull/1135)
asks for a real sheet whose comments cannot safely survive the rewrite. Static
inspection at `b651d4ce` found no such valid fixture. The four tracked sheets in
`examples/platformer` and `examples/sprite-game` each have one quoted picture
path with comments outside it. In `crates/vibe-assets/src/sheet/file.rs`,
`SheetFile` reads one spanned string. Duplicate keys fail parsing before a rewrite.
These examples cannot rule out a parser or span error on other inputs.

To exercise both safeguards independently of parser behavior, propose two private
fault tests. Give the planner the same valid sheet and inject a
candidate span that swallows the trailing comment. The isolated token check must
refuse before staging and name the sheet. Independently inject a changed comment
outside a correct span and require the byte check to refuse. These tests leave the
public refusal fixture in `req_editor_276_refuse` outstanding. Before implementation,
either identify a valid reproducer through the public operation or obtain maintainer
acceptance at G2 to replace this verification case with the two private checks and
the public successful rewrite. Keep the comment-preservation criterion in either case.

### Publication and recovery

1. After preflight, create a private transaction directory with a fresh identifier.
   Record a versioned recovery manifest under the project saved directory, with a
   locator in user state for preferences recovery before any project opens. For each
   path record its validated base, old identity or absence, original and staged copy
   locations, intended contents and progress. Keep copies beside their targets on
   each volume. Protect them from discovery by importers and builds. Flush the plan
   and staged bytes before changing live files. Failure here only needs scratch cleanup.
2. Recheck inputs and vacant names under the locks. For each old file being removed
   or replaced, move it into a unique private backup slot on its volume and verify its
   identity and bytes again. Install staged regular files by exclusive creation, for
   example by linking a complete adjacent staged file to an absent name. Never use a
   replacing rename into a public name. Preserve permissions. Record intent before
   each change and completion after it. Install moved assets and metadata before
   referrers, then project, editor state and cache. Keep observers out until publication.
3. Verify installed identities, bytes and references. Persist a commit marker before
   swapping in the prepared in-memory state without fallible I/O. Refresh affected
   lookups and invalidate stale decoded assets, including those keyed by old paths.
   Keep the locks through publication. A cleanup failure after commit leaves a
   committed receipt and returns `MovedWithCleanupPending`. Never replay it as a new move.
4. On failure before commit, report the failing path. Walk the plan backward, removing
   only verified installations of this transaction, restoring originals exclusively
   and removing only empty directories created by this move. Preserve external edits.
   Keep previous live state throughout. If any step cannot be verified, keep the
   recovery data, report every unresolved path and copy location and block further
   writes until reconciled. A new occupant is never overwritten, even during rollback.
5. On restart check pending receipts before loading preferences, scanning the registry
   or reopening scenes. Acquire the same locks. Use the marker and actual file identities
   to distinguish an interrupted step from one already completed. Roll back uncommitted
   work and finish cleanup for verified commits. Repeating recovery must be harmless.
   Treat project files as untrusted. Never execute arbitrary paths in a receipt. Require
   a matching user-owned record that binds the project root and exact permitted paths.
   Never let a project choose the preferences path. Revalidate roots and all identities
   and stop for manual recovery on an unknown version, missing proof or conflicting bytes.

### Dependencies

At `b651d4ce` the editor has no direct dependency on these packages. The proposal
adds three direct external dependencies and changes `Cargo.lock`. Dependencies
between workspace crates keep their present direction.

| Direct editor dependency | Static check | Consequence |
|---|---|---|
| `toml` 1.2.3 | Already locked with the assets reader, Rust 1.85, MIT or Apache-2.0. | Keep one version for both parses. A parser upgrade must retest spans. |
| `icu_normalizer` 2.4.0 | Already locked with compiled normalization data, Rust 1.88, Unicode-3.0. | Use canonical decomposition on both sides of folding. |
| [`icu_casemap` 2.4.0](https://docs.rs/crate/icu_casemap/2.4.0/source/Cargo.toml) | New. Its default compiled data adds [`icu_casemap_data` 2.4.0](https://docs.rs/crate/icu_casemap_data/2.4.0/source/Cargo.toml). Both declare Rust 1.88 and Unicode-3.0. | Use full locale-independent folding. The editor ships extra tables and a Unicode update can change collisions. Upgrade and retest the two ICU components together. |

The cached archives for `toml` 1.2.3+spec-1.1.0, `icu_normalizer` and
`icu_normalizer_data` 2.4.0 match their `Cargo.lock` checksums. The two case
mapping packages are absent from this lock and local cache. Their declarations
above come from the linked published manifests and remain unverified offline.
These licences appear in `deny.toml`. The available Rust 1.100.1 exceeds the declared
minimums. No exception or git source is proposed. This manifest review cannot
establish the resolved dependency tree or added binary size. Coordinate the shared
lockfile change separately, compare the editor size and run the project's audit
and licence gates on the resolved versions before shipping.

## Consequences and checks

The session can stall while scanning or copying large projects. Originals and staged
files can temporarily occupy several volumes. Filesystems without a safe exclusive
installation primitive must fail safely. Cooperating editor operations see one outcome.
External readers can observe intermediate names. Advisory locks cannot prevent a
noncooperating process from racing a filesystem call. A detected race enters recovery.
This design does not promise atomic visibility across volumes, durability against
arbitrary power loss or recovery of unsaved memory after process death.

### Test boundary

The `editor` integration target links the ordinary library. It cannot reach private
`cfg(test)` helpers. Propose this amendment to the [verification plan](../requirements/editor/REQ-EDITOR-276.md#verification)
at G2 before implementation. Keep the behavioral criteria intact.

* Keep public session tests in `tests/assets/operations.rs`. Cover criteria 3 and 5
  as well as 6–8 in `req_editor_276_refuse`, both legacy defaults, normalization
  collisions and an unreadable sheet. Exercise valid comment-preserving edits
  through the public operation. Compare loaded data after reuse in editor, Play
  and a relocated build.
* Move `req_editor_276_recover` into a library unit module under `src/session/`.
  Have the public method call a private operation taking a writer. Run that same
  operation on real disposable files with a test-only writer forwarding all calls
  except a selected failure. Fail the first referrer publication, then separately
  also fail restoration. Compare bytes, registry, tabs and returned recovery paths.
  Inject lost cleanup after commit and check the successful outcome and retained
  receipt. Test the two unsafe sheet candidates privately at the planner boundary.
  No public failure switch, environment variable or new feature is needed.
* Use restart fixtures on both sides of each recorded transition and the commit
  marker. Cover repeated recovery, competing writers, stale saves, missing receipts
  and an unrelated occupant. Keep public restart and no-overwrite checks separate
  from private interruption injection. Run both the library and integration targets.

Design acceptance precedes implementation. Before coding, check and link the five
deferred work items under #932. The Assets pane controls, New folder, Duplicate,
system trash and Undo/Redo of file operations remain separate.
