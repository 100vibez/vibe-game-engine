# REQ-DEMO-022: The first minute leads from darkness to the planetarium

| Field | Value |
|---|---|
| ID | REQ-DEMO-022 |
| Area | Demo |
| Priority | High |
| Status | Proposed |
| Source | Issue #1272, tracker #1270 |
| Crates | `hold-the-sun` |

## Requirement

A player SHALL be able to play the measured first space of Hold the Sun from waking in darkness to revealing the stopped planetarium.

## Rationale

The first space teaches the lid rule with a pedestal that puts the shadow within reach of the far bank, then gives the first view of the machine as its reward.

## Acceptance criteria

1. A closed pierced bowl casts small stars on nearby rock. Open it, descend a carved stair and reach a 6 m chasm with a marked post and a checkpoint pedestal.
2. The resting lamp stands 1.6 m from the far top edge of the post. Its shadow lands on the far bank. Set the bowl down, close, take it and cross. A player can also close the carried bowl and cross without setting it down.
3. Round the rock with the lid closed. The stars lose their receiving wall. Opening the bowl in the hand reveals a 60 m ring, planets about 14 m and 4 m across, arms and bearings on towers about 20 m high, human-scale stairs and far rock at least 80 m away.
4. The project opens in the editor. Its scene contains the measured route, replaceable visual children and five fixed reference camera poses: awakening, stair, chasm, bridge by starlight and first sight.

5. A short shadow has a dim, open end. When it reaches the far bank its outline closes and a brief bright stroke travels onto the landing. The open outline is thin and trembles slightly. Closing draws it firm in one stroke.
6. At a short end or exposed side, walking stops on safe footing. Both bank seams admit oblique crossings. Opening the carried bowl on the path leaves the occupied patch. Walking off it causes a fall and returns the player to the near checkpoint within one second. A bowl left open on the pedestal cannot wake the machine.
7. One quiet glyph appears by the part within reach: F by the clasp, then E by the grip. Looking away hides it. Each glyph retires on first use of that action.

## Verification

The scene PR supplies a walkthrough with normal inputs, a playable Mac build and near/far lighting measurements for the reveal.
