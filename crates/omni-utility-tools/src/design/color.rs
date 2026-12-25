//! Color parsing (148 CSS named colors, hex, RGB, HSL, HSV, HWB, CMYK, OKLCH, Lab),
//! harmonies, palette generation with PNG/SVG swatches, and WCAG 2.1 contrast audit.

use crate::common::*;
use omni_utility_core::{Artifact, Result, ToolError, ToolOutput};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f64,
    pub has_alpha: bool,
}

impl Rgb {
    pub fn hex(&self) -> String {
        if self.a >= 0.999 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!(
                "#{:02x}{:02x}{:02x}{:02x}",
                self.r,
                self.g,
                self.b,
                (self.a.clamp(0.0, 1.0) * 255.0).round() as u8
            )
        }
    }

    pub fn hex6(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn rgba_css(&self, alpha_override: Option<f64>) -> String {
        let a = alpha_override.unwrap_or(self.a).clamp(0.0, 1.0);
        if a >= 0.999 {
            format!("rgb({}, {}, {})", self.r, self.g, self.b)
        } else {
            let a_r = (a * 1000.0).round() / 1000.0;
            format!("rgba({}, {}, {}, {a_r})", self.r, self.g, self.b)
        }
    }
}

type NamedColorEntry = (&'static str, (u8, u8, u8, f64));

const CSS_NAMED_COLORS: &[NamedColorEntry] = &[
    ("aliceblue", (240, 248, 255, 1.0)),
    ("antiquewhite", (250, 235, 215, 1.0)),
    ("aqua", (0, 255, 255, 1.0)),
    ("aquamarine", (127, 255, 212, 1.0)),
    ("azure", (240, 255, 255, 1.0)),
    ("beige", (245, 245, 220, 1.0)),
    ("bisque", (255, 228, 196, 1.0)),
    ("black", (0, 0, 0, 1.0)),
    ("blanchedalmond", (255, 235, 205, 1.0)),
    ("blue", (0, 0, 255, 1.0)),
    ("blueviolet", (138, 43, 226, 1.0)),
    ("brown", (165, 42, 42, 1.0)),
    ("burlywood", (222, 184, 135, 1.0)),
    ("cadetblue", (95, 158, 160, 1.0)),
    ("chartreuse", (127, 255, 0, 1.0)),
    ("chocolate", (210, 105, 30, 1.0)),
    ("coral", (255, 127, 80, 1.0)),
    ("cornflowerblue", (100, 149, 237, 1.0)),
    ("cornsilk", (255, 248, 220, 1.0)),
    ("crimson", (220, 20, 60, 1.0)),
    ("cyan", (0, 255, 255, 1.0)),
    ("darkblue", (0, 0, 139, 1.0)),
    ("darkcyan", (0, 139, 139, 1.0)),
    ("darkgoldenrod", (184, 134, 11, 1.0)),
    ("darkgray", (169, 169, 169, 1.0)),
    ("darkgreen", (0, 100, 0, 1.0)),
    ("darkgrey", (169, 169, 169, 1.0)),
    ("darkkhaki", (189, 183, 107, 1.0)),
    ("darkmagenta", (139, 0, 139, 1.0)),
    ("darkolivegreen", (85, 107, 47, 1.0)),
    ("darkorange", (255, 140, 0, 1.0)),
    ("darkorchid", (153, 50, 204, 1.0)),
    ("darkred", (139, 0, 0, 1.0)),
    ("darksalmon", (233, 150, 122, 1.0)),
    ("darkseagreen", (143, 188, 143, 1.0)),
    ("darkslateblue", (72, 61, 139, 1.0)),
    ("darkslategray", (47, 79, 79, 1.0)),
    ("darkslategrey", (47, 79, 79, 1.0)),
    ("darkturquoise", (0, 206, 209, 1.0)),
    ("darkviolet", (148, 0, 211, 1.0)),
    ("deeppink", (255, 20, 147, 1.0)),
    ("deepskyblue", (0, 191, 255, 1.0)),
    ("dimgray", (105, 105, 105, 1.0)),
    ("dimgrey", (105, 105, 105, 1.0)),
    ("dodgerblue", (30, 144, 255, 1.0)),
    ("firebrick", (178, 34, 34, 1.0)),
    ("floralwhite", (255, 250, 240, 1.0)),
    ("forestgreen", (34, 139, 34, 1.0)),
    ("fuchsia", (255, 0, 255, 1.0)),
    ("gainsboro", (220, 220, 220, 1.0)),
    ("ghostwhite", (248, 248, 255, 1.0)),
    ("gold", (255, 215, 0, 1.0)),
    ("goldenrod", (218, 165, 32, 1.0)),
    ("gray", (128, 128, 128, 1.0)),
    ("green", (0, 128, 0, 1.0)),
    ("greenyellow", (173, 255, 47, 1.0)),
    ("grey", (128, 128, 128, 1.0)),
    ("honeydew", (240, 255, 240, 1.0)),
    ("hotpink", (255, 105, 180, 1.0)),
    ("indianred", (205, 92, 92, 1.0)),
    ("indigo", (75, 0, 130, 1.0)),
    ("ivory", (255, 255, 240, 1.0)),
    ("khaki", (240, 230, 140, 1.0)),
    ("lavender", (230, 230, 250, 1.0)),
    ("lavenderblush", (255, 240, 245, 1.0)),
    ("lawngreen", (124, 252, 0, 1.0)),
    ("lemonchiffon", (255, 250, 205, 1.0)),
    ("lightblue", (173, 216, 230, 1.0)),
    ("lightcoral", (240, 128, 128, 1.0)),
    ("lightcyan", (224, 255, 255, 1.0)),
    ("lightgoldenrodyellow", (250, 250, 210, 1.0)),
    ("lightgray", (211, 211, 211, 1.0)),
    ("lightgreen", (144, 238, 144, 1.0)),
    ("lightgrey", (211, 211, 211, 1.0)),
    ("lightpink", (255, 182, 193, 1.0)),
    ("lightsalmon", (255, 160, 122, 1.0)),
    ("lightseagreen", (32, 178, 170, 1.0)),
    ("lightskyblue", (135, 206, 250, 1.0)),
    ("lightslategray", (119, 136, 153, 1.0)),
    ("lightslategrey", (119, 136, 153, 1.0)),
    ("lightsteelblue", (176, 196, 222, 1.0)),
    ("lightyellow", (255, 255, 224, 1.0)),
    ("lime", (0, 255, 0, 1.0)),
    ("limegreen", (50, 205, 50, 1.0)),
    ("linen", (250, 240, 230, 1.0)),
    ("magenta", (255, 0, 255, 1.0)),
    ("maroon", (128, 0, 0, 1.0)),
    ("mediumaquamarine", (102, 205, 170, 1.0)),
    ("mediumblue", (0, 0, 205, 1.0)),
    ("mediumorchid", (186, 85, 211, 1.0)),
    ("mediumpurple", (147, 112, 219, 1.0)),
    ("mediumseagreen", (60, 179, 113, 1.0)),
    ("mediumslateblue", (123, 104, 238, 1.0)),
    ("mediumspringgreen", (0, 250, 154, 1.0)),
    ("mediumturquoise", (72, 209, 204, 1.0)),
    ("mediumvioletred", (199, 21, 133, 1.0)),
    ("midnightblue", (25, 25, 112, 1.0)),
    ("mintcream", (245, 255, 250, 1.0)),
    ("mistyrose", (255, 228, 225, 1.0)),
    ("moccasin", (255, 228, 181, 1.0)),
    ("navajowhite", (255, 222, 173, 1.0)),
    ("navy", (0, 0, 128, 1.0)),
    ("oldlace", (253, 245, 230, 1.0)),
    ("olive", (128, 128, 0, 1.0)),
    ("olivedrab", (107, 142, 35, 1.0)),
    ("orange", (255, 165, 0, 1.0)),
    ("orangered", (255, 69, 0, 1.0)),
    ("orchid", (218, 112, 214, 1.0)),
    ("palegoldenrod", (238, 232, 170, 1.0)),
    ("palegreen", (152, 251, 152, 1.0)),
    ("paleturquoise", (175, 238, 238, 1.0)),
    ("palevioletred", (219, 112, 147, 1.0)),
    ("papayawhip", (255, 239, 213, 1.0)),
    ("peachpuff", (255, 218, 185, 1.0)),
    ("peru", (205, 133, 63, 1.0)),
    ("pink", (255, 192, 203, 1.0)),
    ("plum", (221, 160, 221, 1.0)),
    ("powderblue", (176, 224, 230, 1.0)),
    ("purple", (128, 0, 128, 1.0)),
    ("rebeccapurple", (102, 51, 153, 1.0)),
    ("red", (255, 0, 0, 1.0)),
    ("rosybrown", (188, 143, 143, 1.0)),
    ("royalblue", (65, 105, 225, 1.0)),
    ("saddlebrown", (139, 69, 19, 1.0)),
    ("salmon", (250, 128, 114, 1.0)),
    ("sandybrown", (244, 164, 96, 1.0)),
    ("seagreen", (46, 139, 87, 1.0)),
    ("seashell", (255, 245, 238, 1.0)),
    ("sienna", (160, 82, 45, 1.0)),
    ("silver", (192, 192, 192, 1.0)),
    ("skyblue", (135, 206, 235, 1.0)),
    ("slateblue", (106, 90, 205, 1.0)),
    ("slategray", (112, 128, 144, 1.0)),
    ("slategrey", (112, 128, 144, 1.0)),
    ("snow", (255, 250, 250, 1.0)),
    ("springgreen", (0, 255, 127, 1.0)),
    ("steelblue", (70, 130, 180, 1.0)),
    ("tan", (210, 180, 140, 1.0)),
    ("teal", (0, 128, 128, 1.0)),
    ("thistle", (216, 191, 216, 1.0)),
    ("tomato", (255, 99, 71, 1.0)),
    ("transparent", (0, 0, 0, 0.0)),
    ("turquoise", (64, 224, 208, 1.0)),
    ("violet", (238, 130, 238, 1.0)),
    ("wheat", (245, 222, 179, 1.0)),
    ("white", (255, 255, 255, 1.0)),
    ("whitesmoke", (245, 245, 245, 1.0)),
    ("yellow", (255, 255, 0, 1.0)),
    ("yellowgreen", (154, 205, 50, 1.0)),
];

fn parse_alpha(raw: &str, field: &str) -> Result<f64> {
    let t = raw.trim();
    let v = if let Some(p) = t.strip_suffix('%') {
        p.trim()
            .parse::<f64>()
            .map_err(|_| ToolError::field(field, "giá trị alpha không hợp lệ"))?
            / 100.0
    } else {
        t.parse::<f64>()
            .map_err(|_| ToolError::field(field, "giá trị alpha không hợp lệ"))?
    };
    Ok(v.clamp(0.0, 1.0))
}

fn split_func_args(inner: &str) -> (Vec<String>, Option<String>) {
    if let Some((left, alpha)) = inner.split_once('/') {
        let parts = if left.contains(',') {
            left.split(',').map(|s| s.trim().to_owned()).collect()
        } else {
            left.split_whitespace().map(str::to_owned).collect()
        };
        (parts, Some(alpha.trim().to_owned()))
    } else if inner.contains(',') {
        let mut parts: Vec<String> = inner.split(',').map(|s| s.trim().to_owned()).collect();
        let alpha = if parts.len() == 4 {
            Some(parts.pop().unwrap())
        } else {
            None
        };
        (parts, alpha)
    } else {
        (inner.split_whitespace().map(str::to_owned).collect(), None)
    }
}

fn parse_pct_or_num(raw: &str, scale_num: f64, field: &str) -> Result<f64> {
    let t = raw.trim();
    if let Some(p) = t.strip_suffix('%') {
        Ok(p.trim()
            .parse::<f64>()
            .map_err(|_| ToolError::field(field, "giá trị phần trăm không hợp lệ"))?
            / 100.0)
    } else {
        Ok(t.parse::<f64>()
            .map_err(|_| ToolError::field(field, "giá trị số màu không hợp lệ"))?
            / scale_num)
    }
}

fn parse_angle(raw: &str, field: &str) -> Result<f64> {
    let t = raw.trim();
    if let Some(d) = t.strip_suffix("deg") {
        d.trim().parse::<f64>()
    } else if let Some(r) = t.strip_suffix("rad") {
        r.trim().parse::<f64>().map(|v| v.to_degrees())
    } else if let Some(tr) = t.strip_suffix("turn") {
        tr.trim().parse::<f64>().map(|v| v * 360.0)
    } else {
        t.parse::<f64>()
    }
    .map_err(|_| ToolError::field(field, "góc màu không hợp lệ"))
}

pub fn parse_color_str(raw: &str, field: &str) -> Result<Rgb> {
    let trimmed = raw.trim();
    if let Some(hex) = trimmed.strip_prefix('#') {
        let h = hex.trim();
        let expand = |s: &str| {
            u8::from_str_radix(s, 16)
                .map_err(|_| ToolError::field(field, "mã màu hex không hợp lệ"))
        };
        return Ok(match h.len() {
            3 => Rgb {
                r: expand(&h[0..1].repeat(2))?,
                g: expand(&h[1..2].repeat(2))?,
                b: expand(&h[2..3].repeat(2))?,
                a: 1.0,
                has_alpha: false,
            },
            4 => Rgb {
                r: expand(&h[0..1].repeat(2))?,
                g: expand(&h[1..2].repeat(2))?,
                b: expand(&h[2..3].repeat(2))?,
                a: f64::from(expand(&h[3..4].repeat(2))?) / 255.0,
                has_alpha: true,
            },
            6 => Rgb {
                r: expand(&h[0..2])?,
                g: expand(&h[2..4])?,
                b: expand(&h[4..6])?,
                a: 1.0,
                has_alpha: false,
            },
            8 => Rgb {
                r: expand(&h[0..2])?,
                g: expand(&h[2..4])?,
                b: expand(&h[4..6])?,
                a: f64::from(expand(&h[6..8])?) / 255.0,
                has_alpha: true,
            },
            _ => return Err(ToolError::field(field, "mã màu hex không hợp lệ")),
        });
    }

    let lower = trimmed.to_ascii_lowercase();
    if let Ok(idx) = CSS_NAMED_COLORS.binary_search_by_key(&lower.as_str(), |(n, _)| *n) {
        let (_, (r, g, b, a)) = CSS_NAMED_COLORS[idx];
        return Ok(Rgb {
            r,
            g,
            b,
            a,
            has_alpha: a < 1.0,
        });
    }

    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
        .and_then(|s| s.strip_suffix(')'))
    {
        let (parts, alpha_opt) = split_func_args(inner);
        if parts.len() == 3 {
            let ch = |s: &str| -> Result<u8> {
                if let Some(p) = s.trim().strip_suffix('%') {
                    let v = p
                        .trim()
                        .parse::<f64>()
                        .map_err(|_| ToolError::field(field, "giá trị RGB không hợp lệ"))?;
                    Ok((v.clamp(0.0, 100.0) * 2.55).round() as u8)
                } else {
                    s.trim()
                        .parse::<u8>()
                        .map_err(|_| ToolError::field(field, "giá trị RGB phải từ 0..255"))
                }
            };
            let (a, has_alpha) = match alpha_opt {
                Some(ap) => (parse_alpha(&ap, field)?, true),
                None => (1.0, false),
            };
            return Ok(Rgb {
                r: ch(&parts[0])?,
                g: ch(&parts[1])?,
                b: ch(&parts[2])?,
                a,
                has_alpha,
            });
        }
    }

    if let Some(inner) = lower
        .strip_prefix("hsla(")
        .or_else(|| lower.strip_prefix("hsl("))
        .and_then(|s| s.strip_suffix(')'))
    {
        let (parts, alpha_opt) = split_func_args(inner);
        if parts.len() == 3 {
            let h = parse_angle(&parts[0], field)?;
            let s = parse_pct_or_num(&parts[1], 100.0, field)?.clamp(0.0, 1.0);
            let l = parse_pct_or_num(&parts[2], 100.0, field)?.clamp(0.0, 1.0);
            let (a, has_alpha) = match alpha_opt {
                Some(ap) => (parse_alpha(&ap, field)?, true),
                None => (1.0, false),
            };
            let (r, g, b) = hsl_to_rgb(h, s, l);
            return Ok(Rgb {
                r,
                g,
                b,
                a,
                has_alpha,
            });
        }
    }

    if let Some(inner) = lower
        .strip_prefix("hsv(")
        .or_else(|| lower.strip_prefix("hsb("))
        .and_then(|s| s.strip_suffix(')'))
    {
        let (parts, alpha_opt) = split_func_args(inner);
        if parts.len() == 3 {
            let h = parse_angle(&parts[0], field)?;
            let s = parse_pct_or_num(&parts[1], 100.0, field)?.clamp(0.0, 1.0);
            let v = parse_pct_or_num(&parts[2], 100.0, field)?.clamp(0.0, 1.0);
            let (a, has_alpha) = match alpha_opt {
                Some(ap) => (parse_alpha(&ap, field)?, true),
                None => (1.0, false),
            };
            let (r, g, b) = hsv_to_rgb(h, s, v);
            return Ok(Rgb {
                r,
                g,
                b,
                a,
                has_alpha,
            });
        }
    }

    if let Some(inner) = lower.strip_prefix("hwb(").and_then(|s| s.strip_suffix(')')) {
        let (parts, alpha_opt) = split_func_args(inner);
        if parts.len() == 3 {
            let h = parse_angle(&parts[0], field)?;
            let w = parse_pct_or_num(&parts[1], 100.0, field)?.clamp(0.0, 1.0);
            let bk = parse_pct_or_num(&parts[2], 100.0, field)?.clamp(0.0, 1.0);
            let (a, has_alpha) = match alpha_opt {
                Some(ap) => (parse_alpha(&ap, field)?, true),
                None => (1.0, false),
            };
            let (r, g, b) = hwb_to_rgb(h, w, bk);
            return Ok(Rgb {
                r,
                g,
                b,
                a,
                has_alpha,
            });
        }
    }

    if let Some(inner) = lower
        .strip_prefix("cmyk(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split([',', ' ']).filter(|s| !s.is_empty()).collect();
        if parts.len() == 4 {
            let c = parse_pct_or_num(parts[0], 100.0, field)?.clamp(0.0, 1.0);
            let m = parse_pct_or_num(parts[1], 100.0, field)?.clamp(0.0, 1.0);
            let y = parse_pct_or_num(parts[2], 100.0, field)?.clamp(0.0, 1.0);
            let k = parse_pct_or_num(parts[3], 100.0, field)?.clamp(0.0, 1.0);
            let r = ((1.0 - c) * (1.0 - k) * 255.0).round() as u8;
            let g = ((1.0 - m) * (1.0 - k) * 255.0).round() as u8;
            let b = ((1.0 - y) * (1.0 - k) * 255.0).round() as u8;
            return Ok(Rgb {
                r,
                g,
                b,
                a: 1.0,
                has_alpha: false,
            });
        }
    }

    if let Some(inner) = lower
        .strip_prefix("oklch(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (parts, alpha_opt) = split_func_args(inner);
        if parts.len() == 3 {
            let l = parse_pct_or_num(&parts[0], 1.0, field)?.clamp(0.0, 1.0);
            let c = parse_pct_or_num(&parts[1], 1.0, field)?.max(0.0);
            let h = parse_angle(&parts[2], field)?;
            let (a, has_alpha) = match alpha_opt {
                Some(ap) => (parse_alpha(&ap, field)?, true),
                None => (1.0, false),
            };
            let (r, g, b) = oklch_to_rgb(l, c, h);
            return Ok(Rgb {
                r,
                g,
                b,
                a,
                has_alpha,
            });
        }
    }

    if let Some(inner) = lower.strip_prefix("lab(").and_then(|s| s.strip_suffix(')')) {
        let (parts, alpha_opt) = split_func_args(inner);
        if parts.len() == 3 {
            let l = parse_pct_or_num(&parts[0], 1.0, field)?;
            let la = parts[1]
                .parse::<f64>()
                .map_err(|_| ToolError::field(field, "giá trị Lab a không hợp lệ"))?;
            let lb = parts[2]
                .parse::<f64>()
                .map_err(|_| ToolError::field(field, "giá trị Lab b không hợp lệ"))?;
            let (a, has_alpha) = match alpha_opt {
                Some(ap) => (parse_alpha(&ap, field)?, true),
                None => (1.0, false),
            };
            let (r, g, b) = lab_to_rgb(l, la, lb);
            return Ok(Rgb {
                r,
                g,
                b,
                a,
                has_alpha,
            });
        }
    }

    Err(ToolError::field(
        field,
        "màu phải là hex, tên CSS, rgb/hsl/hsv/hwb/cmyk/oklch/lab",
    ))
}

pub fn parse_color(input: &Value, keys: &[&str]) -> Result<Rgb> {
    let raw = str_field(input, keys).unwrap_or("#0f766e");
    parse_color_str(raw, keys[0])
}

pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp {
        h if h < 1.0 => (c, x, 0.0),
        h if h < 2.0 => (x, c, 0.0),
        h if h < 3.0 => (0.0, c, x),
        h if h < 4.0 => (0.0, x, c),
        h if h < 5.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    (
        ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

pub fn rgb_to_hsl(c: Rgb) -> (f64, f64, f64) {
    let r = f64::from(c.r) / 255.0;
    let g = f64::from(c.g) / 255.0;
    let b = f64::from(c.b) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f64::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
    } else if max == g {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    };
    (h, s, l)
}

fn hsv_to_rgb(h: f64, s: f64, v: f64) -> (u8, u8, u8) {
    let l = v * (1.0 - s / 2.0);
    let sl = if l == 0.0 || l == 1.0 {
        0.0
    } else {
        (v - l) / l.min(1.0 - l)
    };
    hsl_to_rgb(h, sl, l)
}

fn rgb_to_hsv(c: Rgb) -> (f64, f64, f64) {
    let (h, _, _) = rgb_to_hsl(c);
    let r = f64::from(c.r) / 255.0;
    let g = f64::from(c.g) / 255.0;
    let b = f64::from(c.b) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let s = if max == 0.0 { 0.0 } else { (max - min) / max };
    (h, s, max)
}

fn hwb_to_rgb(h: f64, w: f64, b: f64) -> (u8, u8, u8) {
    if w + b >= 1.0 {
        let gray = ((w / (w + b)) * 255.0).round() as u8;
        return (gray, gray, gray);
    }
    let (r0, g0, b0) = hsl_to_rgb(h, 1.0, 0.5);
    let scale = 1.0 - w - b;
    (
        ((f64::from(r0) / 255.0 * scale + w) * 255.0).round() as u8,
        ((f64::from(g0) / 255.0 * scale + w) * 255.0).round() as u8,
        ((f64::from(b0) / 255.0 * scale + w) * 255.0).round() as u8,
    )
}

fn rgb_to_hwb(c: Rgb) -> (f64, f64, f64) {
    let (h, _, _) = rgb_to_hsl(c);
    let w = f64::from(c.r.min(c.g).min(c.b)) / 255.0;
    let b = 1.0 - f64::from(c.r.max(c.g).max(c.b)) / 255.0;
    (h, w, b)
}

fn rgb_to_cmyk(c: Rgb) -> (f64, f64, f64, f64) {
    let r = f64::from(c.r) / 255.0;
    let g = f64::from(c.g) / 255.0;
    let b = f64::from(c.b) / 255.0;
    let k = 1.0 - r.max(g).max(b);
    if (1.0 - k).abs() < 1e-9 {
        return (0.0, 0.0, 0.0, 1.0);
    }
    (
        (1.0 - r - k) / (1.0 - k),
        (1.0 - g - k) / (1.0 - k),
        (1.0 - b - k) / (1.0 - k),
        k,
    )
}

fn srgb_to_lin(v: u8) -> f64 {
    let x = f64::from(v) / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

fn lin_to_srgb(x: f64) -> u8 {
    let x = x.clamp(0.0, 1.0);
    let s = if x <= 0.003_130_8 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

fn rgb_to_oklch(c: Rgb) -> (f64, f64, f64) {
    let r = srgb_to_lin(c.r);
    let g = srgb_to_lin(c.g);
    let b = srgb_to_lin(c.b);
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    let ok_l = 0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s;
    let ok_a = 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s;
    let ok_b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s;
    let ch = ok_a.hypot(ok_b);
    let hue = if ch < 1e-6 {
        0.0
    } else {
        ok_b.atan2(ok_a).to_degrees().rem_euclid(360.0)
    };
    (ok_l, ch, hue)
}

fn oklch_to_rgb(ok_l: f64, ch: f64, hue_deg: f64) -> (u8, u8, u8) {
    let h = hue_deg.to_radians();
    let ok_a = ch * h.cos();
    let ok_b = ch * h.sin();
    let l_ = ok_l + 0.396_337_777_4 * ok_a + 0.215_803_757_3 * ok_b;
    let m_ = ok_l - 0.105_561_345_8 * ok_a - 0.063_854_172_8 * ok_b;
    let s_ = ok_l - 0.089_484_177_5 * ok_a - 1.291_485_548_0 * ok_b;
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    let r = 4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s;
    let g = -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s;
    let b = -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s;
    (lin_to_srgb(r), lin_to_srgb(g), lin_to_srgb(b))
}

fn rgb_to_lab(c: Rgb) -> (f64, f64, f64) {
    let r = srgb_to_lin(c.r);
    let g = srgb_to_lin(c.g);
    let b = srgb_to_lin(c.b);
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f64| {
        if t > 0.008_856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    (116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz))
}

fn lab_to_rgb(l: f64, a: f64, b: f64) -> (u8, u8, u8) {
    let fy = (l + 16.0) / 116.0;
    let fx = a / 500.0 + fy;
    let fz = fy - b / 200.0;
    let finv = |t: f64| {
        let t3 = t * t * t;
        if t3 > 0.008_856 {
            t3
        } else {
            (t - 16.0 / 116.0) / 7.787
        }
    };
    let x = finv(fx) * 0.95047;
    let y = finv(fy);
    let z = finv(fz) * 1.08883;
    let r = 3.2406 * x - 1.5372 * y - 0.4986 * z;
    let g = -0.9689 * x + 1.8758 * y + 0.0415 * z;
    let bl = 0.0557 * x - 0.2040 * y + 1.0570 * z;
    (lin_to_srgb(r), lin_to_srgb(g), lin_to_srgb(bl))
}

pub fn luminance(c: Rgb) -> f64 {
    0.2126 * srgb_to_lin(c.r) + 0.7152 * srgb_to_lin(c.g) + 0.0722 * srgb_to_lin(c.b)
}

pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (l1, l2) = (luminance(a), luminance(b));
    let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    Rgb {
        r: (f64::from(a.r) + (f64::from(b.r) - f64::from(a.r)) * t).round() as u8,
        g: (f64::from(a.g) + (f64::from(b.g) - f64::from(a.g)) * t).round() as u8,
        b: (f64::from(a.b) + (f64::from(b.b) - f64::from(a.b)) * t).round() as u8,
        a: a.a + (b.a - a.a) * t,
        has_alpha: a.has_alpha || b.has_alpha,
    }
}

pub fn tailwind_scale(base: Rgb) -> Value {
    let white = Rgb {
        r: 255,
        g: 255,
        b: 255,
        a: 1.0,
        has_alpha: false,
    };
    let black = Rgb {
        r: 0,
        g: 0,
        b: 0,
        a: 1.0,
        has_alpha: false,
    };
    json!({
        "50": mix(base, white, 0.92).hex6(),
        "100": mix(base, white, 0.82).hex6(),
        "200": mix(base, white, 0.65).hex6(),
        "300": mix(base, white, 0.45).hex6(),
        "400": mix(base, white, 0.22).hex6(),
        "500": base.hex6(),
        "600": mix(base, black, 0.16).hex6(),
        "700": mix(base, black, 0.32).hex6(),
        "800": mix(base, black, 0.50).hex6(),
        "900": mix(base, black, 0.68).hex6(),
        "950": mix(base, black, 0.82).hex6(),
    })
}

pub fn palette_obj(base: Rgb) -> Value {
    let (h, s, l) = rgb_to_hsl(base);
    let rotate = |deg: f64| {
        let (r, g, b) = hsl_to_rgb(h + deg, s, l);
        Rgb {
            r,
            g,
            b,
            a: base.a,
            has_alpha: base.has_alpha,
        }
        .hex()
    };
    let white = Rgb {
        r: 255,
        g: 255,
        b: 255,
        a: 1.0,
        has_alpha: false,
    };
    let black = Rgb {
        r: 0,
        g: 0,
        b: 0,
        a: 1.0,
        has_alpha: false,
    };
    json!({
        "base": base.hex(),
        "complement": rotate(180.0),
        "analogous": [rotate(-30.0), rotate(30.0)],
        "split_complementary": [rotate(150.0), rotate(210.0)],
        "triadic": [rotate(120.0), rotate(240.0)],
        "tetradic": [rotate(90.0), rotate(180.0), rotate(270.0)],
        "monochromatic": [
            mix(base, white, 0.6).hex6(),
            mix(base, white, 0.3).hex6(),
            base.hex6(),
            mix(base, black, 0.25).hex6(),
            mix(base, black, 0.5).hex6(),
        ],
        "tints": [mix(base, white, 0.2).hex6(), mix(base, white, 0.4).hex6(), mix(base, white, 0.6).hex6(), mix(base, white, 0.8).hex6()],
        "shades": [mix(base, black, 0.2).hex6(), mix(base, black, 0.4).hex6(), mix(base, black, 0.6).hex6(), mix(base, black, 0.8).hex6()],
        "tailwind": tailwind_scale(base)
    })
}

fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn r4(v: f64) -> f64 {
    (v * 10000.0).round() / 10000.0
}

fn color_details(c: Rgb) -> Value {
    let (h, s, l) = rgb_to_hsl(c);
    let (hv, sv, vv) = rgb_to_hsv(c);
    let (hw, ww, bw) = rgb_to_hwb(c);
    let (cc, mm, yy, kk) = rgb_to_cmyk(c);
    let (ol, oc, oh) = rgb_to_oklch(c);
    let (la, lb, lc) = rgb_to_lab(c);
    let white = Rgb {
        r: 255,
        g: 255,
        b: 255,
        a: 1.0,
        has_alpha: false,
    };
    let black = Rgb {
        r: 0,
        g: 0,
        b: 0,
        a: 1.0,
        has_alpha: false,
    };
    let cw = contrast(c, white);
    let cb = contrast(c, black);
    let named = CSS_NAMED_COLORS
        .iter()
        .find(|(_, (r, g, b, _))| *r == c.r && *g == c.g && *b == c.b && c.a >= 0.999)
        .map(|(n, _)| *n);
    json!({
        "hex": c.hex(),
        "hex6": c.hex6(),
        "alpha": r2(c.a),
        "rgb": [c.r, c.g, c.b],
        "rgb_css": c.rgba_css(None),
        "hsl": [h.round(), (s * 100.0).round(), (l * 100.0).round()],
        "hsl_css": format!("hsl({:.0}, {:.0}%, {:.0}%)", h.round(), (s * 100.0).round(), (l * 100.0).round()),
        "hsv": [hv.round(), (sv * 100.0).round(), (vv * 100.0).round()],
        "hwb": [hw.round(), (ww * 100.0).round(), (bw * 100.0).round()],
        "cmyk": [(cc * 100.0).round(), (mm * 100.0).round(), (yy * 100.0).round(), (kk * 100.0).round()],
        "oklch": [r4(ol), r4(oc), r2(oh)],
        "oklch_css": format!("oklch({:.4} {:.4} {:.1})", ol, oc, oh),
        "lab": [r2(la), r2(lb), r2(lc)],
        "lab_css": format!("lab({:.1} {:.1} {:.1})", la, lb, lc),
        "named": named,
        "luminance": r4(luminance(c)),
        "contrast_white": r2(cw),
        "contrast_black": r2(cb),
        "best_text_color": if cw >= cb { "#ffffff" } else { "#000000" }
    })
}

pub fn run_color_picker(input: &Value) -> Result<ToolOutput> {
    let c = parse_color(input, &["color", "hex"])?;
    let mut obj = color_details(c);
    obj["palette"] = palette_obj(c);
    Ok(ToolOutput::json(obj))
}

pub fn run_color_palette(input: &Value) -> Result<ToolOutput> {
    let base = parse_color(input, &["color", "hex", "base"])?;
    let mode = str_field(input, &["mode", "harmony", "type"])
        .unwrap_or("analogous")
        .trim()
        .to_ascii_lowercase();
    let count = u64_or(input, "count", 5).clamp(2, 12) as usize;
    let (h, s, l) = rgb_to_hsl(base);
    let rot = |deg: f64, l_off: f64| {
        let (r, g, b) = hsl_to_rgb(h + deg, s, (l + l_off).clamp(0.08, 0.94));
        Rgb {
            r,
            g,
            b,
            a: 1.0,
            has_alpha: false,
        }
    };

    let mut colors: Vec<Rgb> = match mode.as_str() {
        "complementary" | "complement" => {
            vec![
                rot(0.0, 0.12),
                rot(0.0, 0.0),
                rot(0.0, -0.14),
                rot(180.0, 0.1),
                rot(180.0, 0.0),
            ]
        }
        "split-complementary" | "split" => {
            vec![
                rot(0.0, 0.14),
                rot(0.0, 0.0),
                rot(150.0, 0.0),
                rot(210.0, 0.0),
                rot(180.0, -0.15),
            ]
        }
        "triadic" => {
            vec![
                rot(0.0, 0.0),
                rot(0.0, 0.18),
                rot(120.0, 0.0),
                rot(240.0, 0.0),
                rot(120.0, -0.16),
            ]
        }
        "tetradic" => {
            vec![
                rot(0.0, 0.0),
                rot(90.0, 0.0),
                rot(180.0, 0.0),
                rot(270.0, 0.0),
                rot(0.0, 0.22),
            ]
        }
        "monochromatic" | "mono" => {
            vec![
                rot(0.0, 0.26),
                rot(0.0, 0.13),
                base,
                rot(0.0, -0.13),
                rot(0.0, -0.26),
            ]
        }
        "shades" => {
            let black = Rgb {
                r: 0,
                g: 0,
                b: 0,
                a: 1.0,
                has_alpha: false,
            };
            vec![
                base,
                mix(base, black, 0.18),
                mix(base, black, 0.36),
                mix(base, black, 0.54),
                mix(base, black, 0.72),
            ]
        }
        "tints" => {
            let white = Rgb {
                r: 255,
                g: 255,
                b: 255,
                a: 1.0,
                has_alpha: false,
            };
            vec![
                base,
                mix(base, white, 0.2),
                mix(base, white, 0.4),
                mix(base, white, 0.6),
                mix(base, white, 0.8),
            ]
        }
        _ => vec![
            rot(-60.0, 0.0),
            rot(-30.0, 0.0),
            base,
            rot(30.0, 0.0),
            rot(60.0, 0.0),
        ],
    };
    while colors.len() < count {
        let step = colors.len() as f64 * 25.0;
        colors.push(rot(step, 0.0));
    }
    colors.truncate(count);

    let css_vars = colors
        .iter()
        .enumerate()
        .map(|(i, c)| format!("  --color-{}: {};", i + 1, c.hex6()))
        .collect::<Vec<_>>()
        .join("\n");
    let css = format!(":root {{\n{css_vars}\n}}");
    let scss = colors
        .iter()
        .enumerate()
        .map(|(i, c)| format!("$color-{}: {};", i + 1, c.hex6()))
        .collect::<Vec<_>>()
        .join("\n");

    let sw = 120usize;
    let total_w = (sw * colors.len()) as u32;
    let total_h = 160u32;
    let mut rects = String::new();
    for (i, c) in colors.iter().enumerate() {
        let x = i * sw;
        let lum = luminance(*c);
        let label_col = if lum > 0.35 { "#111111" } else { "#ffffff" };
        rects.push_str(&format!(
            r##"<rect x="{x}" y="0" width="{sw}" height="{total_h}" fill="{}"/><text x="{}" y="138" font-family="Noto Sans" font-size="13" font-weight="700" text-anchor="middle" fill="{label_col}">{}</text>"##,
            c.hex6(),
            x + sw / 2,
            c.hex6()
        ));
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{total_w}" height="{total_h}" viewBox="0 0 {total_w} {total_h}">{rects}</svg>"#
    );
    let mut artifacts = vec![Artifact::new(
        "palette.svg",
        "image/svg+xml",
        svg.as_bytes().to_vec(),
    )];
    if let Ok(tree) = resvg::usvg::Tree::from_str(&svg, &usvg_options()) {
        if let Some(mut pix) = resvg::tiny_skia::Pixmap::new(total_w, total_h) {
            resvg::render(
                &tree,
                resvg::tiny_skia::Transform::identity(),
                &mut pix.as_mut(),
            );
            if let Ok(png) = pix.encode_png() {
                artifacts.push(Artifact::new("palette.png", "image/png", png));
            }
        }
    }

    Ok(ToolOutput {
        result: json!({
            "mode": mode,
            "base": base.hex(),
            "colors": colors.iter().map(|c| color_details(*c)).collect::<Vec<_>>(),
            "palette": palette_obj(base),
            "css": css,
            "scss": scss,
            "tailwind": tailwind_scale(base)
        }),
        artifacts,
        warnings: Vec::new(),
    })
}

fn suggest_accessible_fg(fg: Rgb, bg: Rgb, target_ratio: f64) -> String {
    if contrast(fg, bg) >= target_ratio {
        return fg.hex6();
    }
    let bg_lum = luminance(bg);
    let target_end = if bg_lum > 0.179 {
        Rgb {
            r: 0,
            g: 0,
            b: 0,
            a: 1.0,
            has_alpha: false,
        }
    } else {
        Rgb {
            r: 255,
            g: 255,
            b: 255,
            a: 1.0,
            has_alpha: false,
        }
    };
    let mut best = target_end;
    for step in 1..=100 {
        let cand = mix(fg, target_end, f64::from(step) / 100.0);
        if contrast(cand, bg) >= target_ratio {
            best = cand;
            break;
        }
    }
    best.hex6()
}

pub fn run_contrast_checker(input: &Value) -> Result<ToolOutput> {
    let fg = parse_color(input, &["foreground", "fg", "color"])?;
    let bg = parse_color(input, &["background", "bg", "color2"])?;
    let ratio = contrast(fg, bg);
    Ok(ToolOutput::json(json!({
        "ratio": r2(ratio),
        "aa": ratio >= 4.5,
        "aaa": ratio >= 7.0,
        "aa_large": ratio >= 3.0,
        "aaa_large": ratio >= 4.5,
        "ui_components": ratio >= 3.0,
        "foreground": fg.hex(),
        "background": bg.hex(),
        "suggested_aa": suggest_accessible_fg(fg, bg, 4.5),
        "suggested_aaa": suggest_accessible_fg(fg, bg, 7.0),
    })))
}
