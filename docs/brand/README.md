# trs brand

Reference for anyone making trs materials: logo, color, type, terminal cards, and copy. Dark is the primary theme. The values below are taken from the logo files, from [`docs/index.html`](../index.html) (usetrs.dev), and from the approved gallery cards in [`assets/examples/`](assets/examples/). Nothing here is a new palette.

## What trs is

One line, the wording already on the README and on usetrs.dev:

> trs: Token-Reducing Shell · terminal compression for AI agents

That is the README line. The site title is `trs (Token-Reducing Shell): Terminal compression for AI agents`.

**Tagline** for materials:

> Before the agent reads the log, trs shortens it

That line is the headline on the approved gallery cards. The live hero on usetrs.dev is still the shorter `Terminal compression for AI agents.` This manual records the tagline. It does not change the site.

Write the name in lowercase: `trs`. The expansion is Token-Reducing Shell.

The site also ships this supporting sentence, under the hero and on the Open Graph card: "What it leaves out, it says where to find." On the card the metric in front of it is shortened to "Up to 60% fewer tokens." The full headline metric is the one in Voice.

## Logo

The mark is an orange rounded square with the lowercase word `trs` in black. Corners outside the square are transparent. Do not flatten the PNG onto a new background and re-export it.

<p>
  <img src="assets/logo-trs-favicon.svg" alt="trs favicon, orange rounded square, black trs" width="64">
  &nbsp;
  <img src="assets/logo-trs-240.png" alt="trs logo at 240 pixels" width="120">
  &nbsp;
  <img src="assets/logo-240@2x.png" alt="trs logo at 480 pixels" width="120">
</p>

The SVG geometry, from [`assets/logo-trs-favicon.svg`](assets/logo-trs-favicon.svg): viewBox 64 by 64, corner radius 12, fill `#f0a030`, word `trs` in `SF Mono, Consolas, monospace` at weight 800, fill `#111`, centered. The same SVG is inlined as the favicon data-URI in [`docs/index.html`](../index.html). Pixel samples of both PNGs are `#f0a030` for the tile and `#111111` for the letters.

### Files and where to use them

| File | Pixels | Use |
|---|---|---|
| [`assets/logo-trs-favicon.svg`](assets/logo-trs-favicon.svg) | vector, 64 viewBox | Favicon. Same mark as the inline SVG on usetrs.dev. |
| [`docs/favicon.ico`](../favicon.ico) | 48 | Raster favicon already on the site. Same orange and black. Not copied into this folder. |
| [`assets/logo-trs-240.png`](assets/logo-trs-240.png) | 240 | Product Hunt icon (240px), social avatar, and a README logo. |
| [`assets/logo-240@2x.png`](assets/logo-240@2x.png) | 480 | 2x of the 240 file. Use when an upload wants a sharper square. |
| [`assets/logo-trs-32.png`](assets/logo-trs-32.png) | 32 | Small UI raster. Downscale of the 480 file. |
| [`assets/logo-trs-64.png`](assets/logo-trs-64.png) | 64 | Same, 64px. |
| [`assets/logo-trs-128.png`](assets/logo-trs-128.png) | 128 | Same, 128px. |

<p>
  <img src="assets/logo-trs-32.png" alt="trs logo at 32 pixels" width="32">
  &nbsp;
  <img src="assets/logo-trs-64.png" alt="trs logo at 64 pixels" width="64">
  &nbsp;
  <img src="assets/logo-trs-128.png" alt="trs logo at 128 pixels" width="128">
</p>

The 32, 64, and 128 PNGs are Lanczos downscales of the 480 master, not redraws. A 512px raster was not exported: the largest faithful raster is 480, and scaling it up would blur the letters. For a size above 480, use the SVG only where the renderer has SF Mono or Consolas. Another font will change the wordmark.

The README does not embed a logo today. If it gets one, use `logo-trs-240.png`.

Social cards (1200 by 630) are a separate lockup, already in the repo: orange `trs` wordmark on the dark field, no tile. Use the files, do not rebuild them: [`docs/og-image.png`](../og-image.png), source [`docs/og-image.svg`](../og-image.svg).

