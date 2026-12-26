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
    "compress-image",
    "convert-image-format",
    "resize-image",
    "annotate-image",
    "add-text-to-image",
    "meme-generator",
    "watermark-image",
    "redact-image",
    "merge-images",
    "stitch-images-horizontal",
    "stitch-images-vertical",
    "contact-sheet-generator",
    "sprite-sheet-generator",
    "split-image-grid",
    "batch-image-processor",
    "screenshot-studio",
    "macos-window-frame",
    "windows-window-frame",
    "browser-mockup",
    "phone-mockup",
    "laptop-mockup",
    "favicon-generator",
    "app-icon-generator",
    "image-to-ico",
    "text-favicon-generator",
    "placeholder-image-generator",
    "svg-pattern-generator",
    "css-pattern-background",
    "mesh-gradient-generator",
    "gradient-wallpaper-generator",
    "noise-texture-generator",
    "image-to-ascii",
    "image-to-base64",
    "pixel-art-drawer",
    "image-metadata-viewer",
    "remove-image-metadata",
    "image-dimensions-viewer",
    "image-viewer",
    "compare-images",
    "extract-image-palette",
    "image-color-picker",
    "extract-signature",
    "image-editor",
    "avif-to-jpg",
    "avif-to-png",
    "bmp-to-png",
    "gif-to-png",
    "jpg-to-png",
    "jpg-to-webp",
    "png-to-jpg",
    "png-to-webp",
    "svg-to-png",
    "webp-to-jpg",
    "webp-to-png",
    "image-effects",
    "image-filters",
    "grayscale-image",
    "sepia-image",
    "invert-image-colors",
    "blur-image",
    "sharpen-image",
    "emboss-image",
    "edge-detect-image",
    "posterize-image",
    "solarize-image",
    "threshold-image",
    "duotone-image",
    "hue-rotate-image",
    "gamma-adjust-image",
    "vignette-image",
    "film-grain-image",
    "pixelate-image",
    "halftone-image",
    "pencil-sketch-image",
    "tint-image",
    "simulate-image-colorblindness",
    "crop-image",
    "circle-crop-image",
    "rotate-image",
    "flip-image",
    "round-image-corners",
    "add-image-border",
    "batch-crop-images",
    "batch-resize-images",
    "batch-rotate-images",
    "transform-image",
    "remove-image-background",
    "chroma-key-image",
    "remove-white-background",
    "optimize-web-image",
    "colorblindness-simulator",
    "webcam-capture",
    "images-to-gif",
    "extract-gif-frames",
    "code-snapshot",
    "og-image-generator",
    "instagram-post-image",
    "instagram-story-image",
    "x-post-image",
    "x-banner-image",
    "linkedin-post-image",
    "linkedin-banner-image",
    "youtube-thumbnail",
    "youtube-channel-banner",
    "social-image-designer",
    "social-image-resizer",
    "avatar-generator",
];

/// Aspect-preserving cover crop exported for PDF and media modules.
pub fn fit_cover_public(img: &DynamicImage, w: u32, h: u32) -> DynamicImage {
    helpers::fit_cover(img, w, h)
}

