# DESIGN.md — Omni Utility

## Overview
Offline suite of 522 Rust tools, a GAP v2.2.0 gateway, and a local AI agent. Visual mood pairs **Sand and moss** editorial fields with **Anton / Work Sans** poster scale and crisp interactive product fragments (`data-ui`).

## Colors
- Light: canvas `#d9d4c9`, surface `#cec8bc`, sunk `#c2bbb0`, ink `#1c1e1a`, ink-2 `#383a34`, muted `#494b43`, accent `#354d23`, link `#1e4d6b`, ok `#275731`, warn `#764508`.
- Inverse band: field `#283b1b`, ink `#e7eae4`, muted `#cfd3ca`.
- Dark: canvas `#141813`, surface `#1c221b`, sunk `#0e110d`, ink `#e7eae4`, ink-2 `#c5c8c0`, muted `#a2a69c`, accent `#8cb86a`, link `#7eb4d6`, ok `#6ec287`, warn `#e2a856`.

## Typography
- Display: Anton 400 (tight leading `0.86`, tracking `-0.01em`, uppercase, max 2 lines per heading).
- Body: Work Sans 400/600 (`16-19px`, leading `1.5`, measure `45-70ch`).
- Code only: monospace strictly inside `pre`, `code`, `kbd`, `samp`. Tabular lining numerals on metrics.

## Layout
- 4px grid, outer margins `clamp(16px, 3vw, 48px)`, full-bleed alternating chapters (`sand`, `moss`, `warm`).
- Breakpoints: desktop `1440px`, tablet `768px`, phone `390px` (stack stages vertically, single-row scroll tabs, `>= 44px` tap targets).

## Elevation & Depth
- Flat tonal surface steps (`canvas -> surface -> sunk`) and chapter colour fields. Zero blurred shadows, zero glass cards, zero gradients.

## Shapes
- Buttons and controls: `0px` square flat corners (decided once across the page). Modal dialog and `data-ui` workbench match cleanly. Active tab uses a `3px` bottom border on `::after`.

## Components
- Single top nav switching flat colour by chapter, primary solid moss button (`>= 44px`), proportional latency bar, single-row ARIA tablist, native `<dialog closedby="any">`, full-bleed toggle bands, inline install selector, 3-state theme picker.

## Motion & Game-Feel
- Signature move: chapter-aware header colour (`300ms ease-out`). Staggered `transform`/`opacity` reveals (`ease-out`) + subtle media drift. Honour `prefers-reduced-motion: reduce`.

## Do's and Don'ts
- Do: keep one focal accent, WCAG `>= 4.5:1` contrast, real product PNGs, inline SVG icons (`1.75px`).
- Don't: purple/indigo accents, cream-terracotta palettes, gradients, shadows at rest, eyebrow chips, decorative `01/02/03`, or OS emojis.
