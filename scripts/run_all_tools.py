#!/usr/bin/env python3
"""Run every registered Omni Utility tool (Infinite Agent Labs) with a generated valid-ish input and with {}.

Writes:
  docs/reports/521-tool-selftest.json
  docs/reports/521-tool-selftest.csv
  docs/reports/521-tool-selftest.md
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
CLI = ROOT / "target/debug/omni-utility"
REG = json.loads((ROOT / "docs/registry/tools.json").read_text())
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
        return {"ok": False, "code": "TIMEOUT", "message": "quá 60s", "ms": 60000, "artifacts": 0}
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
        "png": ("tao-anh-gia-lap", {"width": 96, "height": 64}),
        "pdf": ("van-ban-sang-pdf", {"text": "Hello PDF"}),
        "wav": ("tao-am-tan-so", {"frequency": 440, "duration": 0.1}),
        "qr": ("ma-qr", {"text": "https://example.com", "size": 128}),
        "gif": ("tao-gif-tu-anh", {"files": []}),
    }
    pdf = minimal_pdf()
    fx["pdf"] = b64(pdf)
    fx["wav"] = b64(minimal_wav())
    fx["zip"] = b64(minimal_zip({"a.txt": b"hello", "b.txt": b"world"}))
    fx["gif"] = "R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw=="
    fx["svg"] = '<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="64" height="64" fill="#0f766e"/></svg>'
    png = run_cli("tao-anh-gia-lap", {"width": 96, "height": 64, "base64": True}, work, "fixture-png")
    # The CLI writes artifacts; read the generated PNG directly instead of parsing JSON.
    p = work / "tao-anh-gia-lap.fixture-png.out" / "placeholder.png"
    if p.exists():
        fx["png"] = b64(p.read_bytes())
    else:
        fx["png"] = b64(b"")
    # Genuine 32x32 ftypavif AV1 image encoded with SVT-AV1 so avif-sang-* always exercises real AVIF decode
    fx["avif"] = "AAAAIGZ0eXBhdmlmAAAAAGF2aWZtaWYxbWlhZk1BMUIAAAD5bWV0YQAAAAAAAAAvaGRscgAAAAAAAAAAcGljdAAAAAAAAAAAAAAAAFBpY3R1cmVIYW5kbGVyAAAAAA5waXRtAAAAAAABAAAAHmlsb2MAAAAARAAAAQABAAAAAQAAASEAAAAjAAAAKGlpbmYAAAAAAAEAAAAaaW5mZQIAAAAAAQAAYXYwMUNvbG9yAAAAAGppcHJwAAAAS2lwY28AAAAUaXNwZQAAAAAAAAAgAAAAIAAAABBwaXhpAAAAAAMICAgAAAAMYXYxQ4EADAAAAAATY29scm5jbHgAAgACAAIAAAAAF2lwbWEAAAAAAAAAAQABBAECgwQAAAArbWRhdAoKAgAABVE/8avkATIVEACXgBBAggAAEAAp0h01GHT+CVVc"
    fx["enc_text"] = call_for_text("ma-hoa-van-ban", {"text": "secret", "password": "test-password"}, work, "enc-text")
    fx["enc_file"] = call_for_artifact("ma-hoa-tep", {"file_base64": b64("hello"), "filename": "hello.txt", "password": "test-password"}, work, "enc-file") or b""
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
    fx["enc_pdf"] = b64(call_for_artifact("dat-mat-khau-pdf", {"file_base64": fx["pdf"], "password": "test-password"}, work, "enc-pdf") or b"")
    if not fx["enc_pdf"]:
        big = call_for_artifact("van-ban-sang-pdf", {"text": "Hello PDF"}, work, "big-pdf")
        fx["enc_pdf"] = b64(call_for_artifact("dat-mat-khau-pdf", {"file_base64": b64(big or b""), "password": "test-password"}, work, "enc-pdf2") or b"")
    fx["qr"] = b64(call_for_artifact("ma-qr", {"text": "https://example.com", "size": 128}, work, "qr") or b"")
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
    "nen-anh", "chuyen-dinh-dang-anh", "doi-kich-thuoc-anh", "them-chu-thich-anh", "chen-chu-vao-anh",
    "tao-anh-meme", "dong-dau-anh", "che-thong-tin-anh", "studio-anh-chup-man-hinh", "khung-cua-so-macos",
    "khung-cua-so-windows", "mockup-trinh-duyet", "mockup-dien-thoai", "mockup-laptop", "tao-favicon",
    "tao-icon-ung-dung", "anh-sang-ico", "xem-metadata-anh", "xoa-metadata-anh", "xem-kich-thuoc-anh",
    "trinh-xem-anh", "so-sanh-hai-anh", "lay-bang-mau-tu-anh", "hut-mau-tu-anh", "tach-chu-ky",
    "chinh-sua-anh", "avif-sang-jpg", "avif-sang-png", "bmp-sang-png", "gif-sang-png", "jpg-sang-png",
    "jpg-sang-webp", "png-sang-jpg", "png-sang-webp", "webp-sang-jpg", "webp-sang-png", "hieu-ung-anh",
    "bo-loc-anh", "anh-trang-den", "anh-sepia", "dao-mau-anh", "lam-mo-anh", "lam-net-anh", "anh-dap-noi",
    "tach-duong-vien-anh", "giam-mau-anh", "anh-solarize", "anh-den-trang-nguong", "anh-hai-tong-mau",
    "doi-tong-mau-anh", "chinh-gamma-anh", "hieu-ung-toi-goc", "them-hat-phim", "anh-vo-diem-anh",
    "anh-cham-in-luoi", "anh-thanh-tranh-chi", "phu-mau-anh", "mo-phong-mu-mau-anh", "cat-anh", "cat-anh-tron",
    "xoay-anh", "lat-anh", "bo-goc-anh", "khung-vien-anh", "xoa-nen-anh", "xoa-phong-xanh", "xoa-nen-trang",
    "toi-uu-anh-web", "mo-phong-mu-mau", "chup-anh-webcam", "chup-anh-ma-nguon", "anh-sang-pdf",
    "anh-bai-dang-instagram", "anh-story-instagram", "anh-bai-dang-x", "anh-bia-x", "anh-bai-dang-linkedin",
    "anh-bia-linkedin", "thumbnail-youtube", "anh-bia-kenh-youtube", "tao-anh-mang-xa-hoi",
    "doi-co-anh-mang-xa-hoi", "tao-anh-dai-dien", "tao-anh-og", "anh-sang-ascii",
    "anh-sang-base64", "cat-anh-thanh-luoi", "tao-contact-sheet", "tao-sprite-sheet",
}
PDF_SLUGS = {
    "gop-pdf", "tach-pdf", "quan-ly-trang-pdf", "sap-xep-trang-pdf", "xoa-trang-pdf", "trich-trang-pdf",
    "xoay-trang-pdf", "dao-nguoc-trang-pdf", "nhan-ban-trang-pdf", "tach-trang-chan-le-pdf",
    "xoa-trang-trong-pdf", "xen-ke-trang-pdf", "nen-pdf", "so-sanh-pdf", "chinh-sua-pdf", "chu-thich-pdf",
    "ky-ten-pdf", "che-thong-tin-pdf", "dat-mat-khau-pdf", "go-mat-khau-pdf", "gioi-han-quyen-pdf",
    "doi-mat-khau-pdf", "xoa-metadata-pdf", "lam-phang-pdf", "dem-trang-pdf", "kich-thuoc-trang-pdf",
    "phien-ban-pdf", "cau-truc-pdf", "phong-chu-pdf", "phan-tich-dung-luong-pdf", "soi-doi-tuong-pdf",
    "kiem-tra-mau-pdf", "tep-dinh-kem-pdf", "pdf-sang-jpg", "pdf-sang-png", "pdf-sang-webp",
    "chup-trang-pdf", "trich-anh-tu-pdf", "pdf-sang-van-ban", "pdf-sang-html", "dem-tu-pdf",
    "danh-so-trang-pdf", "dau-trang-chan-trang-pdf", "danh-so-bates-pdf", "dong-dau-ngay-pdf",
    "chen-watermark-pdf", "cat-le-pdf", "doi-kho-giay-pdf", "them-le-pdf", "ghep-nhieu-trang-1-to-pdf",
    "in-booklet-pdf", "bo-cong-cu-pdf", "doc-pdf", "trinh-chieu-pdf", "pdf-thanh-anh",
}


def sample_input(slug: str, meta: dict, fx: dict) -> dict:
    category = meta["category"]
    engine = meta.get("engine") or ""
    inp = {
        "text": "Xin chào thế giới! Đây là kiểm thử 123.",
        "json": '{"a":1,"b":[2,3]}',
        "csv": "name,value\nAn,1\nBình,2",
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
        inp["file_base64"] = fx["avif"] if slug in {"avif-sang-jpg", "avif-sang-png"} else fx["png"]
    if slug in PDF_SLUGS:
        inp.pop("files", None)
        inp["file_base64"] = fx["pdf"]
        inp["pages"] = [1]
    if slug in {"pdf-sang-jpg", "pdf-sang-png", "pdf-sang-webp", "chup-trang-pdf", "pdf-thanh-anh"}:
        inp["dpi"] = 72
    if slug in {"so-sanh-pdf"}:
        inp["left"] = fx["pdf"]
        inp["right"] = fx["pdf"]
    if slug in {"gop-pdf", "xen-ke-trang-pdf"}:
        inp["files"] = [{"name": "a.pdf", "file_base64": fx["pdf"]}, {"name": "b.pdf", "file_base64": fx["pdf"]}]
    if slug in {"ghep-nhieu-anh", "ghep-anh-man-hinh-ngang", "ghep-anh-man-hinh-doc", "tao-contact-sheet", "tao-sprite-sheet"}:
        inp["files"] = [{"name": "a.png", "file_base64": fx["png"]}, {"name": "b.png", "file_base64": fx["png"]}]
    if slug in {"cat-anh-hang-loat", "doi-kich-thuoc-hang-loat", "xoay-anh-hang-loat", "bien-doi-anh", "xu-ly-anh-hang-loat"}:
        inp["files"] = [{"name": "a.png", "file_base64": fx["png"]}]
    if slug in {"tao-gif-tu-anh"}:
        inp["files"] = [{"name": "a.png", "file_base64": fx["png"]}, {"name": "b.png", "file_base64": fx["png"]}]
    if slug in {"tach-khung-gif"}:
        inp["file_base64"] = fx["gif"]
    if slug in {"quet-ma-qr"}:
        inp["file_base64"] = fx["qr"]
    if slug in {"anh-sang-pdf"}:
        inp["files"] = [{"name": "a.png", "file_base64": fx["png"]}]
    if slug in {"tao-tep-zip"}:
        inp["files"] = [{"name": "a.txt", "file_base64": b64("hello")}, {"name": "b.txt", "file_base64": b64("world")}]
    if slug in {"xem-noi-dung-zip", "giai-nen-zip"}:
        inp["file_base64"] = fx["zip"]
    if slug in {"tinh-ma-bam-tep", "xem-ma-hex", "tra-cuu-mime", "nhan-dien-loai-tep", "kiem-tra-tep", "xem-exif-anh", "xoa-exif-anh", "ma-hoa-tep", "giai-ma-tep"}:
        inp["file_base64"] = fx["png"] if slug in {"xem-exif-anh", "xoa-exif-anh"} else b64("hello")
    if slug == "giai-ma-tep":
        inp["file_base64"] = b64(fx["enc_file"]) if fx.get("enc_file") else b64(fx["enc_text"])
    if slug in {"tao-cum-mat-khau", "tao-ma-pin", "tao-mat-khau"}:
        inp["count"] = 2
    if slug in {"tao-ma-ean", "tao-ma-upc"}:
        inp["text"] = "123456789012"
    if slug in {"tao-ma-vach", "ma-qr"}:
        inp["text"] = "https://example.com"
    if slug == "tao-ma-qr-chuyen-nghiep":
        inp.update({
            "url": "https://infiniteagentlabs.com",
            "preset": "adobe-modern",
            "dot_style": "fluid",
            "marker_border": "leaf",
            "marker_center": "circle",
            "logo_icon": "star",
            "frame": "bottom-banner",
            "frame_text": "QUÉT MÃ NGAY",
            "size": 512,
            "formats": ["all"],
        })
    if slug == "tao-ma-vach":
        inp["format"] = "CODE128"
    if slug == "vietqr":
        inp.update({"bank_bin": "970436", "account": "123456789", "amount": "50000", "message": "test"})
    if slug in {"giai-ma-base64"}:
        inp["text"] = "eGluIGNow6Bv"
    if slug in {"ma-hoa-base32", "giai-ma-base32"}:
        inp["text"] = "JBSWY3DP"
    if slug in {"hex-sang-van-ban"}:
        inp["text"] = "68656c6c6f"
    if slug in {"chuyen-van-ban-nhi-phan"}:
        inp["text"] = "hello"
    if slug in {"chuyen-van-ban-bat-phan"}:
        inp["text"] = "hello"
    if slug in {"giai-ma-url"}:
        inp["text"] = "xin%20ch%C3%A0o"
    if slug in {"giai-ma-thuc-the-html"}:
        inp["text"] = "&lt;b&gt;hi&lt;/b&gt;"
    if slug in {"thoat-ky-tu-unicode"}:
        inp["text"] = r"\u0041\u0042"
    if slug in {"giai-ma-van-ban"}:
        inp["text"] = fx["enc_text"]
    if slug in {"so-sanh-van-ban", "so-sanh-markdown", "so-sanh-van-ban-diff", "so-sanh-json"}:
        inp["left"] = "dòng một\ndòng hai"
        inp["right"] = "dòng một\ndòng ba"
    if slug in {"so-sanh-json"}:
        inp["left"] = {"a": 1, "b": [2]}
        inp["right"] = {"a": 1, "b": [3]}
    if slug in {"so-sanh-hai-tep"}:
        inp["left"] = b64("hello")
        inp["right"] = b64("world")
    if slug in {"giai-ma-jwt", "kiem-tra-an-toan-jwt"}:
        inp["token"] = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ4In0.abc"
    if slug in {"tao-jwt"}:
        inp["secret"] = "secret"
        inp["claims"] = {"sub": "x"}
    if slug in {"dat-mat-khau-pdf", "gioi-han-quyen-pdf", "doi-mat-khau-pdf"}:
        inp["password"] = "test-password"
    if slug == "doi-mat-khau-pdf":
        inp["new_password"] = "new-test-password"
    if slug == "go-mat-khau-pdf":
        inp["file_base64"] = fx["enc_pdf"]
        inp["password"] = "test-password"
    if slug in {"word-sang-pdf"}:
        inp["file_base64"] = fx["docx"]
    if slug in {"powerpoint-sang-pdf"}:
        inp["file_base64"] = fx["pptx"]
    if slug in {"kiem-tra-font", "phoi-font-chu"}:
        inp["file_base64"] = fx["font"]
    if slug in {"chay-javascript", "san-choi-html-css-js"}:
        inp["text"] = "console.log(1+1)"
    if slug == "kiem-tra-ban-phim":
        inp.update({"key": "Enter", "code": "Enter"})
    if slug == "gui-yeu-cau-http":
        inp.update({"url": "http://127.0.0.1:37712/healthz", "method": "GET"})
    if slug in {"ghi-am-giong-noi"}:
        inp["file_base64"] = fx["wav"]
    if slug in {"quay-video-webcam", "quay-man-hinh", "tach-khung-hinh-video", "anh-thu-nho-video"}:
        inp["frames"] = [fx["png"], fx["png"]]
    if slug in {"xem-thong-tin-video", "chuyen-dinh-dang-video", "cat-video", "nen-video", "tach-am-thanh-tu-video", "tach-khung-hinh-video", "anh-thu-nho-video"} and fx.get("mp4"):
        inp["file_base64"] = fx["mp4"]
    if slug in {"xem-thong-tin-am-thanh", "anh-song-am", "pho-tan-so-am-thanh"}:
        inp["file_base64"] = fx["wav"]
    if slug in {"ve-pixel-art"}:
        inp["grid"] = [["#000000", "#ffffff"], ["#ff0000", "#00ff00"]]
        inp["scale"] = 8
    if slug in {"tao-anh-mang-xa-hoi", "doi-co-anh-mang-xa-hoi", "tao-anh-dai-dien"}:
        inp["file_base64"] = fx["png"]
        inp["width"] = 200
        inp["height"] = 200
    if slug in {"tao-anh-gia-lap", "tao-hoa-tiet-svg", "tao-nen-css", "tao-mesh-gradient", "tao-hinh-nen-gradient", "tao-texture-nhieu"}:
        inp["width"] = 120
        inp["height"] = 80
    if slug in {"tra-ma-trang-thai-http"}:
        inp["code"] = 404
    if slug in {"tra-header-http"}:
        inp["header"] = "content-type"
    if slug in {"phan-tich-dung-luong", "tim-tep-trung-lap"}:
        inp["files"] = [{"name": "a.txt", "file_base64": b64("hello")}, {"name": "b.txt", "file_base64": b64("hello")}]
    if slug == "doi-ten-tep-hang-loat":
        inp["names"] = ["a.txt", "b.txt"]
    if slug == "xem-cau-truc-thu-muc":
        inp["paths"] = ["a/b.txt", "a/c.txt", "d/e.txt"]
    if slug in {"tao-anh-gia-lap"}:
        inp["text"] = "120x80"
    if slug in {"so-sanh-hai-anh", "so-sanh-hai-tep"}:
        inp["left"] = fx["png"] if slug == "so-sanh-hai-anh" else b64("hello")
        inp["right"] = fx["png"] if slug == "so-sanh-hai-anh" else b64("world")
    if slug == "go-mat-khau-pdf":
        inp["file_base64"] = fx["enc_pdf"]
    if slug in {"giai-ma-tep"}:
        inp["file_base64"] = b64(fx["enc_file"]) if fx.get("enc_file") else b64(fx["enc_text"])
    if slug in {"giai-ma-van-ban"}:
        inp["text"] = fx["enc_text"]
    if slug in {"json-sang-csv", "json-sang-sql", "json-sang-typescript"}:
        inp["json"] = '[{"a":1},{"a":2}]'
    if slug in {"gop-cot-csv"}:
        inp["columns"] = ["name"]
    if slug in {"tach-cot-csv"}:
        inp["column"] = "name"
    if slug in {"phan-tich-semver", "so-sanh-semver"}:
        inp.update({"version": "1.2.3", "a": "1.2.3", "b": "1.3.0"})
    if slug in {"chuyen-doi-curl", "tao-lenh-curl", "tao-ma-fetch", "tao-ma-axios", "tao-lenh-httpie"}:
        inp.update({"url": "https://example.com/api", "method": "GET", "headers": {"Accept": "application/json"}})
    if slug in {"chuyen-doi-dia-chi-ip", "dai-ip-sang-cidr", "tinh-ipv6", "tinh-subnet", "chia-cidr"}:
        inp.update({"ip": "192.168.1.10", "cidr": "192.168.1.0/24", "parts": 4})
    if slug == "dai-ip-sang-cidr":
        inp.update({"start": "192.168.1.0", "end": "192.168.1.255"})
    if slug in {"doi-he-co-so"}:
        inp.update({"value": "10", "from": 10})
    if slug in {"tinh-quyen-chmod"}:
        inp["mode"] = "755"
    if slug in {"cong-tru-thoi-gian"}:
        inp["time"] = "10:30"
        inp["minutes"] = 30
    if slug in {"doi-mui-gio"}:
        inp.update({"datetime": "2026-01-01 10:00:00", "from": "Asia/Ho_Chi_Minh", "to": "UTC"})
    if slug in {"vong-quay-ngau-nhien"}:
        inp["items"] = ["A", "B", "C"]
    if slug in {"so-sanh-don-gia"}:
        inp["items"] = [{"name": "Gói nhỏ", "qty": 2, "price": 100}, {"name": "Gói lớn", "qty": 3, "price": 120}]
    if slug == "doi-so-la-ma":
        inp["text"] = "2026"
    if slug == "tinh-chi-so-bmi":
        inp.update({"weight": 65, "height": 170})
    if slug == "tinh-luoi-cot":
        inp.update({"width": 1200, "columns": 12, "gutter": 24, "margin": 16})
    if slug in {"tinh-logarit"}:
        inp.update({"x": 100, "base": 10})
    if slug in {"tinh-bien-loi-nhuan"}:
        inp.update({"revenue": 1000, "cost": 600})
    if slug in {"diem-hoa-von"}:
        inp.update({"fixed": 1000, "price": 10, "variable": 6})
    if slug in {"tinh-cpc"}:
        inp["clicks"] = 100
    if slug in {"tinh-cpm", "tinh-ctr"}:
        inp["impressions"] = 10000
        inp["clicks"] = 100
    if slug in {"ty-le-chuyen-doi"}:
        inp.update({"conversions": 10, "visitors": 1000})
    if slug in {"tinh-roas"}:
        inp.update({"revenue": 1000, "spend": 200})
    if slug in {"tinh-markup"}:
        inp.update({"cost": 100, "price": 150})
    if slug in {"tinh-roi"}:
        inp.update({"cost": 100, "gain": 150})
    if slug in {"tinh-cagr"}:
        inp.update({"start": 100, "end": 200, "years": 3})
    if slug in {"tinh-pace-chay-bo"}:
        inp.update({"distance": 5, "minutes": 25})
    if slug in {"trung-binh-co-trong-so"}:
        inp.update({"values": [1, 2, 3], "weights": [1, 1, 1]})
    if slug in {"phan-tram-thay-doi"}:
        inp.update({"old": 100, "new": 120})
    if slug in {"tinh-bien-loi-nhuan"}:
        inp.update({"revenue": 1000, "cost": 600})
    if slug in {"tao-ma-ean"}:
        inp["text"] = "4006381333931"
        inp["format"] = "EAN13"
    if slug in {"tao-ma-upc"}:
        inp["text"] = "036000291452"
        inp["format"] = "UPCA"
    if slug in {"unescape-chuoi-json"}:
        inp["text"] = "hello"
    if slug in {"doi-don-vi-chieu-dai"}:
        inp.update({"from": "m", "to": "cm"})
    if slug in {"doi-don-vi-khoi-luong"}:
        inp.update({"from": "kg", "to": "g"})
    if slug in {"doi-don-vi-dien-tich"}:
        inp.update({"from": "m2", "to": "cm2"})
    if slug in {"doi-don-vi-the-tich"}:
        inp.update({"from": "l", "to": "ml"})
    if slug in {"doi-don-vi-toc-do"}:
        inp.update({"from": "kmh", "to": "mps"})
    if slug in {"doi-don-vi-nhiet-do"}:
        inp.update({"from": "c", "to": "f"})
    if slug in {"doi-don-vi-du-lieu"}:
        inp.update({"from": "mib", "to": "mb"})
    return inp


def classify(slug: str, valid: dict, empty: dict) -> str:
    if valid.get("code") == "TIMEOUT":
        return "TIMEOUT"
    if slug == "gui-yeu-cau-http":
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
        raise SystemExit(f"missing {CLI}; run cargo build -p omni-utility-cli first")
    with tempfile.TemporaryDirectory(prefix="omni-utility-selftest-") as tmp:
        work = Path(tmp)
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
            if slug == "gui-yeu-cau-http":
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
                print(f"{i}/521 ...")

    (REPORT_DIR / "521-tool-selftest.json").write_text(json.dumps(rows, ensure_ascii=False, indent=2))
    with (REPORT_DIR / "521-tool-selftest.csv").open("w", newline="") as f:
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
    lines.append("# Báo cáo kiểm thử 521 tool — Omni Utility (Infinite Agent Labs)\n")
    lines.append(f"Ngày: {report_date} · Binary: `{CLI.relative_to(ROOT)}`\n")
    lines.append("## Tổng quan\n")
    lines.append("| Trạng thái | Số tool | Ý nghĩa |")
    lines.append("|---|---:|---|")
    meaning = {"PASS": "Chạy thành công với input mẫu", "NEEDS_INPUT": "Cần input đặc thù/đúng định dạng", "UNSUPPORTED": "Cần thiết bị/codec/client data", "FAIL": "Lỗi thực thi", "TIMEOUT": "Quá 60s"}
    for k in ["PASS", "NEEDS_INPUT", "UNSUPPORTED", "FAIL", "TIMEOUT"]:
        lines.append(f"| {k} | {counts.get(k,0)} | {meaning[k]} |")
    lines.append(f"| **Tổng** | **{len(rows)}** | |\n")
    empty_ok = sum(1 for r in rows if r["empty_ok"])
    empty_err = sum(1 for r in rows if not r["empty_ok"] and r["empty_code"] not in {"INTERNAL", "ERROR", "TIMEOUT"})
    empty_bad = sum(1 for r in rows if r["empty_code"] in {"INTERNAL", "ERROR", "TIMEOUT"})
    total_ms = sum(r["ms"] for r in rows)
    total_art = sum(r["artifacts"] for r in rows)
    lines.append("## Tổng hợp thực thi\n")
    lines.append("| Chỉ số | Giá trị |")
    lines.append("|---|---:|")
    lines.append(f"| Tổng thời gian đo (1.042 lượt gọi) | {total_ms/1000:.1f}s |")
    lines.append(f"| Artifact tạo ra | {total_art} |")
    lines.append(f"| Input rỗng: chấp nhận (OK) | {empty_ok} |")
    lines.append(f"| Input rỗng: từ chối đúng (INVALID_ARGUMENT...) | {empty_err} |")
    lines.append(f"| Input rỗng: lỗi nội bộ/panic | {empty_bad} |\n")
    lines.append("## Theo danh mục\n")
    lines.append("| Danh mục | Tổng | PASS | NEEDS_INPUT | UNSUPPORTED | FAIL |")
    lines.append("|---|---:|---:|---:|---:|---:|")
    for c in sorted(cat):
        x = cat[c]
        lines.append(f"| `{c}` | {sum(x.values())} | {x['PASS']} | {x['NEEDS_INPUT']} | {x['UNSUPPORTED']} | {x['FAIL']+x['TIMEOUT']} |")
    lines.append("\n## Lỗi thực thi\n")
    if failures:
        lines.append("| Slug | Danh mục | Mã lỗi | Thông điệp |")
        lines.append("|---|---|---|---|")
        for r in failures:
            msg = (r["message"] or "").replace("|", "\\|")[:180]
            lines.append(f"| `{r['slug']}` | {r['category']} | `{r['code']}` | {msg} |")
    else:
        lines.append("Không có lỗi thực thi.")
    lines.append("\n## Tool cần input đặc thù\n")
    for r in needs:
        lines.append(f"- `{r['slug']}` — {r['code']}: {(r['message'] or '')[:160]}")
    lines.append("\n## Tool cần thiết bị/codec/client data\n")
    for r in unsupported:
        lines.append(f"- `{r['slug']}` — {r['code']}: {(r['message'] or '')[:160]}")
    lines.append("\n## Phụ lục: từng tool\n")
    lines.append("| # | Slug | Danh mục | Trạng thái | ms | Artifact | Mã | Input rỗng | Ghi chú |")
    lines.append("|---:|---|---|---|---:|---:|---|---|---|")
    for i, r in enumerate(rows, 1):
        note = (r["message"] or "").replace("|", "\\|")[:100]
        empty = "OK" if r["empty_ok"] else r["empty_code"]
        lines.append(f"| {i} | `{r['slug']}` | {r['category']} | {r['status']} | {r['ms']} | {r['artifacts']} | {r['code']} | {empty} | {note} |")
    (REPORT_DIR / "521-tool-selftest.md").write_text("\n".join(lines) + "\n")
    print("summary:", dict(counts))
    print("report:", (REPORT_DIR / "521-tool-selftest.md").relative_to(ROOT))


if __name__ == "__main__":
    main()
