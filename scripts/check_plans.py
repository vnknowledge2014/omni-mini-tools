#!/usr/bin/env python3
"""Validate the Omni Utility plan tree and markdown links against the registry."""
import json
import pathlib
import re
import sys

root = pathlib.Path(__file__).resolve().parents[1]
reg = json.loads((root / "docs/registry/tools.json").read_text(encoding="utf-8"))
plans = root / "docs/plans"
errors = []

if len(reg) != 521:
    errors.append(f"registry has {len(reg)} tools, expected 521")

for slug, meta in reg.items():
    path = plans / "tools" / meta["category"] / f"{slug}.md"
    if not path.exists():
        errors.append(f"missing tool plan: {path.relative_to(root)}")

for path in (root / "docs").glob("**/*.md"):
    text = path.read_text(encoding="utf-8")
    for match in re.finditer(r"\]\(([^)#]+\.md)(?:#[^)]*)?\)", text):
        target = (path.parent / match.group(1)).resolve()
        if not target.exists():
            errors.append(f"broken link in {path.relative_to(root)}: {match.group(1)}")

for name in (
    "00-master-plan.md",
    "01-architecture.md",
    "02-gap-integration.md",
    "03-agent.md",
    "04-verification.md",
    "index.md",
):
    if not (plans / name).exists():
        errors.append(f"missing plan {name}")

if errors:
    print("\n".join(errors))
    sys.exit(1)

print(
    f"ok: {len(reg)} tool plans, {len(list((plans / 'categories').glob('*.md')))} category plans"
)
