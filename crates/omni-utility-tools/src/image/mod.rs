//! Image tools: conversion, filters, transforms, composition, social presets,
//! mockups, icons, placeholders, palettes and metadata.

mod codec_ops;
mod compose;
mod filters;
mod generators;
mod helpers;
mod mockups;
mod transforms_bg;

use image::DynamicImage;
use omni_utility_core::{ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::Value;

pub const SLUGS: &[&str] = &[
    "nen-anh",
    "chuyen-dinh-dang-anh",
    "doi-kich-thuoc-anh",
    "them-chu-thich-anh",
    "chen-chu-vao-anh",
    "tao-anh-meme",
    "dong-dau-anh",
    "che-thong-tin-anh",
    "ghep-nhieu-anh",
    "ghep-anh-man-hinh-ngang",
    "ghep-anh-man-hinh-doc",
    "tao-contact-sheet",
    "tao-sprite-sheet",
    "cat-anh-thanh-luoi",
    "xu-ly-anh-hang-loat",
    "studio-anh-chup-man-hinh",
    "khung-cua-so-macos",
    "khung-cua-so-windows",
    "mockup-trinh-duyet",
    "mockup-dien-thoai",
    "mockup-laptop",
    "tao-favicon",
    "tao-icon-ung-dung",
    "anh-sang-ico",
    "favicon-tu-chu",
    "tao-anh-gia-lap",
    "tao-hoa-tiet-svg",
    "tao-nen-css",
    "tao-mesh-gradient",
    "tao-hinh-nen-gradient",
    "tao-texture-nhieu",
    "anh-sang-ascii",
    "anh-sang-base64",
    "ve-pixel-art",
    "xem-metadata-anh",
    "xoa-metadata-anh",
    "xem-kich-thuoc-anh",
    "trinh-xem-anh",
    "so-sanh-hai-anh",
    "lay-bang-mau-tu-anh",
    "hut-mau-tu-anh",
    "tach-chu-ky",
    "chinh-sua-anh",
    "avif-sang-jpg",
    "avif-sang-png",
    "bmp-sang-png",
    "gif-sang-png",
    "jpg-sang-png",
    "jpg-sang-webp",
    "png-sang-jpg",
    "png-sang-webp",
    "svg-sang-png",
    "webp-sang-jpg",
    "webp-sang-png",
    "hieu-ung-anh",
    "bo-loc-anh",
    "anh-trang-den",
    "anh-sepia",
    "dao-mau-anh",
    "lam-mo-anh",
    "lam-net-anh",
    "anh-dap-noi",
    "tach-duong-vien-anh",
    "giam-mau-anh",
    "anh-solarize",
    "anh-den-trang-nguong",
    "anh-hai-tong-mau",
    "doi-tong-mau-anh",
    "chinh-gamma-anh",
    "hieu-ung-toi-goc",
    "them-hat-phim",
    "anh-vo-diem-anh",
    "anh-cham-in-luoi",
    "anh-thanh-tranh-chi",
    "phu-mau-anh",
    "mo-phong-mu-mau-anh",
    "cat-anh",
    "cat-anh-tron",
    "xoay-anh",
    "lat-anh",
    "bo-goc-anh",
    "khung-vien-anh",
    "cat-anh-hang-loat",
    "doi-kich-thuoc-hang-loat",
    "xoay-anh-hang-loat",
    "bien-doi-anh",
    "xoa-nen-anh",
    "xoa-phong-xanh",
    "xoa-nen-trang",
    "toi-uu-anh-web",
    "mo-phong-mu-mau",
    "chup-anh-webcam",
    "tao-gif-tu-anh",
    "tach-khung-gif",
    "chup-anh-ma-nguon",
    "tao-anh-og",
    "anh-bai-dang-instagram",
    "anh-story-instagram",
    "anh-bai-dang-x",
    "anh-bia-x",
    "anh-bai-dang-linkedin",
    "anh-bia-linkedin",
    "thumbnail-youtube",
    "anh-bia-kenh-youtube",
    "tao-anh-mang-xa-hoi",
    "doi-co-anh-mang-xa-hoi",
    "tao-anh-dai-dien",
];

/// Aspect-preserving cover crop exported for PDF and media modules.
pub fn fit_cover_public(img: &DynamicImage, w: u32, h: u32) -> DynamicImage {
    helpers::fit_cover(img, w, h)
}

/// Run an image tool.
pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "nen-anh"
        | "toi-uu-anh-web"
        | "chuyen-dinh-dang-anh"
        | "avif-sang-jpg"
        | "avif-sang-png"
        | "bmp-sang-png"
        | "gif-sang-png"
        | "jpg-sang-png"
        | "jpg-sang-webp"
        | "png-sang-jpg"
        | "png-sang-webp"
        | "svg-sang-png"
        | "webp-sang-jpg"
        | "webp-sang-png"
        | "doi-kich-thuoc-anh" => codec_ops::run(slug, input, opts),

        "them-chu-thich-anh"
        | "chen-chu-vao-anh"
        | "tao-anh-meme"
        | "dong-dau-anh"
        | "che-thong-tin-anh"
        | "ghep-nhieu-anh"
        | "ghep-anh-man-hinh-ngang"
        | "ghep-anh-man-hinh-doc"
        | "tao-contact-sheet"
        | "tao-sprite-sheet"
        | "cat-anh-thanh-luoi" => compose::run(slug, input, opts),

        "studio-anh-chup-man-hinh"
        | "khung-cua-so-macos"
        | "khung-cua-so-windows"
        | "mockup-trinh-duyet"
        | "mockup-dien-thoai"
        | "mockup-laptop"
        | "chup-anh-ma-nguon" => mockups::run(slug, input, opts),

        "tao-favicon"
        | "tao-icon-ung-dung"
        | "anh-sang-ico"
        | "favicon-tu-chu"
        | "tao-anh-gia-lap"
        | "tao-hoa-tiet-svg"
        | "tao-nen-css"
        | "tao-mesh-gradient"
        | "tao-hinh-nen-gradient"
        | "tao-texture-nhieu"
        | "anh-sang-ascii"
        | "anh-sang-base64"
        | "ve-pixel-art"
        | "tao-anh-og"
        | "anh-bai-dang-instagram"
        | "anh-story-instagram"
        | "anh-bai-dang-x"
        | "anh-bia-x"
        | "anh-bai-dang-linkedin"
        | "anh-bia-linkedin"
        | "thumbnail-youtube"
        | "anh-bia-kenh-youtube"
        | "tao-anh-mang-xa-hoi"
        | "doi-co-anh-mang-xa-hoi"
        | "tao-anh-dai-dien" => generators::run(slug, input, opts),

        "chinh-sua-anh"
        | "hieu-ung-anh"
        | "bo-loc-anh"
        | "anh-trang-den"
        | "anh-sepia"
        | "dao-mau-anh"
        | "lam-mo-anh"
        | "lam-net-anh"
        | "anh-dap-noi"
        | "tach-duong-vien-anh"
        | "giam-mau-anh"
        | "anh-solarize"
        | "anh-den-trang-nguong"
        | "anh-hai-tong-mau"
        | "doi-tong-mau-anh"
        | "chinh-gamma-anh"
        | "hieu-ung-toi-goc"
        | "them-hat-phim"
        | "anh-vo-diem-anh"
        | "anh-cham-in-luoi"
        | "anh-thanh-tranh-chi"
        | "phu-mau-anh"
        | "mo-phong-mu-mau-anh"
        | "mo-phong-mu-mau" => filters::run(slug, input, opts),

        "cat-anh"
        | "cat-anh-tron"
        | "xoay-anh"
        | "lat-anh"
        | "bo-goc-anh"
        | "khung-vien-anh"
        | "cat-anh-hang-loat"
        | "doi-kich-thuoc-hang-loat"
        | "xoay-anh-hang-loat"
        | "bien-doi-anh"
        | "xu-ly-anh-hang-loat"
        | "xoa-nen-anh"
        | "xoa-phong-xanh"
        | "xoa-nen-trang"
        | "tach-chu-ky"
        | "xem-metadata-anh"
        | "xoa-metadata-anh"
        | "xem-kich-thuoc-anh"
        | "trinh-xem-anh"
        | "so-sanh-hai-anh"
        | "lay-bang-mau-tu-anh"
        | "hut-mau-tu-anh"
        | "chup-anh-webcam"
        | "tao-gif-tu-anh"
        | "tach-khung-gif" => transforms_bg::run(slug, input, opts),

        _ => Err(ToolError::new(
            ErrorCode::NotFound,
            format!("image handler không có `{slug}`"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use image::{GenericImageView, ImageFormat, Rgba, RgbaImage};
    use serde_json::json;
    use std::io::Cursor;

    fn make_png(img: RgbaImage) -> String {
        let mut buf = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
            .unwrap();
        STANDARD.encode(buf)
    }

    #[test]
    fn slug_count_is_107_and_unique() {
        assert_eq!(SLUGS.len(), 107);
        let uniq: std::collections::HashSet<&str> = SLUGS.iter().copied().collect();
        assert_eq!(uniq.len(), 107);
    }

    #[test]
    fn lossy_webp_and_jpeg_white_alpha_composite() {
        // Textured photographic-like image where lossless VP8L is much larger than lossy VP8
        let mut img = RgbaImage::new(128, 128);
        for (x, y, p) in img.enumerate_pixels_mut() {
            let h = (x.wrapping_mul(2654435761) ^ y.wrapping_mul(2246822519)) >> 24;
            let r = ((x as f64 * 0.15).sin() * 90.0 + 128.0 + (h % 40) as f64) as u8;
            let g = ((y as f64 * 0.17).cos() * 90.0 + 128.0 + ((h >> 2) % 40) as f64) as u8;
            let b = (((x + y) as f64 * 0.11).sin() * 90.0 + 128.0 + ((h >> 4) % 40) as f64) as u8;
            *p = Rgba([r, g, b, 255]);
        }
        let b64 = make_png(img);
        let lossy = run(
            "jpg-sang-webp",
            &json!({"file_base64": b64, "quality": 50}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let lossless = run(
            "jpg-sang-webp",
            &json!({"file_base64": b64, "quality": 100}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(lossy.artifacts[0].mime, "image/webp");
        assert_eq!(&lossy.artifacts[0].bytes[12..16], b"VP8 ");
        assert_eq!(&lossless.artifacts[0].bytes[12..16], b"VP8L");
        assert!(lossy.artifacts[0].bytes.len() < lossless.artifacts[0].bytes.len());

        // Transparent RGBA -> lossy WebP preserves alpha while shrinking size
        let mut trans_grad = RgbaImage::new(64, 64);
        for (x, y, p) in trans_grad.enumerate_pixels_mut() {
            *p = Rgba([
                ((x * 7 + y * 3) % 255) as u8,
                ((x * 11 + y * 5) % 255) as u8,
                ((x * 3 + y * 13) % 255) as u8,
                if x < 16 { 0 } else { 200 },
            ]);
        }
        let webp_alpha = run(
            "png-sang-webp",
            &json!({"file_base64": make_png(trans_grad), "quality": 70}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let dec_webp = image::load_from_memory(&webp_alpha.artifacts[0].bytes).unwrap();
        assert_eq!(dec_webp.get_pixel(4, 4)[3], 0);
        assert!(dec_webp.get_pixel(32, 32)[3] > 150);

        // Transparent RGBA -> JPEG must composite onto white, NOT black
        let trans = RgbaImage::from_pixel(16, 16, Rgba([0, 0, 0, 0]));
        let jpg_out = run(
            "png-sang-jpg",
            &json!({"file_base64": make_png(trans)}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let dec = image::load_from_memory(&jpg_out.artifacts[0].bytes).unwrap();
        let px = dec.get_pixel(8, 8);
        assert!(px[0] > 245 && px[1] > 245 && px[2] > 245, "got {px:?}");
    }

    #[test]
    fn svg_renders_vietnamese_text_not_blank() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="80"><rect width="240" height="80" fill="#ffffff"/><text x="20" y="50" font-size="28" fill="#000000">Xin chào Việt Nam</text></svg>"##;
        let out = run(
            "svg-sang-png",
            &json!({"svg": svg}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let dec = image::load_from_memory(&out.artifacts[0].bytes)
            .unwrap()
            .to_rgba8();
        let dark_pixels = dec
            .pixels()
            .filter(|p| p[0] < 100 && p[1] < 100 && p[2] < 100)
            .count();
        assert!(
            dark_pixels > 50,
            "expected rendered text pixels, got {dark_pixels}"
        );
    }

    #[test]
    fn avif_roundtrip_decode_works() {
        let img = RgbaImage::from_pixel(16, 16, Rgba([12, 160, 90, 255]));
        let mut avif_bytes = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut avif_bytes), ImageFormat::Avif)
            .unwrap();
        let out = run(
            "avif-sang-png",
            &json!({"file_base64": STANDARD.encode(&avif_bytes)}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let dec = image::load_from_memory(&out.artifacts[0].bytes).unwrap();
        assert_eq!(dec.dimensions(), (16, 16));
    }

    #[test]
    fn bg_flood_fill_preserves_interior_and_signature_is_transparent() {
        // White border + black ring + white interior box
        let mut img = RgbaImage::from_pixel(32, 32, Rgba([255, 255, 255, 255]));
        for y in 6..26 {
            for x in 6..26 {
                let is_ring = !(9..23).contains(&x) || !(9..23).contains(&y);
                if is_ring {
                    img.put_pixel(x, y, Rgba([10, 10, 10, 255]));
                }
            }
        }
        let b64 = make_png(img);
        let nobg = run(
            "xoa-nen-anh",
            &json!({"file_base64": b64}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let dec = image::load_from_memory(&nobg.artifacts[0].bytes)
            .unwrap()
            .to_rgba8();
        assert_eq!(dec.get_pixel(0, 0)[3], 0);
        assert_eq!(dec.get_pixel(16, 16)[3], 255);

        let sig = run(
            "tach-chu-ky",
            &json!({"file_base64": b64, "padding": 4}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let sig_img = image::load_from_memory(&sig.artifacts[0].bytes)
            .unwrap()
            .to_rgba8();
        assert_eq!(sig_img.get_pixel(0, 0)[3], 0);
        assert!(sig_img.width() < 32 && sig_img.height() < 32);
    }

    #[test]
    fn multi_res_ico_and_sprite_sheet_and_cvd_palette() {
        let img = RgbaImage::from_pixel(32, 32, Rgba([30, 144, 255, 255]));
        let b64 = make_png(img);
        let ico_res = run(
            "anh-sang-ico",
            &json!({"file_base64": b64, "sizes": [16, 32, 48]}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let ico_bytes = &ico_res.artifacts[0].bytes;
        assert_eq!(u16::from_le_bytes([ico_bytes[4], ico_bytes[5]]), 3);

        let sprite = run(
            "tao-sprite-sheet",
            &json!({"files": [
                {"name": "hero.png", "file_base64": b64},
                {"name": "coin.png", "file_base64": b64}
            ]}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(sprite.artifacts.len(), 3);
        assert_eq!(sprite.artifacts[0].mime, "image/png");
        assert_eq!(sprite.artifacts[1].mime, "text/css");
        assert_eq!(sprite.artifacts[2].mime, "application/json");

        let cvd = run(
            "mo-phong-mu-mau",
            &json!({"palette": ["#ef4444", "#22c55e", "#0f172a"]}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(cvd.result["op"], "colorblind");
        assert!(cvd.result["palette_analysis"]["conflicts"]
            .as_array()
            .is_some_and(|c| !c.is_empty()));
    }

    #[test]
    fn film_presets_sketch_dither_and_photo_editor() {
        let mut img = RgbaImage::new(32, 32);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = Rgba([(x * 8) as u8, (y * 8) as u8, 120, 255]);
        }
        let b64 = make_png(img);
        let presets = [
            "grayscale",
            "sepia",
            "vintage",
            "warm",
            "cool",
            "moody",
            "vibrant",
            "faded",
            "noir",
            "dramatic",
            "pastel",
            "cyberpunk",
        ];
        let mut hashes = std::collections::HashSet::new();
        for preset in presets {
            let out = run(
                "bo-loc-anh",
                &json!({"file_base64": b64, "preset": preset}),
                &ExecuteOptions::default(),
            )
            .unwrap();
            hashes.insert(out.artifacts[0].bytes.clone());
        }
        assert_eq!(hashes.len(), presets.len(), "film presets collided");

        let sketch = run(
            "anh-thanh-tranh-chi",
            &json!({"file_base64": b64, "colored": true, "radius": 4.0}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(sketch.result["op"], "sketch");

        for dither in ["floyd-steinberg", "atkinson", "ordered"] {
            let q = run(
                "giam-mau-anh",
                &json!({"file_base64": b64, "levels": 4, "dither": dither}),
                &ExecuteOptions::default(),
            )
            .unwrap();
            assert!(!q.artifacts[0].bytes.is_empty());
        }

        let edited = run(
            "chinh-sua-anh",
            &json!({
                "file_base64": b64,
                "operations": [
                    {"op": "brightness", "value": 10},
                    {"op": "contrast", "value": 15},
                    {"op": "temperature", "value": 20},
                    {"op": "rotate", "degrees": 45},
                    {"op": "vignette", "strength": 0.4}
                ]
            }),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(edited.result["operations"], 5);
        assert!(edited.result["width"].as_u64().unwrap() > 32);
    }

    #[test]
    fn geometry_sdf_rotation_batch_and_mockups() {
        let mut img = RgbaImage::new(64, 32);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = Rgba([(x * 3) as u8, (y * 6) as u8, 200, 255]);
        }
        let b64 = make_png(img);

        // Width-only resize preserves 2:1 aspect ratio
        let r = run(
            "doi-kich-thuoc-anh",
            &json!({"file_base64": b64, "width": 32}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(r.result["width"], 32);
        assert_eq!(r.result["height"], 16);

        // Arbitrary rotation expands bounding box
        let rot = run(
            "xoay-anh",
            &json!({"file_base64": b64, "angle_deg": 45.0}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert!(rot.result["width"].as_u64().unwrap() > 64);

        // Anti-aliased SDF rounded corners produce partial coverage alpha
        let rounded = run(
            "bo-goc-anh",
            &json!({"file_base64": b64, "radius": 14}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let rimg = image::load_from_memory(&rounded.artifacts[0].bytes)
            .unwrap()
            .to_rgba8();
        assert_eq!(rimg.get_pixel(0, 0)[3], 0);
        assert!(rimg.pixels().any(|p| p[3] > 0 && p[3] < 255));

        // Batch transforms actually transform
        let batch_rot = run(
            "xoay-anh-hang-loat",
            &json!({"files": [{"name": "a.png", "file_base64": b64}, {"name": "b.png", "file_base64": b64}], "degrees": 90}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(batch_rot.artifacts.len(), 3); // 2 pngs + batch.zip
        let r0 = image::load_from_memory(&batch_rot.artifacts[0].bytes).unwrap();
        assert_eq!(r0.dimensions(), (32, 64));

        let xform = run(
            "bien-doi-anh",
            &json!({"file_base64": b64, "degrees": 90, "aspect": "1:1"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let x0 = image::load_from_memory(&xform.artifacts[0].bytes).unwrap();
        assert_eq!(x0.dimensions(), (32, 32));

        // 6 mockups produce distinct outputs
        let mockup_slugs = [
            "studio-anh-chup-man-hinh",
            "khung-cua-so-macos",
            "khung-cua-so-windows",
            "mockup-trinh-duyet",
            "mockup-dien-thoai",
            "mockup-laptop",
        ];
        let mut mset = std::collections::HashSet::new();
        for ms in mockup_slugs {
            let m = run(ms, &json!({"file_base64": b64}), &ExecuteOptions::default()).unwrap();
            mset.insert(m.artifacts[0].bytes.clone());
        }
        assert_eq!(mset.len(), mockup_slugs.len());
    }

    #[test]
    fn code_snapshot_icons_patterns_social_and_pixel_art() {
        let code_out = run(
            "chup-anh-ma-nguon",
            &json!({"code": "fn main() {\n    let x = \"xin chào\";\n    // comment\n}", "language": "rust"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(code_out.result["lines"], 4);

        // Pixel art keeps null/empty transparent
        let pix = run(
            "ve-pixel-art",
            &json!({"grid": [[null, "#ff0000"], ["", "#00ff00"]], "scale": 4}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let pimg = image::load_from_memory(&pix.artifacts[0].bytes)
            .unwrap()
            .to_rgba8();
        assert_eq!(pimg.get_pixel(0, 0)[3], 0);
        assert_eq!(pimg.get_pixel(4, 0), &Rgba([255, 0, 0, 255]));

        // App icon generates ZIP with iOS Contents.json and Android mipmap
        let src = make_png(RgbaImage::from_pixel(64, 64, Rgba([15, 118, 110, 255])));
        let app_icons = run(
            "tao-icon-ung-dung",
            &json!({"file_base64": src}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let zip_art = app_icons
            .artifacts
            .iter()
            .find(|a| a.mime == "application/zip")
            .expect("app-icons.zip");
        let zr = zip::ZipArchive::new(Cursor::new(&zip_art.bytes)).unwrap();
        assert!(zr.len() >= 19);

        // Avatar crops to circle
        let av = run(
            "tao-anh-dai-dien",
            &json!({"file_base64": src, "size": 128}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let av_img = image::load_from_memory(&av.artifacts[0].bytes)
            .unwrap()
            .to_rgba8();
        assert_eq!(av_img.get_pixel(0, 0)[3], 0);

        // OG compositing with bg image + badge + title
        let og = run(
            "tao-anh-og",
            &json!({"file_base64": src, "title": "Tiêu đề Tiếng Việt", "badge": "NEW", "footer": "example.com"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(og.result["width"], 1200);
        assert_eq!(og.result["height"], 630);
    }
}
