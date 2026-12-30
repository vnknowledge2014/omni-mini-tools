#!/usr/bin/env python3
"""Sync and verify Omni Utility's static GitHub Pages bundle under site/."""
from __future__ import annotations

import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
REGISTRY_PATH = ROOT / "docs" / "registry" / "tools.json"
SITE_DIR = ROOT / "site"
SITE_DATA_PATH = SITE_DIR / "data" / "tools.json"
REQUIRED_FILES = [
    SITE_DIR / "index.html",
    SITE_DIR / "styles.css",
    SITE_DIR / "app.js",
    SITE_DIR / "DESIGN.md",
    SITE_DIR / "llms.txt",
    SITE_DIR / ".nojekyll",
    SITE_DIR / "data" / "tools.json",
    SITE_DIR / "assets" / "pro-qr-studio.png",
    SITE_DIR / "assets" / "gapql-snapshot.png",
    SITE_DIR / "assets" / "architecture-poster.png",
    SITE_DIR / "assets" / "workbench-specimen.png",
    SITE_DIR / "assets" / "omni-launch-film.mp4",
    SITE_DIR / "assets" / "omni-launch-poster.jpg",
    SITE_DIR / "assets" / "omni-feature-demo.mp4",
    SITE_DIR / "assets" / "omni-demo-poster.jpg",
]


def load_canonical_registry() -> dict:
    raw = json.loads(REGISTRY_PATH.read_text(encoding="utf-8"))
    if not isinstance(raw, dict) or len(raw) != 522:
        raise SystemExit(
            f"expected 522 tools in {REGISTRY_PATH.relative_to(ROOT)}, got {len(raw)}"
        )
    out = {}
    for slug in sorted(raw):
        meta = raw[slug]
        out[slug] = {
            "name": meta["name"],
            "category": meta["category"],
            "categories": meta.get("categories") or [meta["category"]],
            "description": meta["description"],
            "steps": meta.get("steps", []),
            "faq": meta.get("faq", []),
        }
    return out


def sync() -> None:
    payload = load_canonical_registry()
    SITE_DATA_PATH.parent.mkdir(parents=True, exist_ok=True)
    SITE_DATA_PATH.write_text(
        json.dumps(payload, ensure_ascii=False, separators=(",", ":")) + "\n",
        encoding="utf-8",
    )
    nojekyll = SITE_DIR / ".nojekyll"
    nojekyll.parent.mkdir(parents=True, exist_ok=True)
    if not nojekyll.exists():
        nojekyll.write_text("", encoding="utf-8")
    print(f"synced: {len(payload)} tools -> {SITE_DATA_PATH.relative_to(ROOT)}")


def verify() -> None:
    errors: list[str] = []
    expected = load_canonical_registry()

    for path in REQUIRED_FILES:
        rel = path.relative_to(ROOT)
        if not path.exists():
            errors.append(f"missing required site file: {rel}")
        elif path.name != ".nojekyll" and path.stat().st_size == 0:
            errors.append(f"empty required site file: {rel}")

    if SITE_DATA_PATH.exists():
        try:
            actual = json.loads(SITE_DATA_PATH.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            errors.append(f"invalid JSON in site/data/tools.json: {exc}")
        else:
            if actual != expected:
                errors.append(
                    "site/data/tools.json differs from docs/registry/tools.json; run python3 scripts/build_site.py"
                )

    for png in sorted((SITE_DIR / "assets").glob("*.png")) if (SITE_DIR / "assets").exists() else []:
        header = png.read_bytes()[:8]
        if header != b"\x89PNG\r\n\x1a\n":
            errors.append(f"invalid PNG signature: {png.relative_to(ROOT)}")

    for jpg in sorted((SITE_DIR / "assets").glob("*.jpg")) if (SITE_DIR / "assets").exists() else []:
        if jpg.read_bytes()[:3] != b"\xff\xd8\xff":
            errors.append(f"invalid JPEG signature: {jpg.relative_to(ROOT)}")

    for mp4 in sorted((SITE_DIR / "assets").glob("*.mp4")) if (SITE_DIR / "assets").exists() else []:
        data = mp4.read_bytes()[:12]
        if len(data) < 12 or data[4:8] != b"ftyp":
            errors.append(f"invalid MP4 signature: {mp4.relative_to(ROOT)}")

    if errors:
        print("\n".join(errors), file=sys.stderr)
        raise SystemExit(1)

    print(
        f"ok: site bundle verified ({len(expected)} tools, {len(REQUIRED_FILES)} required files)"
    )


def main() -> None:
    if "--verify" in sys.argv[1:]:
        verify()
    else:
        sync()


if __name__ == "__main__":
    main()
