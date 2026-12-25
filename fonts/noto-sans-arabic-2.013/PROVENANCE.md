# Noto Sans Arabic 2.013: provenance and licence

`NotoSansArabic-Regular.ttf`, `NotoSansArabic-Bold.ttf` and `OFL.txt` here
are byte-for-byte copies from the upstream release archive. They are not
modified, converted or subset: this crate embeds the two hinted static
TrueType files unchanged (`include_bytes!`) and reads them at run time, as
fallback fonts for Arabic text (MUI-057, UT-33).

- Upstream: Noto Sans Arabic by the Noto Project Authors,
  <https://github.com/notofonts/arabic>
- Release: `NotoSansArabic-v2.013` (published 2025-10-15), archive
  `NotoSansArabic-v2.013.zip` from
  <https://github.com/notofonts/arabic/releases/download/NotoSansArabic-v2.013/NotoSansArabic-v2.013.zip>
- Archive SHA-256:
  `1301aceaea84c501cf2e6dcfb3182e2328c8eae5725817fcb239672bda7154f1`
  (downloaded and checked 2026-12-25).
- Files taken from the archive:
  `NotoSansArabic/hinted/ttf/NotoSansArabic-Regular.ttf`,
  `NotoSansArabic/hinted/ttf/NotoSansArabic-Bold.ttf`, `OFL.txt`.
- Version string of both fonts (`name` ID 5): `Version 2.013; ttfautohint
  (v1.8.4.16-eb64)`.

| File | Bytes | SHA-256 |
|---|---|---|
| `NotoSansArabic-Regular.ttf` | 234 892 | `bdff3e5659d67e67def05b33f749683b9376ae819d65d3dd62ac4640b3aaef48` |
| `NotoSansArabic-Bold.ttf` | 261 460 | `4e5462d2e8be880317b9f49b5b2da109ddb6a3563d91cc604b67f3535832a555` |
| `OFL.txt` | 4 382 | `a7a5a25eb188bf1cd96982030d53e23c33485c69b1044a562254226857ee13af` |

`SHA256SUMS` lists the same hashes for `sha256sum -c`.

## Licence

"Copyright 2022 The Noto Project Authors", licensed under the SIL Open Font
License 1.1 (`OFL.txt`), allowed for embedded font data by MUI-054. The
licence names no Reserved Font Name.

What redistribution requires (OFL 1.1, conditions 1–2):

- every copy, including a binary that embeds these files, is accompanied by
  the copyright notice and the licence. `manyui_raster::NOTO_SANS_ARABIC_NOTICE`
  is `OFL.txt` unmodified; a package that ships a binary using this crate
  must also install it (for example under `share/licenses/`) or show it;
- the font files are not sold by themselves;
- if they are ever subset or modified, record it here.

## Coverage

Checked against `src/font.rs` (`required_arabic`) in both weights: the
Arabic letters U+0621 to U+063A and U+0641 to U+064A, the tatweel U+0640,
the harakat U+064B to U+0652, the Arabic-Indic digits U+0660 to U+0669,
and the Arabic comma, semicolon and question mark. CJK and emoji are not covered by any embedded font (a later
optional feature, MUI-057 UT-33 (C)).
