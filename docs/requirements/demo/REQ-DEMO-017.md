# REQ-DEMO-017: The demo thanks the player and credits its content before returning to Menu

| Field | Value |
|---|---|
| ID | REQ-DEMO-017 |
| Area | Demo |
| Priority | High |
| Status | Implemented |
| Source | Issue #913, the check of milestone M3 in #558, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/913#issuecomment-7897065568) |
| Crates | `vibe-demo` |

## Requirement

The demo SHALL end the Tower in a scene that thanks the player, shows the authors of the content and lets the player return to the main menu.

## Rationale

The last switch proves that the player finished the climb. A request to change scenes alone cannot show that the player reached the ending or that the people who made the content are credited.

## Acceptance criteria

1. The last switch hands over once to `demo/project/Content/Scenes/End.vscene`, made and saved in the editor. When the editor opens the saved scene again, it is the same scene. The first complete view shows thanks, credits and a way back to Menu in the engine's text. The Tower no longer runs. Input held from the switch cannot dismiss the ending.
2. Every item of `scripts/fetch_demo_content.json` appears once, in manifest order, with its name, complete author string, any notice, source and licence. These are the entries used for `demo/project/CREDITS.md`. A contributor to two items remains credited on both. No separately maintained list is needed. The same credits appear without fetched files and in a standalone build without the repository.
3. At 1280 × 720 and 1920 × 1080 the player can read every entry without clipping, overlap or missing glyphs, using only the keyboard or only the mouse. The credits never advance or close without player input. The player can revisit earlier entries. The return action remains accessible throughout.
4. A fresh activation of Main menu by either input method returns to Menu exactly once. Menu can start a fresh Courtyard. No input used on End activates Start or Quit. Both changes involving End follow the demo's agreed loading and failure behaviour.

## Verification

- **1, 3–4.** Plan `req_demo_017_ending` in `demo/game/tests/ending.rs`. Check the real last switch and completed handover, held and repeated input, navigation to the last entry and back, and return by each method. Hold and fail a destination read on each route. Inspect both sizes in the running game, including long names and the last notice. Record the editor save and reopen and the build revision.
- **2.** Run `python3 scripts/fetch_demo_content.py --check-credits`. In `req_demo_017_credits` compare the ordered text presented by the game to the manifest independently of the generator, allowing layout line breaks. Use a changed fixture with repeated authors, a joint credit and a notice. A stale, missing or duplicated entry must fail. Repeat the real list check in both runs of [REQ-DEMO-018](REQ-DEMO-018.md) criteria 4 and 5.

## Notes

At `4f6e0145`, `credits_text` in the fetch script includes the optional notice with the author. The project has Courtyard and Room. End depends on the Tower handover in [REQ-DEMO-011](REQ-DEMO-011.md) (#912). Menu controls and transitions belong to #909 ([REQ-DEMO-004](REQ-DEMO-004.md) and [005](REQ-DEMO-005.md)), audio to #910 (REQ-DEMO-006 to 008). REQ-DEMO-004 through REQ-DEMO-008 remain Proposed. Build the end scene after #909 through #912 and #1185. This requirement chooses neither a loading policy nor a soundtrack.
