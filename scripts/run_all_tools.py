#!/usr/bin/env python3
"""Run every registered Omni Utility tool (Infinite Agent Labs) with a generated valid-ish input and with {}.

Writes:
  docs/reports/522-tool-selftest.json
  docs/reports/522-tool-selftest.csv
  docs/reports/522-tool-selftest.md
"""
from __future__ import annotations

import base64
import csv
import io
import json
import os
import re
import shutil
import struct
import subprocess
import tempfile
import time
import zipfile
from collections import Counter, defaultdict
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
_RELEASE_CLI = ROOT / "target/release/omni-utility"
_DEBUG_CLI = ROOT / "target/debug/omni-utility"
CLI = _RELEASE_CLI if _RELEASE_CLI.exists() else _DEBUG_CLI
REG = json.loads((ROOT / "docs/registry/tools.json").read_text(encoding="utf-8"))
REPORT_DIR = ROOT / "docs/reports"
REPORT_DIR.mkdir(parents=True, exist_ok=True)


def b64(data: bytes | str) -> str:
    if isinstance(data, str):
        data = data.encode()
    return base64.b64encode(data).decode()


def minimal_pdf(text: str = "Hello PDF") -> bytes:
    objs = []
    objs.append(b"<< /Type /Catalog /Pages 2 0 R >>")
    objs.append(b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    objs.append(b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>")
    stream = f"BT /F1 24 Tf 72 720 Td ({text}) Tj ET".encode()
    objs.append(b"<< /Length " + str(len(stream)).encode() + b" >>\nstream\n" + stream + b"\nendstream")
    objs.append(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    out = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets = [0]
    for i, obj in enumerate(objs, 1):
        offsets.append(len(out))
        out += f"{i} 0 obj\n".encode() + obj + b"\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(objs)+1}\n".encode()
    out += b"0000000000 65535 f \n"
    for off in offsets[1:]:
        out += f"{off:010d} 00000 n \n".encode()
    out += b"trailer\n<< /Size " + str(len(objs) + 1).encode() + b" /Root 1 0 R >>\nstartxref\n" + str(xref).encode() + b"\n%%EOF\n"
    return bytes(out)


def minimal_wav() -> bytes:
    rate = 8000
    n = 800
    samples = b"".join(struct.pack("<h", int(8000 * 0.2 * __import__("math").sin(2 * 3.141592653589793 * 440 * i / rate))) for i in range(n))
    data = b"RIFF" + struct.pack("<I", 36 + len(samples)) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, rate, rate * 2, 2, 16) + b"data" + struct.pack("<I", len(samples)) + samples
    return data


def minimal_zip(files: dict[str, bytes]) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in files.items():
            z.writestr(name, data)
    return buf.getvalue()


def run_cli(slug: str, payload: dict, work: Path, tag: str) -> dict:
    inp = work / f"{slug}.{tag}.json"
    out = work / f"{slug}.{tag}.out"
    out.mkdir(exist_ok=True)
    inp.write_text(json.dumps(payload, ensure_ascii=False))
    start = time.perf_counter()
    try:
        proc = subprocess.run(
            [str(CLI), "run", slug, "--in", str(inp), "--out", str(out)],
            capture_output=True, text=True, timeout=90,
        )
        elapsed = (time.perf_counter() - start) * 1000
        stdout, stderr, code = proc.stdout, proc.stderr, proc.returncode
    except subprocess.TimeoutExpired:
        return {"ok": False, "code": "TIMEOUT", "message": "exceeded 90s", "ms": 90000, "artifacts": 0}
    result = None
    if stdout.strip():
        try:
            result = json.loads(stdout)
        except Exception:
            result = None
    err = None
    if result is None:
        err = parse_error(stderr)
    if code == 0 and result is not None:
        arts = len(re.findall(r"artifact .* -> ", stderr))
        return {"ok": True, "code": "OK", "message": "", "ms": round(elapsed, 2), "artifacts": arts}
    if err:
        return {"ok": False, "code": err.get("code", "ERROR"), "message": err.get("message", ""), "ms": round(elapsed, 2), "artifacts": 0}
    return {"ok": False, "code": "ERROR", "message": (stderr or stdout).strip()[-300:], "ms": round(elapsed, 2), "artifacts": 0}


def parse_error(text: str):
    dec = json.JSONDecoder()
    for i, ch in enumerate(text):
        if ch == "{":
            try:
                obj, _ = dec.raw_decode(text[i:])
                if isinstance(obj, dict) and "code" in obj:
                    return obj
            except Exception:
                continue
    return None


def make_fixtures(work: Path) -> dict:
    fx = {}
    fixture_payloads = {
        "png": ("placeholder-image-generator", {"width": 96, "height": 64}),
        "pdf": ("text-to-pdf", {"text": "Hello PDF"}),
        "wav": ("tone-generator", {"frequency": 440, "duration": 0.1}),
        "qr": ("qr-generator", {"text": "https://example.com", "size": 128}),
        "gif": ("images-to-gif", {"files": []}),
    }
    pdf = minimal_pdf()
    fx["pdf"] = b64(pdf)
    fx["wav"] = b64(minimal_wav())
    fx["zip"] = b64(minimal_zip({"a.txt": b"hello", "b.txt": b"world"}))
    fx["gif"] = "R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw=="
    fx["svg"] = '<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="64" height="64" fill="#0f766e"/></svg>'
    png = run_cli("placeholder-image-generator", {"width": 96, "height": 64, "base64": True}, work, "fixture-png")
    # The CLI writes artifacts; read the generated PNG directly instead of parsing JSON.
    p = work / "placeholder-image-generator.fixture-png.out" / "placeholder.png"
    if p.exists():
        fx["png"] = b64(p.read_bytes())
    else:
        fx["png"] = b64(b"")
    # Genuine 32x32 ftypavif AV1 image encoded with SVT-AV1 so avif-sang-* always exercises real AVIF decode
    fx["avif"] = "AAAAIGZ0eXBhdmlmAAAAAGF2aWZtaWYxbWlhZk1BMUIAAAD5bWV0YQAAAAAAAAAvaGRscgAAAAAAAAAAcGljdAAAAAAAAAAAAAAAAFBpY3R1cmVIYW5kbGVyAAAAAA5waXRtAAAAAAABAAAAHmlsb2MAAAAARAAAAQABAAAAAQAAASEAAAAjAAAAKGlpbmYAAAAAAAEAAAAaaW5mZQIAAAAAAQAAYXYwMUNvbG9yAAAAAGppcHJwAAAAS2lwY28AAAAUaXNwZQAAAAAAAAAgAAAAIAAAABBwaXhpAAAAAAMICAgAAAAMYXYxQ4EADAAAAAATY29scm5jbHgAAgACAAIAAAAAF2lwbWEAAAAAAAAAAQABBAECgwQAAAArbWRhdAoKAgAABVE/8avkATIVEACXgBBAggAAEAAp0h01GHT+CVVc"
    fx["enc_text"] = call_for_text("encrypt-text", {"text": "secret", "password": "test-password"}, work, "enc-text")
    fx["enc_file"] = call_for_artifact("encrypt-file", {"file_base64": b64("hello"), "filename": "hello.txt", "password": "test-password"}, work, "enc-file") or b""
    fx["mp4"] = ""
    if shutil.which("ffmpeg"):
        mp4_path = work / "sample.mp4"
        try:
            res_vid = subprocess.run(
                [
                    "ffmpeg", "-y", "-v", "error",
                    "-f", "lavfi", "-i", "color=c=teal:s=64x48:d=0.4",
                    "-f", "lavfi", "-i", "sine=f=440:d=0.4",
                    "-pix_fmt", "yuv420p", "-shortest", str(mp4_path),
                ],
                capture_output=True, timeout=30,
            )
            if res_vid.returncode == 0 and mp4_path.exists():
                fx["mp4"] = b64(mp4_path.read_bytes())
        except Exception:
            fx["mp4"] = ""
    fx["enc_pdf"] = b64(call_for_artifact("protect-pdf", {"file_base64": fx["pdf"], "password": "test-password"}, work, "enc-pdf") or b"")
    if not fx["enc_pdf"]:
        big = call_for_artifact("text-to-pdf", {"text": "Hello PDF"}, work, "big-pdf")
        fx["enc_pdf"] = b64(call_for_artifact("protect-pdf", {"file_base64": b64(big or b""), "password": "test-password"}, work, "enc-pdf2") or b"")
    fx["qr"] = b64(call_for_artifact("qr-generator", {"text": "https://example.com", "size": 128}, work, "qr") or b"")
    fx["docx"] = b64(minimal_zip({"word/document.xml": b'<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Hello DOCX</w:t></w:r></w:p></w:body></w:document>'}))
    fx["pptx"] = b64(minimal_zip({"ppt/slides/slide1.xml": b'<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>Hello PPTX</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>'}))
    font = ROOT / "assets/fonts/NotoSans.ttf"
    fx["font"] = b64(font.read_bytes()) if font.exists() else ""
    return fx


def call_for_text(slug: str, payload: dict, work: Path, tag: str):
    inp = work / f"fixture-{tag}.json"
    inp.write_text(json.dumps(payload, ensure_ascii=False))
    proc = subprocess.run([str(CLI), "run", slug, "--in", str(inp)], capture_output=True, text=True, timeout=90)
    try:
        return json.loads(proc.stdout)["text"]
    except Exception:
        return ""


def call_for_artifact(slug: str, payload: dict, work: Path, tag: str):
    out = work / f"fixture-{tag}.out"
    out.mkdir(exist_ok=True)
    inp = work / f"fixture-{tag}.json"
    inp.write_text(json.dumps(payload, ensure_ascii=False))
    subprocess.run([str(CLI), "run", slug, "--in", str(inp), "--out", str(out)], capture_output=True, text=True, timeout=90)
    files = sorted(out.glob("*"))
    return files[0].read_bytes() if files else None


IMAGE_SLUGS = {
    "compress-image", "convert-image-format", "resize-image", "annotate-image", "add-text-to-image",
    "meme-generator", "watermark-image", "redact-image", "screenshot-studio", "macos-window-frame",
    "windows-window-frame", "browser-mockup", "phone-mockup", "laptop-mockup", "favicon-generator",
    "app-icon-generator", "image-to-ico", "image-metadata-viewer", "remove-image-metadata", "image-dimensions-viewer",
    "image-viewer", "compare-images", "extract-image-palette", "image-color-picker", "extract-signature",
    "image-editor", "avif-to-jpg", "avif-to-png", "bmp-to-png", "gif-to-png", "jpg-to-png",
    "jpg-to-webp", "png-to-jpg", "png-to-webp", "webp-to-jpg", "webp-to-png", "image-effects",
    "image-filters", "grayscale-image", "sepia-image", "invert-image-colors", "blur-image", "sharpen-image", "emboss-image",
    "edge-detect-image", "posterize-image", "solarize-image", "threshold-image", "duotone-image",
    "hue-rotate-image", "gamma-adjust-image", "vignette-image", "film-grain-image", "pixelate-image",
    "halftone-image", "pencil-sketch-image", "tint-image", "simulate-image-colorblindness", "crop-image", "circle-crop-image",
    "rotate-image", "flip-image", "round-image-corners", "add-image-border", "remove-image-background", "chroma-key-image", "remove-white-background",
    "optimize-web-image", "colorblindness-simulator", "webcam-capture", "code-snapshot", "images-to-pdf",
    "instagram-post-image", "instagram-story-image", "x-post-image", "x-banner-image", "linkedin-post-image",
    "linkedin-banner-image", "youtube-thumbnail", "youtube-channel-banner", "social-image-designer",
    "social-image-resizer", "avatar-generator", "og-image-generator", "image-to-ascii",
    "image-to-base64", "split-image-grid", "contact-sheet-generator", "sprite-sheet-generator",
}
PDF_SLUGS = {
    "merge-pdf", "split-pdf", "manage-pdf-pages", "reorder-pdf-pages", "delete-pdf-pages", "extract-pdf-pages",
    "rotate-pdf-pages", "reverse-pdf-pages", "duplicate-pdf-pages", "split-pdf-odd-even",
    "remove-blank-pdf-pages", "interleave-pdf-pages", "compress-pdf", "compare-pdf", "edit-pdf", "annotate-pdf",
    "sign-pdf", "redact-pdf", "protect-pdf", "unlock-pdf", "restrict-pdf-permissions",
    "change-pdf-password", "remove-pdf-metadata", "flatten-pdf", "count-pdf-pages", "pdf-page-dimensions",
    "pdf-version-checker", "pdf-structure-inspector", "pdf-font-inspector", "pdf-size-analyzer", "pdf-object-inspector",
    "pdf-color-inspector", "pdf-attachments", "pdf-to-jpg", "pdf-to-png", "pdf-to-webp",
    "snapshot-pdf-page", "extract-pdf-images", "pdf-to-text", "pdf-to-html", "count-pdf-words",
    "number-pdf-pages", "pdf-header-footer", "pdf-bates-numbering", "pdf-date-stamp",
    "watermark-pdf", "crop-pdf-margins", "resize-pdf-pages", "add-pdf-margins", "pdf-nup-layout",
    "pdf-booklet-imposition", "pdf-toolkit", "pdf-reader", "pdf-presenter", "pdf-to-images",
}


def sample_input(slug: str, meta: dict, fx: dict) -> dict:
    category = meta["category"]
    engine = meta.get("engine") or ""
    inp = {
        "text": "Hello world! This is a test 123.",
        "json": '{"a":1,"b":[2,3]}',
        "csv": "name,value\nAlice,1\nBob,2",
        "value": 10, "a": 12, "b": 8, "c": 3, "n": 5, "x": 100, "y": 50,
        "from": "m", "to": "cm", "group": "length",
        "width": 64, "height": 48, "size": 64, "quality": 80, "format": "png",
        "svg": fx["svg"], "cron": "*/5 * * * *", "password": "test-password",
        "secret": "JBSWY3DPEHPK3PXP", "url": "https://example.com/?utm_source=x&a=1",
        "query": "pdf", "items": [{"name": "A", "qty": 1, "price": 1000}],
        "files": [{"name": "a.txt", "file_base64": b64("hello")}],
        "pages": [1], "start": "2026-01-01", "end": "2026-01-02", "date": "2026-01-01",
        "timestamp": 1700000000, "expression": "1+2*3", "regex": "[a-z]+", "pattern": "[a-z]+",
        "algo": "sha256", "color": "#0f766e", "foreground": "#000000", "background": "#ffffff",
        "amount": 1000000, "rate": 10, "months": 12, "years": 2, "principal": 10000000,
        "numbers": "1 2 3 4 5", "columns": ["a"], "separator": ",", "column": "a",
        "left": b64("hello"), "right": b64("hello"), "left_json": {"a": 1}, "right_json": {"a": 2},
        "page": 1, "x": 0, "y": 0, "scale": 1.0, "seed": 7, "limit": 10,
    }
    if slug in IMAGE_SLUGS:
        inp.pop("files", None)
        inp["file_base64"] = fx["avif"] if slug in {"avif-to-jpg", "avif-to-png"} else fx["png"]
    if slug in PDF_SLUGS:
        inp.pop("files", None)
        inp["file_base64"] = fx["pdf"]
        inp["pages"] = [1]
    if slug in {"pdf-to-jpg", "pdf-to-png", "pdf-to-webp", "snapshot-pdf-page", "pdf-to-images"}:
        inp["dpi"] = 72
    if slug in {"compare-pdf"}:
        inp["left"] = fx["pdf"]
        inp["right"] = fx["pdf"]
    if slug in {"merge-pdf", "interleave-pdf-pages"}:
        inp["files"] = [{"name": "a.pdf", "file_base64": fx["pdf"]}, {"name": "b.pdf", "file_base64": fx["pdf"]}]
    if slug in {"merge-images", "stitch-images-horizontal", "stitch-images-vertical", "contact-sheet-generator", "sprite-sheet-generator"}:
        inp["files"] = [{"name": "a.png", "file_base64": fx["png"]}, {"name": "b.png", "file_base64": fx["png"]}]
    if slug in {"batch-crop-images", "batch-resize-images", "batch-rotate-images", "transform-image", "batch-image-processor"}:
        inp["files"] = [{"name": "a.png", "file_base64": fx["png"]}]
    if slug in {"images-to-gif"}:
        inp["files"] = [{"name": "a.png", "file_base64": fx["png"]}, {"name": "b.png", "file_base64": fx["png"]}]
    if slug in {"extract-gif-frames"}:
        inp["file_base64"] = fx["gif"]
    if slug in {"qr-barcode-scanner"}:
        inp["file_base64"] = fx["qr"]
    if slug in {"images-to-pdf"}:
        inp["files"] = [{"name": "a.png", "file_base64": fx["png"]}]
    if slug in {"create-zip"}:
        inp["files"] = [{"name": "a.txt", "file_base64": b64("hello")}, {"name": "b.txt", "file_base64": b64("world")}]
    if slug in {"list-zip-contents", "extract-zip"}:
        inp["file_base64"] = fx["zip"]
    if slug in {"file-hash-calculator", "hex-viewer", "mime-type-lookup", "detect-file-type", "inspect-file", "image-exif-viewer", "remove-image-exif", "encrypt-file", "decrypt-file"}:
        inp["file_base64"] = fx["png"] if slug in {"image-exif-viewer", "remove-image-exif"} else b64("hello")
    if slug == "decrypt-file":
        inp["file_base64"] = b64(fx["enc_file"]) if fx.get("enc_file") else b64(fx["enc_text"])
    if slug in {"passphrase-generator", "pin-generator", "password-generator"}:
        inp["count"] = 2
    if slug in {"ean-barcode-generator", "upc-barcode-generator"}:
        inp["text"] = "123456789012"
    if slug in {"barcode-generator", "qr-generator"}:
        inp["text"] = "https://example.com"
    if slug == "pro-qr-generator":
        inp.update({
            "url": "https://infiniteagentlabs.com",
            "preset": "adobe-modern",
            "dot_style": "fluid",
            "marker_border": "leaf",
            "marker_center": "circle",
            "logo_icon": "star",
            "frame": "bottom-banner",
            "frame_text": "SCAN ME",
            "size": 512,
            "formats": ["all"],
        })
    if slug == "barcode-generator":
        inp["format"] = "CODE128"
    if slug == "vietqr":
        inp.update({"bank_bin": "970436", "account": "123456789", "amount": "50000", "message": "test"})
    if slug in {"base64-decode"}:
        inp["text"] = "aGVsbG8gd29ybGQ="
    if slug in {"base32-encode"}:
        inp["text"] = "JBSWY3DP"
    if slug in {"hex-to-text"}:
        inp["text"] = "68656c6c6f"
    if slug in {"text-binary-converter"}:
        inp["text"] = "hello"
    if slug in {"text-octal-converter"}:
        inp["text"] = "hello"
    if slug in {"url-decode"}:
        inp["text"] = "hello%20world"
    if slug in {"html-entity-decode"}:
        inp["text"] = "&lt;b&gt;hi&lt;/b&gt;"
    if slug in {"unicode-escape"}:
        inp["text"] = r"\u0041\u0042"
    if slug in {"decrypt-text"}:
        inp["text"] = fx["enc_text"]
    if slug in {"compare-text", "compare-markdown", "text-diff", "compare-json"}:
        inp["left"] = "line one\nline two"
        inp["right"] = "line one\nline three"
    if slug in {"compare-json"}:
        inp["left"] = {"a": 1, "b": [2]}
        inp["right"] = {"a": 1, "b": [3]}
    if slug in {"compare-files"}:
        inp["left"] = b64("hello")
        inp["right"] = b64("world")
    if slug in {"jwt-decode", "jwt-security-checker"}:
        inp["token"] = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ4In0.abc"
    if slug in {"jwt-generator"}:
        inp["secret"] = "secret"
        inp["claims"] = {"sub": "x"}
    if slug in {"protect-pdf", "restrict-pdf-permissions", "change-pdf-password"}:
        inp["password"] = "test-password"
    if slug == "change-pdf-password":
        inp["new_password"] = "new-test-password"
    if slug == "unlock-pdf":
        inp["file_base64"] = fx["enc_pdf"]
        inp["password"] = "test-password"
    if slug in {"word-to-pdf"}:
        inp["file_base64"] = fx["docx"]
    if slug in {"powerpoint-to-pdf"}:
        inp["file_base64"] = fx["pptx"]
    if slug in {"font-inspector", "font-pairing"}:
        inp["file_base64"] = fx["font"]
    if slug in {"javascript-runner", "web-playground"}:
        inp["text"] = "console.log(1+1)"
    if slug == "keyboard-tester":
        inp.update({"key": "Enter", "code": "Enter"})
    if slug == "http-request":
        inp.update({"url": "http://127.0.0.1:37712/healthz", "method": "GET"})
    if slug in {"voice-recorder"}:
        inp["file_base64"] = fx["wav"]
    if slug in {"webcam-recorder", "screen-recorder", "extract-video-frames", "video-thumbnail"}:
        inp["frames"] = [fx["png"], fx["png"]]
    if slug in {"extract-video-frames", "video-thumbnail"} and fx.get("mp4"):
        inp["file_base64"] = fx["mp4"]
    if slug in {"audio-info", "audio-waveform-image", "audio-spectrogram"}:
        inp["file_base64"] = fx["wav"]
    if slug in {"pixel-art-drawer"}:
        inp["grid"] = [["#000000", "#ffffff"], ["#ff0000", "#00ff00"]]
        inp["scale"] = 8
    if slug in {"social-image-designer", "social-image-resizer", "avatar-generator"}:
        inp["file_base64"] = fx["png"]
        inp["width"] = 200
        inp["height"] = 200
    if slug in {"placeholder-image-generator", "svg-pattern-generator", "css-pattern-background", "mesh-gradient-generator", "gradient-wallpaper-generator", "noise-texture-generator"}:
        inp["width"] = 120
        inp["height"] = 80
    if slug in {"http-status-lookup"}:
        inp["code"] = 404
    if slug in {"http-header-lookup"}:
        inp["header"] = "content-type"
    if slug in {"analyze-storage-size", "find-duplicate-files"}:
        inp["files"] = [{"name": "a.txt", "file_base64": b64("hello")}, {"name": "b.txt", "file_base64": b64("hello")}]
    if slug == "batch-rename-files":
        inp["names"] = ["a.txt", "b.txt"]
    if slug == "directory-tree-viewer":
        inp["paths"] = ["a/b.txt", "a/c.txt", "d/e.txt"]
    if slug in {"placeholder-image-generator"}:
        inp["text"] = "120x80"
    if slug in {"compare-images", "compare-files"}:
        inp["left"] = fx["png"] if slug == "compare-images" else b64("hello")
        inp["right"] = fx["png"] if slug == "compare-images" else b64("world")
    if slug == "unlock-pdf":
        inp["file_base64"] = fx["enc_pdf"]
    if slug in {"decrypt-file"}:
        inp["file_base64"] = b64(fx["enc_file"]) if fx.get("enc_file") else b64(fx["enc_text"])
    if slug in {"decrypt-text"}:
        inp["text"] = fx["enc_text"]
    if slug in {"json-to-csv", "json-to-sql", "json-to-typescript"}:
        inp["json"] = '[{"a":1},{"a":2}]'
    if slug in {"merge-csv-columns"}:
        inp["columns"] = ["name"]
    if slug in {"split-csv-column"}:
        inp["column"] = "name"
    if slug in {"semver-parser", "compare-semver"}:
        inp.update({"version": "1.2.3", "a": "1.2.3", "b": "1.3.0"})
    if slug in {"curl-converter", "curl-generator", "fetch-code-generator", "axios-code-generator", "httpie-generator"}:
        inp.update({"url": "https://example.com/api", "method": "GET", "headers": {"Accept": "application/json"}})
    if slug in {"ip-address-converter", "ip-range-to-cidr", "ipv6-calculator", "ipv4-subnet-calculator", "cidr-splitter"}:
        inp.update({"ip": "192.168.1.10", "cidr": "192.168.1.0/24", "parts": 4})
    if slug == "ip-range-to-cidr":
        inp.update({"start": "192.168.1.0", "end": "192.168.1.255"})
    if slug in {"number-base-converter"}:
        inp.update({"value": "10", "from": 10})
    if slug in {"chmod-calculator"}:
        inp["mode"] = "755"
    if slug in {"time-add-subtract"}:
        inp["time"] = "10:30"
        inp["minutes"] = 30
    if slug in {"timezone-converter"}:
        inp.update({"datetime": "2026-01-01 10:00:00", "from": "Asia/Ho_Chi_Minh", "to": "UTC"})
    if slug in {"random-wheel"}:
        inp["items"] = ["A", "B", "C"]
    if slug in {"compare-unit-price"}:
        inp["items"] = [{"name": "Small pack", "qty": 2, "price": 100}, {"name": "Large pack", "qty": 3, "price": 120}]
    if slug == "roman-numeral-converter":
        inp["text"] = "2026"
    if slug == "bmi-calculator":
        inp.update({"weight": 65, "height": 170})
    if slug == "css-grid-calculator":
        inp.update({"width": 1200, "columns": 12, "gutter": 24, "margin": 16})
    if slug in {"logarithm-calculator"}:
        inp.update({"x": 100, "base": 10})
    if slug in {"profit-margin-calculator"}:
        inp.update({"revenue": 1000, "cost": 600})
    if slug in {"break-even-calculator"}:
        inp.update({"fixed": 1000, "price": 10, "variable": 6})
    if slug in {"cpc-calculator"}:
        inp["clicks"] = 100
    if slug in {"cpm-calculator", "ctr-calculator"}:
        inp["impressions"] = 10000
        inp["clicks"] = 100
    if slug in {"conversion-rate-calculator"}:
        inp.update({"conversions": 10, "visitors": 1000})
    if slug in {"roas-calculator"}:
        inp.update({"revenue": 1000, "spend": 200})
    if slug in {"markup-calculator"}:
        inp.update({"cost": 100, "price": 150})
    if slug in {"roi-calculator"}:
        inp.update({"cost": 100, "gain": 150})
    if slug in {"cagr-calculator"}:
        inp.update({"start": 100, "end": 200, "years": 3})
    if slug in {"running-pace-calculator"}:
        inp.update({"distance": 5, "minutes": 25})
    if slug in {"weighted-average-calculator"}:
        inp.update({"values": [1, 2, 3], "weights": [1, 1, 1]})
    if slug in {"percentage-change-calculator"}:
        inp.update({"old": 100, "new": 120})
    if slug in {"profit-margin-calculator"}:
        inp.update({"revenue": 1000, "cost": 600})
    if slug in {"ean-barcode-generator"}:
        inp["text"] = "4006381333931"
        inp["format"] = "EAN13"
    if slug in {"upc-barcode-generator"}:
        inp["text"] = "036000291452"
        inp["format"] = "UPCA"
    if slug in {"unescape-json-string"}:
        inp["text"] = "hello"
    if slug in {"length-converter"}:
        inp.update({"from": "m", "to": "cm"})
    if slug in {"mass-converter"}:
        inp.update({"from": "kg", "to": "g"})
    if slug in {"area-converter"}:
        inp.update({"from": "m2", "to": "cm2"})
    if slug in {"volume-converter"}:
        inp.update({"from": "l", "to": "ml"})
    if slug in {"speed-converter"}:
        inp.update({"from": "kmh", "to": "mps"})
    if slug in {"temperature-converter"}:
        inp.update({"from": "c", "to": "f"})
    if slug in {"data-size-converter"}:
        inp.update({"from": "mib", "to": "mb"})
    return inp


def classify(slug: str, valid: dict, empty: dict) -> str:
    if valid.get("code") == "TIMEOUT":
        return "TIMEOUT"
    if slug == "http-request":
        if valid.get("code") == "NETWORK_DENIED":
            return "PASS"
        return "FAIL"
    if not valid.get("ok"):
        code = valid.get("code", "")
        if code in {"INVALID_ARGUMENT", "NOT_FOUND"}:
            return "NEEDS_INPUT"
        if code in {"UNSUPPORTED_FORMAT", "UNSUPPORTED_CODEC"}:
            return "UNSUPPORTED"
        return "FAIL"
    return "PASS"


def main():
    if not CLI.exists():
        raise SystemExit(f"missing {CLI}; run cargo build --release -p omni-utility-cli first")
    total_tools = len(REG)
    report_stem = f"{total_tools}-tool-selftest"
    with tempfile.TemporaryDirectory(prefix="omni-utility-selftest-") as tmp:
        work = Path(tmp)
        print(f"using binary: {CLI.relative_to(ROOT)}")
        print("building fixtures...")
        fx = make_fixtures(work)
        print(f"fixtures: png={len(fx.get('png',''))} pdf={len(fx['pdf'])} wav={len(fx['wav'])}")
        rows = []
        for i, (slug, meta) in enumerate(sorted(REG.items()), 1):
            valid_in = sample_input(slug, meta, fx)
            valid = run_cli(slug, valid_in, work, "valid")
            empty = run_cli(slug, {}, work, "empty")
            status = classify(slug, valid, empty)
            message = valid.get("message", "")
            ok_flag = valid.get("ok", False)
            if slug == "http-request":
                if valid.get("code") == "NETWORK_DENIED":
                    ok_flag = True
                    message = f"expected SSRF block (NETWORK_DENIED): {message}"
                elif ok_flag:
                    ok_flag = False
                    message = "SSRF loopback probe was unexpectedly allowed"
            rows.append({
                "slug": slug, "name": meta["name"], "category": meta["category"],
                "engine": meta.get("engine") or "legacy",
                "status": status, "ok": ok_flag,
                "code": valid.get("code", ""), "message": message,
                "ms": valid.get("ms", 0), "artifacts": valid.get("artifacts", 0),
                "empty_code": empty.get("code", ""), "empty_ok": empty.get("ok", False),
            })
            if i % 25 == 0:
                print(f"{i}/{total_tools} ...")

    (REPORT_DIR / f"{report_stem}.json").write_text(json.dumps(rows, ensure_ascii=False, indent=2), encoding="utf-8")
    with (REPORT_DIR / f"{report_stem}.csv").open("w", newline="", encoding="utf-8") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
        w.writeheader()
        w.writerows(rows)

    counts = Counter(r["status"] for r in rows)
    cat = defaultdict(Counter)
    for r in rows:
        cat[r["category"]][r["status"]] += 1
    failures = [r for r in rows if r["status"] in {"FAIL", "TIMEOUT"}]
    needs = [r for r in rows if r["status"] == "NEEDS_INPUT"]
    unsupported = [r for r in rows if r["status"] == "UNSUPPORTED"]

    report_date = datetime.now(timezone.utc).strftime("%Y-%m-%d")
    lines = []
    lines.append(f"# {total_tools}-Tool Selftest Report — Omni Utility (Infinite Agent Labs)\n")
    lines.append(f"Date: {report_date} · Binary: `{CLI.relative_to(ROOT)}`\n")
    lines.append("## Summary\n")
    lines.append("| Status | Tools | Meaning |")
    lines.append("|---|---:|---|")
    meaning = {
        "PASS": "Succeeded with sample input",
        "NEEDS_INPUT": "Requires specific/formatted input",
        "UNSUPPORTED": "Requires device/codec/client data",
        "FAIL": "Execution error",
        "TIMEOUT": "Exceeded 90s",
    }
    for k in ["PASS", "NEEDS_INPUT", "UNSUPPORTED", "FAIL", "TIMEOUT"]:
        lines.append(f"| {k} | {counts.get(k,0)} | {meaning[k]} |")
    lines.append(f"| **Total** | **{len(rows)}** | |\n")
    empty_ok = sum(1 for r in rows if r["empty_ok"])
    empty_err = sum(1 for r in rows if not r["empty_ok"] and r["empty_code"] not in {"INTERNAL", "ERROR", "TIMEOUT"})
    empty_bad = sum(1 for r in rows if r["empty_code"] in {"INTERNAL", "ERROR", "TIMEOUT"})
    total_ms = sum(r["ms"] for r in rows)
    total_art = sum(r["artifacts"] for r in rows)
    total_calls = 2 * len(rows)
    lines.append("## Execution Totals\n")
    lines.append("| Metric | Value |")
    lines.append("|---|---:|")
    lines.append(f"| Total measured runtime ({total_calls:,} invocations) | {total_ms/1000:.1f}s |")
    lines.append(f"| Artifacts generated | {total_art} |")
    lines.append(f"| Empty input: accepted (OK) | {empty_ok} |")
    lines.append(f"| Empty input: properly rejected (INVALID_ARGUMENT...) | {empty_err} |")
    lines.append(f"| Empty input: internal error/panic | {empty_bad} |\n")
    lines.append("## By Category\n")
    lines.append("| Category | Total | PASS | NEEDS_INPUT | UNSUPPORTED | FAIL |")
    lines.append("|---|---:|---:|---:|---:|---:|")
    for c in sorted(cat):
        x = cat[c]
        lines.append(f"| `{c}` | {sum(x.values())} | {x['PASS']} | {x['NEEDS_INPUT']} | {x['UNSUPPORTED']} | {x['FAIL']+x['TIMEOUT']} |")
    lines.append("\n## Execution Failures\n")
    if failures:
        lines.append("| Slug | Category | Error Code | Message |")
        lines.append("|---|---|---|---|")
        for r in failures:
            msg = (r["message"] or "").replace("|", "\\|")[:180]
            lines.append(f"| `{r['slug']}` | {r['category']} | `{r['code']}` | {msg} |")
    else:
        lines.append("No execution failures.")
    lines.append("\n## Tools Needing Specific Input\n")
    for r in needs:
        lines.append(f"- `{r['slug']}` — {r['code']}: {(r['message'] or '')[:160]}")
    lines.append("\n## Tools Requiring Device/Codec/Client Data\n")
    for r in unsupported:
        lines.append(f"- `{r['slug']}` — {r['code']}: {(r['message'] or '')[:160]}")
    lines.append("\n## Appendix: Per-Tool Results\n")
    lines.append("| # | Slug | Category | Status | ms | Artifacts | Code | Empty Input | Notes |")
    lines.append("|---:|---|---|---|---:|---:|---|---|---|")
    for i, r in enumerate(rows, 1):
        note = (r["message"] or "").replace("|", "\\|")[:100]
        empty = "OK" if r["empty_ok"] else r["empty_code"]
        lines.append(f"| {i} | `{r['slug']}` | {r['category']} | {r['status']} | {r['ms']} | {r['artifacts']} | {r['code']} | {empty} | {note} |")
    (REPORT_DIR / f"{report_stem}.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("summary:", dict(counts))
    print("report:", (REPORT_DIR / f"{report_stem}.md").relative_to(ROOT))


if __name__ == "__main__":
    main()
