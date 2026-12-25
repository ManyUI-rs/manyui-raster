# Noto Sans Hebrew 3.001: provenance and licence

`NotoSansHebrew-Regular.ttf`, `NotoSansHebrew-Bold.ttf` and `OFL.txt` here
are byte-for-byte copies from the upstream release archive. They are not
modified, converted or subset: this crate embeds the two hinted static
TrueType files unchanged (`include_bytes!`) and reads them at run time, as
fallback fonts for Hebrew text (MUI-057, UT-33).

- Upstream: Noto Sans Hebrew by the Noto Project Authors,
  <https://github.com/notofonts/hebrew>
- Release: `NotoSansHebrew-v3.001` (published 2024-06-03), archive
  `NotoSansHebrew-v3.001.zip` from
  <https://github.com/notofonts/hebrew/releases/download/NotoSansHebrew-v3.001/NotoSansHebrew-v3.001.zip>
- Archive SHA-256:
  `df0a71814b4e63644cf40fcc4529111b61266b7a2dafbe95068b29a7520cc3cb`
  (downloaded and checked 2026-12-25).
- Files taken from the archive:
  `NotoSansHebrew/hinted/ttf/NotoSansHebrew-Regular.ttf`,
  `NotoSansHebrew/hinted/ttf/NotoSansHebrew-Bold.ttf`, `OFL.txt`.
- Version string of both fonts (`name` ID 5): `Version 3.001; ttfautohint
  (v1.8.4.7-5d5b)`.

| File | Bytes | SHA-256 |
|---|---|---|
| `NotoSansHebrew-Regular.ttf` | 26 860 | `cdefaf8efd47045f6820928eba84db5bed7557539328952b5f828315485e02ee` |
| `NotoSansHebrew-Bold.ttf` | 26 860 | `da9226e886c245a7e11673c24dec82bded64d8574c1e1f03983bf89297d2aaa8` |
| `OFL.txt` | 4 382 | `9b9fe028b5ba74d231659a1bbaf0ed09b11e759d1ca6a070999e16d151616b47` |

The two weights have the same size by chance; their contents differ.
`SHA256SUMS` lists the same hashes for `sha256sum -c`.

## Licence

"Copyright 2022 The Noto Project Authors", licensed under the SIL Open Font
License 1.1 (`OFL.txt`), allowed for embedded font data by MUI-054. The
licence names no Reserved Font Name.

What redistribution requires (OFL 1.1, conditions 1–2):

- every copy, including a binary that embeds these files, is accompanied by
  the copyright notice and the licence. `manyui_raster::NOTO_SANS_HEBREW_NOTICE`
  is `OFL.txt` unmodified; a package that ships a binary using this crate
  must also install it (for example under `share/licenses/`) or show it;
- the font files are not sold by themselves;
- if they are ever subset or modified, record it here.

## Coverage

Checked against `src/font.rs` (`required_hebrew`) in both weights: the
Hebrew letters U+05D0 to U+05EA, the points U+05B0 to U+05BD, U+05BF,
U+05C1, U+05C2 and U+05C7, maqaf U+05BE and the geresh and gershayim.
