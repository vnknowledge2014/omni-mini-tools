# DESIGN.md — Omni Utility

## Overview
522 offline Rust tools, a GAP v2.2.0 gateway, and a local AI agent. Mood: **Mineral Paper** (light) and **Obsidian Slate** (dark) with **Pine/Emerald** accent and **Schibsted Grotesk**.

## Colors
- Light: canvas `#f5f7f6`, surface `#eaf0ed`, raised `#ffffff`, sunk `#dfe7e3`, ink `#111815`, ink-2 `#35443d`, muted `#55665f`, accent `#146c43`, soft `#d6ece1`, ok `#146c43`, warn `#7a4b00`.
- Inverse band: field `#10241c`, card `#183328`, ink `#eff5f2`, muted `#a8bfb5`, accent `#4ad692`.
- Dark: canvas `#0c1115`, surface `#121920`, raised `#19232d`, sunk `#080c10`, ink `#eef3f6`, ink-2 `#b4c1cc`, muted `#8293a2`, accent `#43c987`, soft `#142f24`, ok `#43c987`, warn `#e2a856`.

## Typography
- Primary: Schibsted Grotesk 400–700, sentence case (no all-caps display).
- Scale: display `52–84px` (`-0.035em`, `0.98`), head `28–40px` (`-0.025em`, `1.08`), lead `20px`, body `16px` (`1.55`, `45–70ch`), small `14px`.
- Monospace strictly in `pre`/`code`/`kbd`/`samp`. Tabular numerals on metrics.

## Layout
- 4px grid, margins `clamp(16px, 3.5vw, 48px)`, full-bleed bands (`bg`, `band`, `surface`).
- Widths: `1440px`, `768px`, `390px` (stacked stages, scroll tabs, `>= 44px` targets).

## Elevation & Depth
- Flat tonal steps (`sunk -> bg -> surface -> raised`) and pine anchor bands. Zero blurred shadows, glass cards, or gradients.

## Shapes
- Pills (`999px`) for buttons, tabs, switches, and segmented controls. Nested radii (`16px -> 12px -> 8px`).

## Components
- Chapter-aware header with theme toggle, 2-col hero terminal, proportional bar, adaptive orthogonal SVG, 522-tool explorer, live configurator, 4-platform install card, `<dialog closedby="any">`, single-row theme picker.

## Motion & Game-Feel
- Header colour transition (`300ms ease-out`), staggered `transform`/`opacity` reveals, subtle raster drift. Honours `prefers-reduced-motion`.

## Do's and Don'ts
- Do: single emerald accent, WCAG `>= 4.5:1`, obsidian PNGs, `1.75px` SVG icons.
- Don't: all-caps display, `0px` bricks, native `<select>` popups, purple/indigo, resting shadows, eyebrow chips, `01/02/03`, or emojis.