### Clear space

**Recommendation.** The repo does not specify an exclusion zone. Keep at least the corner radius clear on every side: 12 units on the 64 viewBox, 12/64 of the icon's side. No type, rule, or other mark inside that margin.

### Minimum size

**Recommendation.** The repo does not specify a minimum. Do not draw the icon smaller than 32px. For a raster, prefer 48px or larger: the favicon already shipped is 48px, and at 32px the letters are soft. A 16px browser tab should use the SVG.

### Backgrounds

Dark is primary: page `#06080f`, card `#0d1117`. That is the site default (`:root` in `docs/index.html`) and the field of the gallery cards.

The tile is opaque, so it can also sit on the light theme: white `#ffffff` or card `#f6f8fa`.

Do not place the tile on `#f0a030` or a near-orange field, and do not place it on a photograph or a pattern.

### Don'ts

- Do not stretch or squash. The tile is square.
- Do not recolor the orange or the black word.
- Do not add a shadow, glow, stroke, or outline.
- Do not rotate it.
- Do not retype the word in another font or weight. The letters are part of the file.
- Do not pull the word out of the tile and recolor it. The only wordmark without the tile is the existing Open Graph card.

## Color

Two themes live in [`docs/index.html`](../index.html). Dark is `:root`. Light is `.light`. The logo and the dark theme use `#f0a030`. The light theme uses a separate pair so orange text and orange fills both pass WCAG AA. Swatches below are those hex values, left to right, in the same order as the table.

### Dark (primary)

<img src="assets/palette-dark.png" alt="Dark theme swatches in table order" width="576">

| Token in `docs/index.html` | Hex | Role |
|---|---|---|
| `--bg` | `#06080f` | Page background. `theme-color` is the accent, not this. |
| `--bg-card` | `#0d1117` | Cards, and the terminal window body. |
| `--bg-code` | `#161b22` | Code blocks. |
| `--border` | `#21262d` | Borders, including the terminal window rule. |
| `--text` | `#e6edf3` | Primary text. |
| `--text-muted` | `#8b949e` | Secondary text, window titles, `tokens est.` |
| `--accent` | `#f0a030` | Logo tile, links-as-accent, prompt `$`, `usetrs.dev` on cards. |
| `--accent-dim` | `#c08020` | Darker orange. Used as a border (`cta-banner`). |
| `--green` | `#3fb950` | Success, and the AFTER side of a terminal card. |
| `--red` | `#f85149` | Errors, and the BEFORE side of a terminal card. |
| `--blue` | `#58a6ff` | Inline links in the install notes. |
| (logo SVG `fill`) | `#111111` | Wordmark on the orange tile. SVG writes `#111`. |

The hero glow and the Open Graph glow are the accent at low opacity, not extra hues: `rgba(240, 160, 48, 0.08)` on the hero, and `#f0a030` at 0.22 opacity on [`docs/og-image.svg`](../og-image.svg).

### Light

<img src="assets/palette-light.png" alt="Light theme swatches in table order" width="528">

| Token | Hex | Role |
|---|---|---|
| `--bg` | `#ffffff` | Page background. |
| `--bg-card` | `#f6f8fa` | Cards. |
| `--bg-code` | `#f0f2f5` | Code blocks. |
| `--border` | `#d0d7de` | Borders. |
| `--text` | `#1f2328` | Primary text. |
| `--text-muted` | `#656d76` | Secondary text. |
| `--accent`, `--accent-dim` | `#ab5901` | Text accent: titles, links, inline orange. Also borders that used the old darker accent. |
| `--accent-fill` | `#d87009` | Buttons, pills, and other fills. Text on the fill is `#111111` (`--on-accent`). |
| `--green` | `#1a7f37` | Success. |
| `--red` | `#cf222e` | Errors. |
| `--blue` | `#0969da` | Links. |

### Contrast

Ratios use the WCAG 2 relative luminance formula. AA for body text is 4.5:1. AAA is 7:1. Large text (18pt, or 14pt bold) may pass at 3:1.

