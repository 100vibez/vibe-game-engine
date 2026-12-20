# Fonts of the tests

| File | Font | Version | Source | Licence |
|---|---|---|---|---|
| `Inter-Bold.ttf` | Inter, Bold | 4.1 | <https://github.com/rsms/inter/releases/tag/v4.1> (`extras/ttf`) | SIL Open Font License 1.1, `Inter-OFL.txt` |
| `Inter-Italic.ttf` | Inter, Italic | 4.1 | <https://github.com/rsms/inter/releases/tag/v4.1> (`extras/ttf`) | SIL Open Font License 1.1, `Inter-OFL.txt` |
| `InterVariable.ttf` | Inter, variable, weights 100 to 900 | 4.1 | <https://github.com/rsms/inter/releases/tag/v4.1> (top folder) | SIL Open Font License 1.1, `Inter-OFL.txt` |
| `NotoSansArabic-Regular.ttf` | Noto Sans Arabic, Regular | 2.013 | <https://github.com/notofonts/arabic/releases/tag/NotoSansArabic-v2.013> (`NotoSansArabic/unhinted/ttf`) | SIL Open Font License 1.1, `NotoSansArabic-OFL.txt` |
| `NotoSansHebrew-Regular.ttf` | Noto Sans Hebrew, Regular | 3.001 | <https://github.com/notofonts/hebrew/releases/tag/NotoSansHebrew-v3.001> (`NotoSansHebrew/unhinted/ttf`) | SIL Open Font License 1.1, `NotoSansHebrew-OFL.txt` |
| `NotoSansDevanagari-Regular.ttf` | Noto Sans Devanagari, Regular | 2.007 | <https://github.com/notofonts/devanagari/releases/tag/NotoSansDevanagari-v2.007> (`NotoSansDevanagari/unhinted/ttf`) | SIL Open Font License 1.1, `NotoSansDevanagari-OFL.txt` |
| `NotoSansThai-Regular.ttf` | Noto Sans Thai, Regular | 2.002 | <https://github.com/notofonts/thai/releases/tag/NotoSansThai-v2.002> (`NotoSansThai/unhinted/ttf`) | SIL Open Font License 1.1, `NotoSansThai-OFL.txt` |
| `NotoSansSC-Regular-subset.otf` | Noto Sans SC, Regular, subset | 2.004 | <https://github.com/notofonts/noto-cjk/releases/tag/Sans2.004> (`18_NotoSansSC.zip`) | SIL Open Font License 1.1, `NotoSansCJK-OFL.txt` |
| `NotoSansJP-Regular-subset.otf` | Noto Sans JP, Regular, subset | 2.004 | <https://github.com/notofonts/noto-cjk/releases/tag/Sans2.004> (`16_NotoSansJP.zip`) | SIL Open Font License 1.1, `NotoSansCJK-OFL.txt` |
| `NotoSansKR-Regular-subset.otf` | Noto Sans KR, Regular, subset | 2.004 | <https://github.com/notofonts/noto-cjk/releases/tag/Sans2.004> (`17_NotoSansKR.zip`) | SIL Open Font License 1.1, `NotoSansCJK-OFL.txt` |

