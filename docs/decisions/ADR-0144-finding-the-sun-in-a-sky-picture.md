# ADR-0144: Finding the sun in a sky picture

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1195) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-EDITOR-287](../requirements/editor/REQ-EDITOR-287.md), issue #675 |

## Context

The author of a level can aim a directional light and turn an HDR sky
independently. To line them up the editor needs a direction in the picture
before rotation and before the clipping of REQ-RND-049. A rotation about
the vertical axis can match the bearing but cannot change the elevation.
The Courtyard deliberately uses a higher light for shorter shadows.

## Options considered

1. **Find a bright disc in the picture.** Existing scenes work immediately.
   A reflection can look like a second sun and clouds can hide the real one.
   Taking only the brightest texel would silently choose between two suns
   and would favour one side of a disc.
2. **Have the author name a direction in the Skybox.** This handles unusual
   pictures and intentional offsets. It requires a scene field, defaults,
   authoring controls and a policy for a stale direction after a picture swap.
3. **Find the direction and allow an override.** An explicit direction would
   win, even for an ambiguous picture. This carries both costs and can hide
   a stale override behind a plausible result.

## Decision

Choose automatic detection alone. Add a public enum `PictureSun` with
variants `Missing`, `Ambiguous` and `Direction(Vec3)`, exported at the root
of `vibe-renderer`. Its CPU query is
`pub fn find(width: u32, rgb: &[f32]) -> Self`. Keeping it beside the
private `picture_light` module lets it share the renderer’s luminance and
cutoff calculation. Keeping it private to the editor would duplicate them.
The unit vector points **towards** the sun in the unturned picture. Use
the same linear RGB luminance, treatment of invalid channels and upper
hemisphere median as `sky/maps/picture_light.rs`. Do not change the
renderer’s light measurement or require a graphics device.

- Resolve the path with `AssetRoot::new(session.asset_folder()).file_of`
  as for the Viewport, read it with the file `AssetReader` and decode with
  `HdrLoader::load_from_bytes`. Both HDR and EXR are sky kinds. Use the
  original pixels for every illuminance. A read or decode failure disables
  both actions as a picture error. Treat a clipped eight-bit picture as
  missing a usable HDR sun. Require complete RGB rows at least 256 pixels
  wide and 128 high for detection. Smaller or malformed inputs give
  `Missing`. Below this size the sun can fall between coarse samples.
- Search the whole sphere, including below the horizon. If the peak does
  not exceed 64 times the upper median, there is no candidate. Keep texels
  strictly above that limit and at least half the peak. The second cut
  excludes a much dimmer halo. Break peak ties in row order, then column order.
- Use pixel centres. Column fraction u gives bearing 360° × (u − 0.5)
  from −Z towards +X. Row fraction v from the top gives elevation
  90° − 180° × v. If any retained centre lies farther from the peak
  centre than the larger of one degree and one texel diagonal, report
  ambiguity. Use the equatorial diagonal hypot(360° / width, 180° / height).
  This admits adjacent samples of a small disc even at 256 × 128 and
  rejects separated bright patches.
  A 256-wide picture samples every 1.4°, so check the 0.5° accuracy of
  criterion 2 on resolved discs in fixtures at least 1024 pixels wide.
- Normalize the sum of retained unit vectors weighted by luminance times
  the cosine of elevation (texel area up to a common factor). This keeps
  one disc together across the seam and at a pole. Use double precision
  for the sum. A picture with no samples gives no direction.

The editor shares the result between the Sky and Sun sections of Environment
and the corresponding Inspector sections. Decode and search off the UI
thread. Keep only the result for the current picture, keyed by resolved
path, byte length and modification time. Discard stale work. While
waiting show “Reading sky picture…” and disable both actions. A scene or
selection change must never apply a queued edit to a
different target. Choose the active sky and sun as in ADR-0127. In the Inspector of
another Skybox or DirectionalLight name the entity in use and disable the actions.

Use `EditorSession::set_values_of_entities` with one ID, no drag and
the action name for the undo step. Undo, Redo and Viewport Play see
the same field change. Set Sun from Sky subtracts
sky rotation from the detected bearing, reverses the direction to get light
travel and removes the world rotation of the light entity. Turn Sky to Sun
writes the wrapped difference of detected bearing and the bearing the light
comes from (negate its world direction). Report
picture elevation minus light elevation in degrees, including on a no-op.
Use the independent horizon, pole and no-op rules of REQ-EDITOR-287.

## Check on the demo picture

A CPU calculation on 21 December 2026 read the original 2048 × 1024
`qwantani_late_afternoon_puresky_2k.hdr` (CC0, SHA-256 prefix
`d1c4d610811b7b94` in `scripts/fetch_demo_content.json`). Decoding the
RGBE scanlines and applying the rule above gave an upper median of
0.27287 and peak of 137725.95. Five texels passed both cuts. The farthest
was 0.176° from the peak, inside the 1° radius. Their weighted direction
was 36.124° right of centre and 19.074° above the horizon. That puts
the sun at 216.954° in the Courtyard at rotation 179.17°, within the
planned tolerances. This arithmetic checks the proposed rule on one
picture. The editor actions and other skies need separate tests.

## Consequences

There is no scene migration, new dependency, shader change or persistent
link. Switching pictures cannot leave an authored direction behind. The
editor pays for a second CPU decode and scan when the picture changes.
At 8192 × 4096 the decoded RGB alone is 384 MiB. Luminances add 128 MiB
and the median needs another 64 MiB of scratch. Serialize searches.
Reusing the engine’s private `Content::Sky` would avoid decoding again but
would couple the editor to the lifetime and availability of a live renderer.
The first answer can take a frame or more. A change that preserves the file revision
can require reopening the picture.

The rule identifies a bright region without knowing its physical cause. A
dim second disc below half the peak can be missed. Nearby highlights can
merge and a broad bright cloud can disable the actions. Authors must still
use the ordinary direction and rotation fields in these cases. A later
named override would require a format change and take precedence under
criterion 2. No action changes a sky without a picture or the starting
scene of issue #1031.
