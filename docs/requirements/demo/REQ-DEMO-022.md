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

The first space teaches the lid rule through a shortfall the player can see, then gives the first view of the machine as its reward.

## Acceptance criteria

1. A closed pierced bowl casts small stars on nearby rock. Open it, descend a carved stair and reach a 6 m chasm with a marked post and a checkpoint pedestal.
2. At the pedestal the shadow ends 2 m short. Take the light, step back, settle it, close the lid and cross by starlight. A fall returns to the last pedestal.
3. Round the rock with the lid closed. The stars lose their receiving wall. Opening the lid reveals a 60 m ring, planets about 14 m and 4 m across, arms and bearings on towers about 20 m high, human-scale stairs and far rock at least 80 m away.
4. The project opens in the editor. Its scene contains the measured route, replaceable visual children and five fixed reference camera poses: awakening, stair, chasm, bridge by starlight and first sight.

## Verification

The scene PR supplies a walkthrough with normal inputs, a playable Mac build and near/far lighting measurements for the reveal.