The Inter files are unmodified. With `Inter-Regular.ttf` of the editor, of the same release, the tests of
`fonts.rs` load a family with three faces and check that a weight and a style choose their face
(REQ-TEXT-001, criterion 3, issue #474). With one face only, they check that a weight the family
does not have takes the nearest face, and the variable font that every weight of its range is drawn
as asked (#492). No program of the engine contains them.

## The fonts of the scripts

`scripts.rs` and `script_lines.rs` lay out the ten scripts of REQ-TEXT-003, criterion 1, with these fonts (#497). Latin,
Greek and Cyrillic use Inter; Inter Bold is the weight of a part (criterion 3).

The four `Noto Sans` files of Arabic, Hebrew, Devanagari and Thai are unmodified. Each
`Noto*-OFL.txt` is the `OFL.txt` of its release, with the copyright of the Noto Project Authors,
less the space at the end of one line.

The fonts of Chinese, Japanese and Korean are several megabytes each, so the tests have subsets with
the characters of the tests only: modified versions under the same licence, which the SIL Open Font
License 1.1 allows. Their names are unchanged; the licence names no Reserved Font Name. The copyright,
licence and trademark entries of each file are kept. `NotoSansCJK-OFL.txt` is the `LICENSE` file of
each of the three archives, which are the same; the copyright, © 2014-2021 Adobe, is in the fonts.
The subsets were made with HarfBuzz 15.2.0 from `NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf`
and `NotoSansKR-Regular.otf` of the archives:

```sh
hb-subset --font-file=NotoSansSC-Regular.otf --output-file=NotoSansSC-Regular-subset.otf \
  --layout-features='*' --name-IDs='*' --name-languages='*' --text='中文汉字'
hb-subset --font-file=NotoSansJP-Regular.otf --output-file=NotoSansJP-Regular-subset.otf \
  --layout-features='*' --name-IDs='*' --name-languages='*' --text='ひらがなカタカナ日本語。'
hb-subset --font-file=NotoSansKR-Regular.otf --output-file=NotoSansKR-Regular-subset.otf \
  --layout-features='*' --name-IDs='*' --name-languages='*' --text='한국어한'
```

The last three characters of the Korean text are the conjoining jamo U+1112, U+1161 and U+11AB,
which the font draws as 한. The three sets of characters do not overlap, so each character has one font among them. A text
that needs another character needs a new subset.

The archives of the releases, as downloaded. GitHub lists the SHA-256 of the Arabic and the
Devanagari archive, which match; for the others it lists only the size, which matches.

| Archive | SHA-256 |
|---|---|
| `NotoSansArabic-v2.013.zip` | `1301aceaea84c501cf2e6dcfb3182e2328c8eae5725817fcb239672bda7154f1` |
| `NotoSansHebrew-v3.001.zip` | `df0a71814b4e63644cf40fcc4529111b61266b7a2dafbe95068b29a7520cc3cb` |
| `NotoSansDevanagari-v2.007.zip` | `820c7da45b1e63562cb41c0a8cac5d9a4202312043a3a040ed1325857ef469b1` |
| `NotoSansThai-v2.002.zip` | `af889cc673fc714060ce5e4e088fbad32aa4c0571a19958efeaff128a22da485` |
| `16_NotoSansJP.zip` | `2bbdd2c20f30670b39ca735c96d75f1fdabdb348103e43b820cf17701fd22b18` |
| `17_NotoSansKR.zip` | `ac7eeb4e2b0d41de8ff31b2d6e1e2a41caf253fd5cefb380bfa1f40f1747b612` |
| `18_NotoSansSC.zip` | `4d107c09ada479d3e48b6e78c83835773cbd9214bf6e12cdb7b60f8e068292ec` |

The files of the tests:

| File | SHA-256 |
|---|---|
| `NotoSansArabic-Regular.ttf` | `bd86ca02f087d7f3c3788ba458fb6b73744c7639ed276b8d870dba6def6c40d0` |
| `NotoSansHebrew-Regular.ttf` | `04272f5600d0ec816d31d0df73b23aa8d3501ea359ebe820da31c11ffcf00853` |
| `NotoSansDevanagari-Regular.ttf` | `9c7d935139ea6a1e6ad9dbac4f6d27ece1e04bca8123c8888d00a0f9df4724cd` |
| `NotoSansThai-Regular.ttf` | `d4303fe9c63ebb72759ca8b6d2040c8ae81689f7d08d7b91c656154382b49313` |
| `NotoSansSC-Regular-subset.otf` | `15bf89811a136bdb8e1eb9526d4e71cd35b59444e8db86b58f565e14fce12980` |
| `NotoSansJP-Regular-subset.otf` | `9f44bf98e52f91da57820c3d07954d3f462d766545b680afa394849ec8401aa1` |
| `NotoSansKR-Regular-subset.otf` | `bcb801cd24d1b6f42fc1a3afba579712a49a0a2cab76985f7098d892c8f80dad` |
