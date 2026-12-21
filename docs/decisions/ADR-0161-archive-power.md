# ADR-0161: Powering the Archive from a lever

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1219) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-DEMO-014](../requirements/demo/REQ-DEMO-014.md), [REQ-DEMO-015](../requirements/demo/REQ-DEMO-015.md), [REQ-DEMO-016](../requirements/demo/REQ-DEMO-016.md), issue #911 |

## Context

The Archive has a gate with two pressure plates and a second door that needs
power. One use of a lever starts that door and a sequence of lights. The
author needs to set each delay and inspect each lamp's light in the editor.
The game needs to know where and when each switch or light changed for
the sound cues.

## Options considered

1. A list of lamps and doors on the lever shows every connection together.
   It would need a list field in the editor's game component descriptions.
2. Each powered piece names one lever. The editor already knows entity
   fields. Finding all the consumers of a lever then requires a query.
3. Replacing the lights when power arrives avoids keeping them in memory.
   It loses their handles and requires reconstructing the glowing children
   and light settings at run time.

## Decision

Use the second option, as [agreed for #911](https://github.com/100vibez/vibe-game-engine/issues/911#issuecomment-7897068969).
Expose three game components from `vibe_demo`. A `Lever` starts off.
`PoweredLight` names its lever by `EntityRef` and gives a delay in seconds.
`PoweredDoor` adds a lever reference to an existing door without changing
the data of doors that use only plates. When both controls exist, require
power and every plate. Store the switch state, elapsed steps and lit state
only during play.

Keep the fixture outside the light branch. Start the branch inactive at
startup and on scene entry, before the first picture, using
[ADR-0157](ADR-0157-runtime-activation.md). Advance the timers before
processing Use so that the switch step is step zero. Request activation
when the delay elapses. The first lit picture follows at the next frame
boundary. The public events `LeverUsed` and `LampLit` carry the entity and
its world position in the fixed step of each change.

## Consequences

The author edits the lamp and its delay together and can reuse the same
light across a switch without an extra copy. The unlit branch still costs
memory. A consumer has one power supply. Supporting multiple switches for
one consumer would require another rule and a way to edit it. The game
checks connections and timing with the authored level and recorded input.
