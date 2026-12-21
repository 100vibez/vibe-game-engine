# REQ-DEMO-013: The demo fetch warns when a JPEG cannot supply opacity

| Field | Value |
|---|---|
| ID | REQ-DEMO-013 |
| Area | Demo |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #820, found in #795, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/820#issuecomment-7897072286) |
| Crates | `scripts/fetch_demo_content.py` (demo tooling) |

## Requirement

The demo content tool SHALL warn when a blended glTF material in the manifest relies on a JPEG for base colour, has full factor alpha and declares no positive transmission factor.

## Rationale

At `7e714a48`, `scripts/fetch_demo_content.py` checks sizes and hashes. The street lamp shares one JPEG among glass, body and bulb. The vintage oil lamp has separate glass and flame materials. The sofa fringe also shares a JPEG. Both panes, the flame and the fringe use `BLEND` with default alpha 1 and no transmission. Their JPEGs have no alpha. A valid download can therefore leave a pane opaque. A warning lets an author check intent without guessing which texels should be transparent.

## Acceptance criteria

1. After a successful fetch, including a fully cached fetch, and on a successful `--check`, write one warning per matching material to standard error per invocation. Follow the base colour texture index to the texture’s source image index in each manifest glTF model. Use the actual JPEG format, independent of file spelling. Omitted base factor alpha means 1 and omitted transmission factor means 0.
2. Name the model, material name or index, and relative image path. Explain that JPEG supplies no alpha and the material can appear opaque. Suggest checking the intended coverage and using a verified image with alpha, such as an RGBA PNG, if needed. A warning makes no claim that a replacement is available.
3. Do not warn for an opaque or masked material, factor alpha below 1, positive transmission factor, absent base image or a non-JPEG image. Sharing an image does not change which materials qualify. A JPEG used only for transmission or emission never triggers this warning.
4. Warnings leave the success status, manifest, credits and verified bytes unchanged. Missing and corrupt files still fail the offline check with the affected paths. The check never downloads anything. Credits commands do not inspect models.

## Verification

Standard-library tests in `scripts/test_fetch_demo_content.py`, run with `python3 -m unittest discover -s scripts -p 'test_fetch_demo_content.py'`.

- **1–3** — Use a temporary manifest and local fixtures with a stub download, then repeat from cache and offline. Assert the exact set and count of warnings and required details. Include a shared image, repeated primitives, an unnamed material, a misleading suffix, omitted and explicit factors, all exclusions and a transmission map with a JPEG name containing “alpha”.
- **4** — Compare hashes and exits before and after the cached run. Forbid network access on cache hits and checks. Delete one file and damage another. Check both errors and run credits commands with no models present.
- **1–4** — For the manifest at `7e714a48`, verify all 188 files before checking the 33 materials of all 21 models. Expect exactly four warnings, one each for `street_lamp_02_glass`, `sofa_03_fringe`, `vintage_oil_lamp_glass` and `vintage_oil_lamp_flame`. The street glass and fringe both use texture 4 pointing to image 3. The offline check on 21 December 2026 after #1141 verified 188 files and reported exactly these four materials.

## Notes

The `MASK` leaves of `potted_plant_02` also use a JPEG. Whether a pixel is cut out depends on the cutoff, and a useful diagnostic would have to distinguish a solid mask from a discarded surface. This proposal covers only continuous coverage in `BLEND`.

This diagnostic can ship independently of REQ-RND-081. It cannot recover missing coverage. A corrected asset would require verified bytes, licence, manifest, material references and picture review. No automatic substitution, inferred opacity, general importer warning, change to ordinary blended surfaces or removal of demo workarounds is proposed.
