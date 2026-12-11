# Fonts of the tests

| File | Font | Version | Source | Licence |
|---|---|---|---|---|
| `Inter-Bold.ttf` | Inter, Bold | 4.1 | <https://github.com/rsms/inter/releases/tag/v4.1> (`extras/ttf`) | SIL Open Font License 1.1, `Inter-OFL.txt` |
| `Inter-Italic.ttf` | Inter, Italic | 4.1 | <https://github.com/rsms/inter/releases/tag/v4.1> (`extras/ttf`) | SIL Open Font License 1.1, `Inter-OFL.txt` |

The files are unmodified. With `Inter-Regular.ttf` of the editor, of the same release, the tests of
`fonts.rs` load a family with three faces and check that a weight and a style choose their face
(REQ-TEXT-001, criterion 3, issue #474). No program of the engine contains them.
