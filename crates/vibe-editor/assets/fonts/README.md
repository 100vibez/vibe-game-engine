# Fonts of the editor

| File | Font | Version | Source | Licence | SHA-256 |
|---|---|---|---|---|---|
| `Inter-Regular.ttf` | Inter, Regular | 4.1 | <https://github.com/rsms/inter/releases/tag/v4.1> (`Inter-4.1.zip`, `extras/ttf`) | SIL Open Font License 1.1, `Inter-OFL.txt` | `40d692fce188e4471e2b3cba937be967878f631ad3ebbbdcd587687c7ebe0c82` |
| `Inter-Medium.ttf` | Inter, Medium | 4.1 | as above | as above | `97ad806f526e41546d46365bb3a393145f75b7b1568913db74549ad8b8dba872` |
| `Inter-SemiBold.ttf` | Inter, SemiBold | 4.1 | as above | as above | `78a843fade9d4612a5567302fb595b56976eb5fcebf4fea5a5912d638bafcde3` |

The files are unmodified. Inter is © The Inter Project Authors (<https://github.com/rsms/inter>); `Inter-OFL.txt` is the `LICENSE.txt` of the release. The choice of Inter is recorded in issue #65, the three weights in ADR-0037: each weight is a font family of its own (`crates/vibe-editor/src/shell/theme/fonts.rs`).

The editor's monospace font, JetBrains Mono NL, is the font that comes with the engine. The editor
uses it as `vibe_text::BUILTIN_FONT`; the file and its licence are in `crates/vibe-text/assets/fonts/` (issue #101).

The editor's icons are a font as well; they are in `../icons/`.
