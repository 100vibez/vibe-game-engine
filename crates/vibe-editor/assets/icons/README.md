# Icons of the editor

| File | Font | Version | Source | Licence | SHA-256 |
|---|---|---|---|---|---|
| `Phosphor.ttf` | Phosphor, regular | 2.1.2 | npm package `@phosphor-icons/web` 2.1.2, `src/regular/Phosphor.ttf` | MIT, `Phosphor-LICENSE.txt` | `06b91e022b7ee899a63efced879392a74f0bacbda54e4467e9f663220d173a10` |
| `Phosphor-Fill.ttf` | Phosphor, fill | 2.1.2 | the same package, `src/fill/Phosphor-Fill.ttf` | as above | `a53f5d2630cab5e3b7536ecb9d69d71519a2190298c22b1f8d770dd37bc2940a` |

The files are unmodified. Phosphor is © 2020-2021 Phosphor Icons, designed by Tobias Fried and Helena Zhang (<https://phosphoricons.com>); `Phosphor-LICENSE.txt` is the `LICENSE` of the package.

The fonts are two font families of their own, `icons` and `icons-fill`, never a fallback of text (ADR-0037). The code points that the editor uses are in `crates/vibe-editor/src/shell/icons.rs`, which `scripts/editor_icons.py` writes from the package's `selection.json`; the script also checks that these two files are the fonts of the package. To change an icon, change the table of the script, run it, and check the contact sheet `crates/vibe-editor/tests/snapshots/icon_contact_sheet.png` by eye.
