#!/usr/bin/env python3
"""Generate clean Omni Utility (Infinite Agent Labs) tool plans, category plans, and index."""
from __future__ import annotations

import json
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REG = json.loads((ROOT / "docs/registry/tools.json").read_text(encoding="utf-8"))
PLANS = ROOT / "docs/plans"
CAT_DIR = PLANS / "categories"
TOOL_DIR = PLANS / "tools"

CATEGORY_LABELS = {
    "image": "Hình ảnh",
    "pdf": "PDF",
    "data": "Dữ liệu",
    "developer": "Lập trình",
    "text": "Văn bản",
    "design": "Thiết kế",
    "file": "Tệp & Lưu trữ",
    "utilities": "Tiện ích",
    "business": "Kinh doanh",
    "social": "Mạng xã hội",
    "media": "Đa phương tiện",
    "security": "Bảo mật",
}

EXAMPLE_INPUTS = {
    "http-request": '{"url":"https://example.com","method":"GET"}',
    "pro-qr-generator": '{"url":"https://infiniteagentlabs.com","preset":"adobe-modern","logo_icon":"star","frame":"bottom-banner","frame_text":"QUÉT MÃ NGAY","formats":["svg","png"]}',
}


def main() -> None:
    by_cat: dict[str, list[tuple[str, dict]]] = defaultdict(list)
    for slug, meta in sorted(REG.items()):
        for c in meta.get("categories") or [meta["category"]]:
            by_cat[c].append((slug, meta))

    # Write 522 tool plans under docs/plans/tools/<primary_category>/<slug>.md
    for slug, meta in sorted(REG.items()):
        cat = meta["category"]
        cat_label = CATEGORY_LABELS.get(cat, cat)
        out_dir = TOOL_DIR / cat
        out_dir.mkdir(parents=True, exist_ok=True)
        field_name = slug.replace("-", "_")
        lines = [
            f"# {meta['name']} (`{slug}`)",
            "",
            "> Omni Utility — A product designed by Infinite Agent Labs.",
            "",
            f"- **Danh mục chính:** [{cat_label}](../../categories/{cat}.md) (`{cat}`)",
            f"- **GAP field:** `{field_name}`",
            f"- **Mô tả:** {meta['description']}",
            "",
            "## Cách sử dụng",
            "",
            "```bash",
            f"omni-utility describe {slug}",
            f"omni-utility run {slug} --input '{EXAMPLE_INPUTS.get(slug, '{}')}' --out ./out",
            "```",
            "",
            "## Quy trình xử lý",
            "",
        ]
        for idx, step in enumerate(meta.get("steps", []), 1):
            lines.append(f"{idx}. {step}")
        lines.extend(["", "## Câu hỏi thường gặp", ""])
        for q, a in meta.get("faq", []):
            lines.append(f"- **{q}** {a}")
        lines.append("")
        (out_dir / f"{slug}.md").write_text("\n".join(lines), encoding="utf-8")

    # Write 12 category plans
    CAT_DIR.mkdir(parents=True, exist_ok=True)
    for cat, items in sorted(by_cat.items()):
        cat_label = CATEGORY_LABELS.get(cat, cat)
        lines = [
            f"# Danh mục: {cat_label} (`{cat}`)",
            "",
            f"Tổng số lượt gắn công cụ: **{len(items)}** (Omni Utility — Infinite Agent Labs).",
            "",
            "| Slug | Tên | GAP field |",
            "|---|---|---|",
        ]
        for slug, meta in items:
            primary = meta["category"]
            lines.append(
                f"| [{slug}](../tools/{primary}/{slug}.md) | {meta['name']} | `{slug.replace('-', '_')}` |"
            )
        lines.append("")
        (CAT_DIR / f"{cat}.md").write_text("\n".join(lines), encoding="utf-8")

    # Write clean docs/plans/index.md preserving core & GAP milestone plans
    index_lines = [
        "# Plan index — Omni Utility (Infinite Agent Labs)",
        "",
        "- [Master plan](00-master-plan.md)",
        "- [Kiến trúc](01-architecture.md)",
        "- [GAP integration](02-gap-integration.md)",
        "- [AI Agent](03-agent.md)",
        "- [Kiểm thử](04-verification.md)",
        "- [Trạng thái thi công](05-implementation-status.md)",
        "- [Coverage](06-coverage.md)",
        "- [GAP v1.3.0](07-gap-v1.3.0.md)",
        "- [Ollama / System-1](08-ollama-system1.md)",
        "- [GAP v1.4.0](19-gap-v1.4.0.md)",
        "- [GAP v1.4.1](20-gap-v1.4.1.md)",
        "- [GAP v1.5.0](21-gap-v1.5.0.md)",
        "- [GAP v1.5.1](22-gap-v1.5.1.md)",
        "- [GAP v2.0.1](23-gap-v2.0.1.md)",
        "- [Registry JSON](../registry/tools.json)",
        "",
        "## Danh mục",
        "",
    ]
    for cat, items in sorted(by_cat.items()):
        cat_label = CATEGORY_LABELS.get(cat, cat)
        index_lines.append(f"- [{cat_label}](categories/{cat}.md) — {len(items)} lượt gắn")
    index_lines.append("")
    (PLANS / "index.md").write_text("\n".join(index_lines), encoding="utf-8")

    print(f"Generated {len(REG)} tool plans, {len(by_cat)} category plans, and docs/plans/index.md.")


if __name__ == "__main__":
    main()
