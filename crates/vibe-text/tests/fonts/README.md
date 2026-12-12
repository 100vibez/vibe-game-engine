# Fonts of the tests

| File | Font | Version | Source | Licence |
|---|---|---|---|---|
| `Inter-Bold.ttf` | Inter, Bold | 4.1 | <https://github.com/rsms/inter/releases/tag/v4.1> (`extras/ttf`) | SIL Open Font License 1.1, `Inter-OFL.txt` |
| `Inter-Italic.ttf` | Inter, Italic | 4.1 | <https://github.com/rsms/inter/releases/tag/v4.1> (`extras/ttf`) | SIL Open Font License 1.1, `Inter-OFL.txt` |
| `InterVariable.ttf` | Inter, variable, weights 100 to 900 | 4.1 | <https://github.com/rsms/inter/releases/tag/v4.1> (top folder) | SIL Open Font License 1.1, `Inter-OFL.txt` |

The files are unmodified. With `Inter-Regular.ttf` of the editor, of the same release, the tests of
`fonts.rs` load a family with three faces and check that a weight and a style choose their face
(REQ-TEXT-001, criterion 3, issue #474). With one face only, they check that a weight the family
does not have takes the nearest face, and the variable font that every weight of its range is drawn
as asked (#492). No program of the engine contains them.