| Pair | Ratio | Body text |
|---|---|---|
| `#e6edf3` on `#06080f` | 16.94:1 | AA and AAA |
| `#e6edf3` on `#0d1117` | 16.02:1 | AA and AAA |
| `#e6edf3` on `#161b22` | 14.64:1 | AA and AAA |
| `#8b949e` on `#06080f` | 6.51:1 | AA. Not AAA |
| `#8b949e` on `#0d1117` | 6.15:1 | AA. Not AAA |
| `#f0a030` on `#06080f` | 9.32:1 | AA and AAA |
| `#f0a030` on `#0d1117` | 8.81:1 | AA and AAA |
| `#06080f` on `#f0a030` | 9.32:1 | AA and AAA. Dark-theme buttons use this (`color: var(--bg)` on `--accent`). |
| `#111111` on `#f0a030` | 8.79:1 | AA and AAA. The logo. |
| `#3fb950` on `#0d1117` | 7.45:1 | AA and AAA. AFTER counts. |
| `#f85149` on `#0d1117` | 5.65:1 | AA. Not AAA. BEFORE counts. |
| `#58a6ff` on `#06080f` | 7.92:1 | AA and AAA |
| `#1f2328` on `#ffffff` | 15.80:1 | AA and AAA |
| `#656d76` on `#ffffff` | 5.25:1 | AA. Not AAA |
| `#111111` on `#d87009` | 5.61:1 | AA. Light fills use this pair. |
| `#ab5901` on `#ffffff` | 5.05:1 | AA. Light text accent on the page. |
| `#ab5901` on `#f6f8fa` | 4.74:1 | AA. Light text accent on a card. |
| `#ab5901` on `#f0f2f5` | 4.50:1 | AA. Light text accent on code. |
| `#d87009` on `#ffffff` | 3.36:1 | UI contrast only. Large text at best. Not for body text. |
| `#d87009` on `#f6f8fa` | 3.16:1 | UI contrast only. |
| `#d87009` on `#f0f2f5` | 3.00:1 | UI contrast only. Meets the 3:1 UI floor. |
| `#1f2328` on `#d87009` | 4.70:1 | AA. Light fills still use `#111111`, not this. |
| `#ffffff` on `#d87009` | 3.36:1 | Large text only. Light fills do not use white text. |
| `#f0a030` on `#ffffff` | 2.15:1 | Fails AA. The logo orange stays on the tile, not as light-theme text. |
| `#1a7f37` on `#ffffff` | 5.08:1 | AA. Not AAA |
| `#cf222e` on `#ffffff` | 5.36:1 | AA. Not AAA |
| `#0969da` on `#ffffff` | 5.19:1 | AA. Not AAA |

Light theme rule: fills are `#d87009` with `#111111` text, including the primary button on hover. Titles, links, and inline orange text are `#ab5901`. On hover the primary button keeps the fill and switches its border to `#ab5901`. The logo stays `#f0a030`. The dark theme is unchanged.

`trs ingest --html` uses a different palette (teal and purple) in [`src/ingest/mod_html.rs`](../../src/ingest/mod_html.rs). That is the report UI, not this brand. Do not use those hues on trs materials.

## Type

No webfont is loaded. Both stacks are system fonts.

**UI and prose.** Site body, and the non-code lines on the Open Graph card:

`-apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif`

Source: `body` in [`docs/index.html`](../index.html). The Open Graph file drops `Arial` and ends at `sans-serif`.

**Terminal, code, and the logo word.** Fullest mono stack on the site, the install box:

`"SF Mono", "Fira Code", "Cascadia Code", monospace`

Other code blocks in the same file use `"SF Mono", "Fira Code", monospace`. The logo SVG is `SF Mono, Consolas, monospace` at weight 800. The Open Graph wordmark is `"SF Mono", "Fira Code", Menlo, Consolas, monospace` at weight 800.

**Recommendation.** For a new terminal graphic, use the install-box stack. Do not add a font family the site does not already name.

The ingest report (`src/ingest/mod_html.rs`) adds `Inter` on the sans stack and `ui-monospace`, `JetBrains Mono`, and `Menlo` on the mono stack. That is the report, not marketing type.

## Terminal cards