/// Run an image tool.
pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "compress-image"
        | "optimize-web-image"
        | "convert-image-format"
        | "avif-to-jpg"
        | "avif-to-png"
        | "bmp-to-png"
        | "gif-to-png"
        | "jpg-to-png"
        | "jpg-to-webp"
        | "png-to-jpg"
        | "png-to-webp"
        | "svg-to-png"
        | "webp-to-jpg"
        | "webp-to-png"
        | "resize-image" => codec_ops::run(slug, input, opts),

        "annotate-image"
        | "add-text-to-image"
        | "meme-generator"
        | "watermark-image"
        | "redact-image"
        | "merge-images"
        | "stitch-images-horizontal"
        | "stitch-images-vertical"
        | "contact-sheet-generator"
        | "sprite-sheet-generator"
        | "split-image-grid" => compose::run(slug, input, opts),

        "screenshot-studio"
        | "macos-window-frame"
        | "windows-window-frame"
        | "browser-mockup"
        | "phone-mockup"
        | "laptop-mockup"
        | "code-snapshot" => mockups::run(slug, input, opts),

        "favicon-generator"
        | "app-icon-generator"
        | "image-to-ico"
        | "text-favicon-generator"
        | "placeholder-image-generator"
        | "svg-pattern-generator"
        | "css-pattern-background"
        | "mesh-gradient-generator"
        | "gradient-wallpaper-generator"
        | "noise-texture-generator"
        | "image-to-ascii"
        | "image-to-base64"
        | "pixel-art-drawer"
        | "og-image-generator"
        | "instagram-post-image"
        | "instagram-story-image"
        | "x-post-image"
        | "x-banner-image"
        | "linkedin-post-image"
        | "linkedin-banner-image"
        | "youtube-thumbnail"
        | "youtube-channel-banner"
        | "social-image-designer"
        | "social-image-resizer"
        | "avatar-generator" => generators::run(slug, input, opts),

        "image-editor"
        | "image-effects"
        | "image-filters"
        | "grayscale-image"
        | "sepia-image"
        | "invert-image-colors"
        | "blur-image"
        | "sharpen-image"
        | "emboss-image"
        | "edge-detect-image"
        | "posterize-image"
        | "solarize-image"
        | "threshold-image"
        | "duotone-image"
        | "hue-rotate-image"
        | "gamma-adjust-image"
        | "vignette-image"
        | "film-grain-image"
        | "pixelate-image"
        | "halftone-image"
        | "pencil-sketch-image"
        | "tint-image"
        | "simulate-image-colorblindness"
        | "colorblindness-simulator" => filters::run(slug, input, opts),

        "crop-image"
        | "circle-crop-image"
        | "rotate-image"
        | "flip-image"
        | "round-image-corners"
        | "add-image-border"
        | "batch-crop-images"
        | "batch-resize-images"
        | "batch-rotate-images"
        | "transform-image"
        | "batch-image-processor"
        | "remove-image-background"
        | "chroma-key-image"
        | "remove-white-background"
        | "extract-signature"
        | "image-metadata-viewer"
        | "remove-image-metadata"
        | "image-dimensions-viewer"
        | "image-viewer"
        | "compare-images"
        | "extract-image-palette"
        | "image-color-picker"
        | "webcam-capture"
        | "images-to-gif"
        | "extract-gif-frames" => transforms_bg::run(slug, input, opts),

        _ => Err(ToolError::new(
            ErrorCode::NotFound,
            format!("image handler does not support `{slug}`"),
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
            "jpg-to-webp",
            &json!({"file_base64": b64, "quality": 50}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let lossless = run(
            "jpg-to-webp",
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
            "png-to-webp",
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
            "png-to-jpg",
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
            "svg-to-png",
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
            "avif-to-png",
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
            "remove-image-background",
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
            "extract-signature",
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
            "image-to-ico",
            &json!({"file_base64": b64, "sizes": [16, 32, 48]}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let ico_bytes = &ico_res.artifacts[0].bytes;
        assert_eq!(u16::from_le_bytes([ico_bytes[4], ico_bytes[5]]), 3);

        let sprite = run(
            "sprite-sheet-generator",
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
            "colorblindness-simulator",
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
                "image-filters",
                &json!({"file_base64": b64, "preset": preset}),
                &ExecuteOptions::default(),
            )
            .unwrap();
            hashes.insert(out.artifacts[0].bytes.clone());
        }
        assert_eq!(hashes.len(), presets.len(), "film presets collided");

        let sketch = run(
            "pencil-sketch-image",
            &json!({"file_base64": b64, "colored": true, "radius": 4.0}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(sketch.result["op"], "sketch");

        for dither in ["floyd-steinberg", "atkinson", "ordered"] {
            let q = run(
                "posterize-image",
                &json!({"file_base64": b64, "levels": 4, "dither": dither}),
                &ExecuteOptions::default(),
            )
            .unwrap();
            assert!(!q.artifacts[0].bytes.is_empty());
        }

        let edited = run(
            "image-editor",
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
            "resize-image",
            &json!({"file_base64": b64, "width": 32}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(r.result["width"], 32);
        assert_eq!(r.result["height"], 16);

        // Arbitrary rotation expands bounding box
        let rot = run(
            "rotate-image",
            &json!({"file_base64": b64, "angle_deg": 45.0}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert!(rot.result["width"].as_u64().unwrap() > 64);

        // Anti-aliased SDF rounded corners produce partial coverage alpha
        let rounded = run(
            "round-image-corners",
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
            "batch-rotate-images",
            &json!({"files": [{"name": "a.png", "file_base64": b64}, {"name": "b.png", "file_base64": b64}], "degrees": 90}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(batch_rot.artifacts.len(), 3); // 2 pngs + batch.zip
        let r0 = image::load_from_memory(&batch_rot.artifacts[0].bytes).unwrap();
        assert_eq!(r0.dimensions(), (32, 64));

        let xform = run(
            "transform-image",
            &json!({"file_base64": b64, "degrees": 90, "aspect": "1:1"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let x0 = image::load_from_memory(&xform.artifacts[0].bytes).unwrap();
        assert_eq!(x0.dimensions(), (32, 32));

        // 6 mockups produce distinct outputs
        let mockup_slugs = [
            "screenshot-studio",
            "macos-window-frame",
            "windows-window-frame",
            "browser-mockup",
            "phone-mockup",
            "laptop-mockup",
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
            "code-snapshot",
            &json!({"code": "fn main() {\n    let x = \"xin chào\";\n    // comment\n}", "language": "rust"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(code_out.result["lines"], 4);

        // Pixel art keeps null/empty transparent
        let pix = run(
            "pixel-art-drawer",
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
            "app-icon-generator",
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
            "avatar-generator",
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
            "og-image-generator",
            &json!({"file_base64": src, "title": "Tiêu đề Tiếng Việt", "badge": "NEW", "footer": "example.com"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(og.result["width"], 1200);
        assert_eq!(og.result["height"], 630);
    }
}
