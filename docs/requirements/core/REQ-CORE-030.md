# REQ-CORE-030: On Windows with DirectX 12 a game in the editor's Viewport draws into resources that it shares with the editor's GPU, and into frames through a file otherwise

| Field | Value |
|---|---|
| ID | REQ-CORE-030 |
| Area | Core |
| Priority | High |
| Status | Accepted |
| Source | Issue #861; ADR-0076, step 4, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/861#issuecomment-7897066130) |
| Crates | `vibe-engine` |

## Requirement

A game that the editor plays in its Viewport (REQ-CORE-019) SHALL, on Windows, when it and the editor both draw with DirectX 12 on the same adapter and the editor offers shared resources, draw each frame into a resource that the editor opens by a shared NT handle, without a copy, and say that a frame is ready only after its GPU has finished it. It SHALL never draw into, or free, such a resource while the editor shows it or may still read it. It SHALL make its frames through a file (ADR-0103) in every other case, including every other backend, and for the rest of that Play once a shared set failed or was refused. No handle that it shares SHALL stay open after the transfer of a set is cut off, or after the set is refused or replaced.

## Rationale

ADR-0076 decided that on Windows the frames are resources of DirectX 12 that both processes share, by NT handles (`CreateSharedHandle`, `OpenSharedHandle`, a heap with `D3D12_HEAP_FLAG_SHARED`), behind the interface of step 2. Frames through a file are the fallback. On the M5, sharing took the editor's `show` of a frame from 1.71 to 4.51 ms through a file to 0.05 to 0.15 ms (medians, at the three rates of ADR-0137). Nothing has been measured on Windows.

`wgpu` 31 wraps such a resource with `wgpu_hal::dx12::Device::texture_from_raw`. The exporting side is code of DirectX 12 outside `wgpu`. A shared resource opens only on the adapter that made it, named by its LUID. An NT handle is a number that means something only in the process that holds it, so it must be duplicated into the editor's process.

## Acceptance criteria

1. **When resources are shared.** The game draws into shared resources only when all of the following hold:
   - the editor offered them before the first size (`Stores`), with the LUID of its adapter;
   - the game draws with DirectX 12;
   - its adapter's LUID equals the one that the editor named.

   Otherwise its frames go through a file. A game or an editor on Vulkan or any other backend on Windows uses a file. Sharing between other backends on Windows is not part of this requirement.
2. **A set.** A shared set has five slots, as on macOS (ADR-0137, "The ring"), of `FRAME_FORMAT` and the size that the editor said. Their handles are valid in the editor's process before the game names the set in `Frames`. A frame drawn by the game's process arrives in the editor's texture with the same pixels, on every slot.
3. **Synchronising.** The game says `Frame` only after its GPU finished the frame. It never draws into a slot that it handed over and the editor did not return (`Taken`). A frame that the editor shows in place (`Shown`) counts as shown, and the game has at most three frames that are not yet shown (REQ-CORE-019, criterion 5).
4. **A new size.** The same rules as REQ-CORE-029, criterion 4, apply with resources in place of textures:
   - no early reuse or freeing of the set before;
   - release once the editor has returned or closed each slot, even after late replies;
   - a late `Shown` makes the frame shown but keeps its slot the editor's until `Taken`, or until the editor closes it once its GPU no longer reads it; a late `Taken` frees only its slot.
5. **The view of a frame.** Each `Frame` carries the `CameraView` of the camera that drew it, and the drawn world matrices of the watched entities and their parents (`FrameView`, REQ-CORE-027), with shared resources and through a file alike, and stays paired with its frame across a new size and a fallback.
6. **The key and the process.** The handles reach only the editor that started the game. The editor opens them only for a set announced with the key of the channel. No handle is given a name that another process could open. Two cases are refused separately:
   - a sender with another key;
   - another process that has the right key.

   In both, nothing is opened, and the editor sends nothing back that names or carries a resource.
7. **The fallback.** The game makes its frames through a file in each of these cases:
   - the editor offers only a file, or names no LUID;
   - the editor names another adapter;
   - the game draws with another backend;
   - a resource or its handle cannot be made or passed;
   - the editor refused the set (`Refused`).

   A `Refused` of a shared set that is no longer the last one counts as a refusal too. After any of these, every later set of that Play goes through a file, after any number of new sizes, and the Viewport keeps receiving frames. The log has one line that names the reason.
8. **Cleanup.** At each end, no resource or handle of a set stays open after any of the following:
   - the passing of its handles fails or is cut off partway;
   - the handles were passed but the set was never named;
   - the set was refused;
   - the set was replaced and its slots returned;
   - the editor closed the channel, or the game ended.

   The editor keeps running through each case.
9. **Nothing else changes.** Frames through a file, the frames of macOS (REQ-CORE-020) and those of Linux (REQ-CORE-029) are unchanged.

## Verification

The tests are planned in `crates/vibe-engine/src/editor_channel/` and run only on Windows, with a second process of the test program as the game. Each test says in its output whether it ran the shared path or the fallback only.

| Criterion | Test |
|---|---|
| 1 | Offers with and without a LUID, with the same and another LUID, and a game on Vulkan |
| 2, 3 | Each slot holds a known colour per frame, compared pixel by pixel in the editor's texture |
| 4 | A new size while three frames are queued, one is shown and the editor's GPU still reads another. Nothing of the set before is reused or freed early. All are freed after late replies. A delayed `Shown` before its `Taken` keeps the slot until the `Taken`. |
| 5 | The view that comes with each frame across a new size and a fallback |
| 6 | Another key; another process with the right key. Each is checked for what was opened and what was sent back. |
| 7 | Each case, including a refused set followed by two new sizes, and a `Refused` of a set already replaced |
| 8, game ended | The game's process is ended while handles are passed, and again after they are passed and before `Frames`. The test checks that the process has ended. The handle count of the surviving editor (`GetProcessHandleCount`) is taken before Play and after each case. |
| 8, game alive | A failure to pass handles is injected while the game lives. While the frames then come through a file, the handle counts of both processes are taken. The game's are compared with its count before the failed set, and the editor's with its count before Play. |
| 9 | The existing tests of REQ-CORE-019, REQ-CORE-020 and REQ-CORE-029 |

**Physical tests, pending.** No machine of this project has run them. They need a Windows machine with a DirectX 12 GPU. The timing of REQ-CORE-029 is taken there too, with frames through a file on the same machine as the baseline. Until these runs exist, this requirement cannot pass beyond `Implemented`.

## Notes

The editor's side is REQ-EDITOR-291. Linux is REQ-CORE-029. The handling of a superseded `Refused`, issue #1008 and the five slots against ADR-0076's three are as REQ-CORE-029 says.

Left to G3, in the decision record of step 4:

- **Handles.** Which process duplicates the handles (`DuplicateHandle`), and with which access rights.
- **Synchronising.** How the GPU work of the two processes is ordered beyond waiting for the GPU, for example with a shared fence.
- **The channel.** Its messages and their version.
- **The `unsafe` code.**

The crate `windows` is in `Cargo.lock` through `wgpu-hal`. Making it a dependency of `vibe-engine` is an issue of its own.
