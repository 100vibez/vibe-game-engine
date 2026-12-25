# ADR-0167: Scroll reports carry their unit and phase; momentum is told apart by a gap

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1234 on 2026-12-21 |
| Date | 2026-12-21 |
| Serves | Issue #909, [REQ-DEMO-004](../requirements/demo/REQ-DEMO-004.md) criterion 2; changes `WindowReport::Scrolled` and its form in a recording of input (REQ-INPUT-014) |

## Context

Scrolling down pauses a level of the demo. A touchpad on macOS keeps scrolling by itself for a
while after the fingers leave it (momentum). A player who pauses with a swipe and resumes at once
would be paused again by the momentum of that swipe.

`WindowReport::Scrolled` had only `x` and `y`. The window library tells a wheel that counts in
lines (`LineDelta`) from a touchpad or precise wheel that counts in pixels (`PixelDelta`), and
gives the phase of a gesture (`Started`, `Moved`, `Ended`); the window loop dropped both. The
library gives momentum as `Moved` after the `Ended` of the gesture, with no mark of its own.

## Decision

1. `WindowReport::Scrolled` gains `unit: ScrollUnit` (`Lines` or `Pixels`) and
   `phase: TouchPhase`, filled from the window library in `vibe-core`'s window loop and from the
   interface library when the editor plays a game in its Viewport. A wheel gives `Moved`.
2. A recording of input writes both (`"unit":"Lines"`, `"phase":"Moved"`). A recording made
   before this change, with a scroll in it, no longer reads; none in the repository has one.
3. Momentum is told apart by time, without a new dependency or code that calls the system
   directly: it streams without a gap, so after a change of mode, such as Resume or the pause
   that a scroll opened, the demo ignores every scroll until none has come for 120 ms. After
   the gap a wheel counts at once, and a touchpad from the `Started` of its next gesture.
4. In a menu one line moves the focus one item: a notch of a wheel, or 20 pixels of a
   touchpad. A fast wheel moves one item a frame until its lines are used.

## Options not taken

- **Ask the system for the momentum phase** with a monitor of the system's own events, as the
  interface library does. It needs new direct dependencies and calls without the checks of the
  language. Not taken by the maintainer's decision on issue #909.
- **Keep the report as it was and only time the stream.** A wheel and a touchpad then look the
  same, and a new gesture cannot be told from the rest of the old one.

## Consequences

- Every place that makes or matches a `Scrolled` names its unit and phase, or ignores them with
  `..`.
- A gesture that the player begins while the momentum still flows is ignored until the scrolling
  stops. That is the accepted cost of not asking the system.
- `Mouse::scroll` still adds up `x` and `y` of a frame whatever their unit.
