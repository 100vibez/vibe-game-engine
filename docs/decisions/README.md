# Decision record numbers

Use one number per decision, including records that were rejected or superseded.
Before opening a pull request, check the latest develop and open pull requests for
numbers already in use. Give the file and its heading the same number. Run
`python3 scripts/requirements_index.py --check` again after bringing develop into
the branch. The check runs when generating the book too.

## Historical lookup

On 15 December 2026 four pairs of records shared a number. The first merge in
each pair kept the number ([issue #1016](https://github.com/100vibez/vibe-game-engine/issues/1016)).
For earlier comments, commit messages and pull requests, use the subject and
originating pull request to resolve the citation.

| Original citation | First merge, unchanged | Second merge, new number |
|---|---|---|
| ADR-0077 | [Fixed view](ADR-0077-fixed-view.md) [#811](https://github.com/100vibez/vibe-game-engine/pull/811) | [ADR-0135, orthographic cameras](ADR-0135-orthographic-cameras-see-along-their-view.md) [#816](https://github.com/100vibez/vibe-game-engine/pull/816) |
| ADR-0080 | [2D viewport mode](ADR-0080-the-2d-mode-of-the-viewport.md) [#812](https://github.com/100vibez/vibe-game-engine/pull/812) | [ADR-0136, theme widgets](ADR-0136-the-theme-draws-its-own-widgets.md) [#826](https://github.com/100vibez/vibe-game-engine/pull/826) |
| ADR-0112 | [2D physics in scene files](ADR-0112-physics-in-2d-in-scene-files.md) [#895](https://github.com/100vibez/vibe-game-engine/pull/895) | [ADR-0137, IOSurface frames](ADR-0137-frames-as-iosurfaces-on-macos.md) [#899](https://github.com/100vibez/vibe-game-engine/pull/899) |
| ADR-0116 | [2D character and one-way colliders](ADR-0116-the-2d-character-and-one-way-colliders-in-scenes-and-the-editor.md) [#915](https://github.com/100vibez/vibe-game-engine/pull/915) | [ADR-0138, resetting probes](ADR-0138-probes-begin-anew-when-the-scene-changes.md) [#916](https://github.com/100vibez/vibe-game-engine/pull/916) |
