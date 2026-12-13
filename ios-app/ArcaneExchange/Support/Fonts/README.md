# Keyrune.ttf

The set-symbol font of the iOS app and of the web app. Licence: [LICENSE.md](LICENSE.md) (font under OFL 1.1, icons
under GPL 3.0), which also covers the web files below.
This note and the licence are not copied into the app bundle (`excludes` in `project.yml`).

## Web files

`frontend/app/assets/keyrune/` holds the web copy:

- `keyrune.woff2`: generated from `Keyrune.ttf`, not taken from the pull request, whose WOFF2 has the same `lsb`
  defect as its TTF. Same glyphs, same codepoints, same advance widths, same `lsb`, same outlines.
- `keyrune.css`: the pull request's CSS at the same commit. Its `@font-face` only declares the local WOFF2 (the
  other formats are dropped), the rest is untouched. Prettier ignores it. The bundler fingerprints the WOFF2.

## Provenance

Not the official release. It is the font of the pull request
[andrewgioia/keyrune#309](https://github.com/andrewgioia/keyrune/pull/309), at commit
[`fde1493`](https://github.com/magiquear/keyrune/tree/fde1493dced021e77d25fda73d7e9d503724cb42), with one correction:
for every glyph with an outline, the left side bearing (`lsb` in `hmtx`) is set back to the left edge of the drawing
(`xMin` in `glyf`). In the pull request's file, 222 glyphs have an `lsb` that differs from their `xMin`, which shifts
existing symbols to the left (`TMC`, `MID` and `SIS` the most). Outlines, advance widths and codepoints are untouched.

Why not the official release: the latest one, 3.19.0, lacks the Sets released since May 2026 (Star Trek `TRK`, `TRC`,
`SDS`...). We go back to the official release as soon as it contains these Sets.

## Updating the font

Replace `Keyrune.ttf`, the table in `ArcaneExchangeCore/Support/KeyruneCodepointsA.swift` and `...B.swift`, and the
web files together (set code -> codepoint, the `.ss-{code}:before` rules of `keyrune.css`). Regenerate
`keyrune.woff2` from the new TTF, and keep the `@font-face` of `keyrune.css` limited to it. Then check that:

- every code of the CSS is in the table with the same codepoint, and no other code is;
- every codepoint of the table is in the font;
- the symbols already shown keep their codepoint, their advance width and their position: for each glyph,
  `lsb = xMin`, and the drawing sits at the same place as in the previous font;
- the WOFF2, once decompressed, matches the TTF: cmap, outlines, advance widths and `lsb`;
- on the web, `.ss` stays before Tailwind's utilities in the bundle (see the comment on `tailwindcss.cssPath` in
  `nuxt.config.ts`).
