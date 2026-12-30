# ADR-0172: The shaders of a scene are made before it is shown

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1309 on 2026-12-23 |
| Date | 2026-12-23 |
| Serves | [REQ-SCENE-045](../requirements/scene/REQ-SCENE-045.md) criterion 4, issue #1292 |

## Context

A pass of the frame makes its shaders and pipelines when it first runs, and some of them only for
what a scene has: thin glass, fog, tile maps. The driver compiles them then, and the frame waits.
Drivers keep what they compiled on the disk, so this shows on the first run after an installation
or an update of the driver. In the demo the change from the Courtyard to the Archive then had one
frame of 926 ms, for the passes of the reflection probes, and one of 903 ms, for thin glass (RTX
graphics card, Linux, release build). The picture of the old scene covers the new one in that time
([ADR-0166](ADR-0166-scene-changes-staged-off-the-frame.md)), but the menus over it stand still.
The start of a game was the same, in a window without a picture.

wgpu has no call that makes a pipeline without waiting. Its device can be used from any thread.

## Decision

1. **The frame itself says what it needs.** Each pass that is added to the frame also adds the
   answer to one question: what would you make if you drew these resources now? The answer holds
   the same function that the pass runs when it draws and nothing was made. A part that only some
   scenes need is asked for with the test that the drawing uses. There is no second list of
   shaders to keep in step. Whether an object is in view is not part of the test, so glass and
   tiles behind the camera are foreseen.
2. **Threads make it while nobody sees the scene.** This is the time between the handover of a
   change and its first picture. As long as something is unmade, the passes do not run. Half of
   the processor's cores, at most four, make it, and the frames go on with copies and menus. A
   part that shows only after another was made, as thin glass after its pass, follows in a second
   round. The scene is shown when nothing is unmade, within the 10 s that ADR-0166 gives the
   copies. The measuring of the light starts after that. When the settings or the size of the
   window change meanwhile, what the threads still make for the old frame is thrown away.
3. **The first scene of a game goes the same way.** From the frame that makes the renderer until
   the first picture is ready no time passes, no step of a recording is taken, and the window is
   black with the menus over it. When it is ready the game lets go of all keys, so that only a new
   press counts, in the game and in a recording of it.
4. **What comes later is made in its frame, as before.** A script or a changed file may bring
   something that the scene did not have. The log names each such thing once, when a frame has
   made it: what a scene may need one day, as the glow of its sun at the edge of the picture, is
   made ahead while it is prepared, and is not named while nothing waits for it. After the first
   second in which a scene is seen it also names, once, a pass that the scene had and that is
   made again with another shader, as when fog comes on over looks without bands (REQ-RND-160)
   or a game changes its settings. A change of the window's size makes the passes again; the log
   does not repeat them.
5. **Without threads,** as in a browser, each unseen frame makes one part. Such a frame takes
   as long as its part, but the menus answer between two parts.
6. **A failure is reported as before.** If a thread ends without its part, the frame makes it and
   fails in the same way as without threads.

## Options not taken

- **Ask while the scene is read.** This would shorten the wait. But the frame of a scene is put
  together from entities that are on, and before the handover they are off (ADR-0166). It would
  need a second way to find out what a scene needs, and the two would drift apart.
- **A list of shaders in the scene file or the pack.** It has to be made by a run of the game or
  by hand, and is wrong after the next change of a pass.
- **All variants at the start.** Every game would wait for thin glass, tile maps and fog.
- **A pipeline cache on the disk of our own.** wgpu offers one for Vulkan only, the drivers have
  theirs, and neither helps the first run.

## Consequences

- An unseen scene waits for the longest shader. The demo with the driver's store of shaders
  switched off, at 1920 by 1080, release build, RTX graphics card, Linux, three runs each
  (Tower and Courtyard before: one run):

  | Change | Longest frame, before | after | Request to first picture, before | after |
  |---|---|---|---|---|
  | Courtyard to Archive | 1051 to 1074 ms | 14 to 16 ms | 2.45 to 2.47 s | 1.91 to 1.93 s |
  | Archive to Tower | 9 ms | 10 to 12 ms | 0.20 s | 0.20 to 0.22 s |
  | Archive to Courtyard | 25 ms | 28 to 30 ms | 0.52 s | 0.50 to 0.52 s |

  With the store filled, one run each: the change to the Archive had a longest frame of 60 ms
  before and 12 ms after, and took 0.5 s both times.
- The start of the game still has two long frames behind the empty picture: about 0.2 s for what
  is made with the renderer, as the maps of the sky, and 0.13 to 0.16 s for the first build of the
  scene of the rays. Before, they were 1.7 to 2.4 s and 0.8 to 1.0 s.
- A pass outside of the frame's list, and one that asks for less than it makes, is not foreseen.
  The test `req_scene_045_a_scene_makes_no_pipeline_in_its_first_ten_frames` counts what the
  frames make. The shadows of lamps by rays are such a pass: they make their pipelines in the
  first frame that needs them, seen or not, and the log does not name them.
- The passes miss frames while they wait. A pass that follows the changes of the objects from
  frame to frame reads them all anew after a gap.
- The entities of the first scene are not marked `Staged`: its sounds are heard and its own menus
  are drawn before its first picture. A menu that is used in that time is used before the first
  step of a recording, which does not have it.
- The first frame by number is the first that ran its passes. A picture is captured only of a
  frame that is seen.