Approved examples. The numbers on them are that run, not a headline metric.

<img src="assets/examples/tagline-before-after.png" alt="Terminal card: cargo test before and after trs, with the tagline" width="760">

<img src="assets/examples/git-diff.png" alt="Terminal card: git diff before and after trs" width="760">

<img src="assets/examples/init-dry-run.png" alt="Terminal card: trs init dry run" width="760">

Build a card like this:

- Field: the dark page, with a faint orange glow. On the site the glow is `rgba(240, 160, 48, 0.08)` at the top of the hero. A corner pixel on the gallery PNG reads `#05070c` (one to three levels per channel off `#06080f`). The warm top-right of the same PNG reads about `#1b1610`. That sample is the glow, not a separate color.
- Window: rounded rectangle. Body `#0d1117`. The rule under the title bar is `#21262d`.
- Title bar: three dots, then the command in `#8b949e`. The dots, sampled from the gallery, are `#ff5f57`, `#febc2e`, `#28c840`. They are window chrome, not text colors.
- `BEFORE` and `AFTER` are uppercase labels. BEFORE is `#f85149` on a dark red chip. AFTER is `#3fb950` on a dark green chip. Sampled chip fills are `#301a1e` and `#142a1f`. Those fills match the label color at roughly 15% opacity over `#0d1117`. The 15% figure is a reading of the PNG, not a token in the CSS.
- Prompt `$` is `#f0a030`. The command after it is `#e6edf3`.
- Byte counts sit on the right, red for BEFORE, green for AFTER. The estimate beside them is muted and ends in `est.`
- Added diff lines use `#3fb950`.
- Footer, outside the window, in muted text: `Tokens estimated as bytes / 4.` The domain `usetrs.dev` is `#f0a030`.

## Voice

Plain and technical. Write the way the README writes: name the command, say what it does, stop.

- No hype words. Not revolutionary, innovative, game-changing, or the same kind of claim.
- No em dashes. The repo already bans them in prose. See [CONTRIBUTING.md](../../CONTRIBUTING.md).
- The only public headline metric is: **Up to 60% fewer tokens on real agent commands.** That is the muted line under the hero (`docs/index.html`) and the npm README. `Cargo.toml` uses the same phrase in the package description. The Open Graph card shortens it to "Up to 60% fewer tokens."
- Do not publish a per-run percentage as a headline. A card may show that run's bytes. Token figures that are not a tokenizer count are labeled `est.`
- The estimate method, when a card needs a footer, is the gallery line: `Tokens estimated as bytes / 4.`

## License

The repository is MIT. Copyright (c) 2026 dPeluChe. See [`LICENSE`](../../LICENSE). This manual does not add a separate logo license.

## Where the values come from

| Value | Source |
|---|---|
| Identity line | [`README.md`](../../README.md), title in [`docs/index.html`](../index.html) |
| Tagline | Approved gallery card [`assets/examples/tagline-before-after.png`](assets/examples/tagline-before-after.png) |
| Headline metric, supporting sentence | Hero and [`docs/og-image.svg`](../og-image.svg). Also `npm/README.md` |
| Logo orange `#f0a030`, ink `#111111` | [`assets/logo-trs-favicon.svg`](assets/logo-trs-favicon.svg), pixel samples of the 240 and 480 PNGs, dark `--accent` |
| Dark UI colors | `:root` in [`docs/index.html`](../index.html) |
| Light UI colors, including `#ab5901` and `#d87009` | `.light` in [`docs/index.html`](../index.html) |
| Sans and mono stacks | `font-family` in [`docs/index.html`](../index.html) and [`docs/og-image.svg`](../og-image.svg) |
| Logo font | `font-family` on the SVG text node |
| Traffic-light dots, chip fills, prompt `$` | Pixel samples of [`assets/examples/`](assets/examples/) |
| Glow opacities 0.08 and 0.22 | Hero CSS, [`docs/og-image.svg`](../og-image.svg) |
| Ingest report palette (not this brand) | [`src/ingest/mod_html.rs`](../../src/ingest/mod_html.rs) |
| MIT | [`LICENSE`](../../LICENSE) |
