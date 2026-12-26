//! Random picker/shuffler/teams, multi-number/lottery RNG, RPG dice notation parser,
//! weighted VN/EN name generator, and multi-style palette generator (HEX/RGB/HSL/CMYK/OKLCH).

use super::{hsl_to_rgb, int};
use crate::common::*;
use omni_utility_core::{Result, ToolError, ToolOutput};
use rand::seq::{IndexedRandom as _, SliceRandom as _};
use rand::{Rng as _, SeedableRng as _};
use serde_json::{json, Value};
use std::collections::HashSet;

enum FlexRng {
    Seeded(Box<rand::rngs::StdRng>),
    Os(rand::rngs::ThreadRng),
}

impl rand::RngCore for FlexRng {
    fn next_u32(&mut self) -> u32 {
        match self {
            Self::Seeded(r) => r.next_u32(),
            Self::Os(r) => r.next_u32(),
        }
    }
    fn next_u64(&mut self) -> u64 {
        match self {
            Self::Seeded(r) => r.next_u64(),
            Self::Os(r) => r.next_u64(),
        }
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        match self {
            Self::Seeded(r) => r.fill_bytes(dest),
            Self::Os(r) => r.fill_bytes(dest),
        }
    }
}

// Weighted Vietnamese surnames (~approx national distribution)
const VN_SURNAMES: &[(&str, u32)] = &[
    ("Nguyễn", 380),
    ("Trần", 110),
    ("Lê", 95),
    ("Phạm", 70),
    ("Hoàng", 51),
    ("Huỳnh", 45),
    ("Phan", 42),
    ("Vũ", 39),
    ("Võ", 38),
    ("Đặng", 21),
    ("Bùi", 20),
    ("Đỗ", 14),
    ("Hồ", 13),
    ("Ngô", 13),
    ("Dương", 10),
    ("Lý", 9),
    ("Đào", 6),
    ("Đinh", 6),
    ("Vương", 5),
    ("Trịnh", 5),
    ("Trương", 5),
    ("Lâm", 4),
    ("Phùng", 4),
    ("Mai", 4),
    ("Tô", 3),
    ("Hà", 3),
    ("Tạ", 3),
    ("Thái", 3),
    ("Châu", 3),
    ("Cao", 3),
    ("Quách", 2),
    ("La", 2),
    ("Tăng", 2),
    ("Lưu", 2),
];

const VN_MIDDLE_MALE: &[&str] = &[
    "Văn", "Minh", "Hoàng", "Quốc", "Đức", "Thanh", "Hữu", "Quang", "Ngọc", "Tuấn", "Xuân", "Anh",
    "Gia", "Bảo", "Nhật", "Trọng", "Thành", "Công", "Hải", "Thế", "Khánh", "Mạnh", "Trung", "Hồng",
];

const VN_MIDDLE_FEMALE: &[&str] = &[
    "Thị", "Ngọc", "Thanh", "Minh", "Thu", "Phương", "Khánh", "Bảo", "Gia", "Kim", "Anh", "Hồng",
    "Hoài", "Thảo", "Diễm", "Mỹ", "Quỳnh", "Ánh", "Yến", "Tuyết", "Lan", "Mai", "Cẩm", "Nhật",
];

const VN_GIVEN_MALE: &[&str] = &[
    "An",
    "Anh",
    "Bách",
    "Bảo",
    "Bình",
    "Cường",
    "Dũng",
    "Dương",
    "Đạt",
    "Đức",
    "Hải",
    "Hào",
    "Hiếu",
    "Hoàng",
    "Hùng",
    "Huy",
    "Hưng",
    "Khang",
    "Khánh",
    "Khoa",
    "Khôi",
    "Kiên",
    "Kiệt",
    "Lâm",
    "Long",
    "Lộc",
    "Mạnh",
    "Minh",
    "Nam",
    "Nghĩa",
    "Nhân",
    "Nhật",
    "Phong",
    "Phúc",
    "Phước",
    "Quân",
    "Quang",
    "Quốc",
    "Sơn",
    "Tài",
    "Tâm",
    "Tân",
    "Thái",
    "Thành",
    "Thắng",
    "Thịnh",
    "Thông",
    "Thuận",
    "Tiến",
    "Toàn",
    "Trí",
    "Trọng",
    "Trung",
    "Trường",
    "Tú",
    "Tuấn",
    "Tùng",
    "Việt",
    "Vinh",
    "Vũ",
];

const VN_GIVEN_FEMALE: &[&str] = &[
    "An",
    "Anh",
    "Ánh",
    "Bích",
    "Châu",
    "Chi",
    "Cúc",
    "Diệp",
    "Diệu",
    "Dung",
    "Duyên",
    "Giang",
    "Hà",
    "Hân",
    "Hạnh",
    "Hiền",
    "Hoa",
    "Hoài",
    "Hồng",
    "Hương",
    "Huyền",
    "Khanh",
    "Khánh",
    "Khuê",
    "Lan",
    "Linh",
    "Loan",
    "Ly",
    "Mai",
    "Minh",
    "My",
    "Nga",
    "Ngân",
    "Ngọc",
    "Nhi",
    "Nhung",
    "Nữ",
    "Oanh",
    "Phương",
    "Phượng",
    "Quyên",
    "Quỳnh",
    "San",
    "Tâm",
    "Thanh",
    "Thảo",
    "Thi",
    "Thơ",
    "Thu",
    "Thư",
    "Thúy",
    "Thủy",
    "Tiên",
    "Trang",
    "Trâm",
    "Trinh",
    "Trúc",
    "Tú",
    "Tuyết",
    "Uyên",
    "Vân",
    "Vi",
    "Vy",
    "Xuân",
    "Yến",
];

const EN_FIRST_MALE: &[&str] = &[
    "Liam",
    "Noah",
    "Oliver",
    "James",
    "Elijah",
    "Lucas",
    "Mason",
    "Ethan",
    "Logan",
    "Alexander",
    "Henry",
    "Benjamin",
    "Daniel",
    "Matthew",
    "David",
    "Joseph",
    "Samuel",
    "Owen",
    "Jack",
    "Leo",
];

const EN_FIRST_FEMALE: &[&str] = &[
    "Olivia",
    "Emma",
    "Charlotte",
    "Amelia",
    "Sophia",
    "Mia",
    "Isabella",
    "Ava",
    "Evelyn",
    "Harper",
    "Luna",
    "Camila",
    "Sofia",
    "Scarlett",
    "Grace",
    "Chloe",
    "Victoria",
    "Hannah",
    "Lily",
    "Zoe",
];

const EN_LAST: &[&str] = &[
    "Smith",
    "Johnson",
    "Williams",
    "Brown",
    "Jones",
    "Garcia",
    "Miller",
    "Davis",
    "Rodriguez",
    "Martinez",
    "Hernandez",
    "Lopez",
    "Gonzalez",
    "Wilson",
    "Anderson",
    "Thomas",
    "Taylor",
    "Moore",
    "Jackson",
    "Martin",
];

fn pick_weighted<'a>(pool: &[(&'a str, u32)], rng: &mut FlexRng) -> &'a str {
    let total: u32 = pool.iter().map(|(_, w)| *w).sum();
    let mut target = rng.random_range(0..total.max(1));
    for &(item, w) in pool {
        if target < w {
            return item;
        }
        target -= w;
    }
    pool[0].0
}

fn parse_dice_notation(raw: &str) -> Result<(i64, i64, i64)> {
    let s = raw.trim().to_ascii_lowercase().replace(' ', "");
    let (dice_part, mod_val) = if let Some(idx) = s.rfind('+') {
        let m: i64 = s[idx + 1..]
            .parse()
            .map_err(|_| ToolError::field("notation", "invalid dice notation"))?;
        (&s[..idx], m)
    } else if let Some(idx) = s.rfind('-') {
        let m: i64 = s[idx..]
            .parse()
            .map_err(|_| ToolError::field("notation", "invalid dice notation"))?;
        (&s[..idx], m)
    } else {
        (s.as_str(), 0)
    };
    let (cnt_s, sides_s) = dice_part.split_once('d').ok_or_else(|| {
        ToolError::field(
            "notation",
            "dice notation must be in NdS format, e.g. 3d6+2",
        )
    })?;
    let count = if cnt_s.is_empty() {
        1
    } else {
        cnt_s
            .parse::<i64>()
            .map_err(|_| ToolError::field("notation", "invalid number of dice"))?
    };
    let sides = if sides_s == "%" {
        100
    } else {
        sides_s
            .parse::<i64>()
            .map_err(|_| ToolError::field("notation", "invalid number of die sides"))?
    };
    Ok((count.clamp(1, 100), sides.clamp(2, 1_000_000), mod_val))
}

fn rgb_to_oklch_tuple(r: u8, g: u8, b: u8) -> [f64; 3] {
    let lin = |v: u8| {
        let x = f64::from(v) / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    let (lr, lg, lb) = (lin(r), lin(g), lin(b));
    let l = (0.412_221_470_8 * lr + 0.536_332_536_3 * lg + 0.051_445_992_9 * lb).cbrt();
    let m = (0.211_903_498_2 * lr + 0.680_699_545_1 * lg + 0.107_396_956_6 * lb).cbrt();
    let s = (0.088_302_461_9 * lr + 0.281_718_837_6 * lg + 0.629_978_700_5 * lb).cbrt();
    let ok_l = 0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s;
    let ok_a = 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s;
    let ok_b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s;
    let c = ok_a.hypot(ok_b);
    let h = if c < 1e-6 {
        0.0
    } else {
        ok_b.atan2(ok_a).to_degrees().rem_euclid(360.0)
    };
    [
        (ok_l * 1000.0).round() / 1000.0,
        (c * 1000.0).round() / 1000.0,
        (h * 10.0).round() / 10.0,
    ]
}

fn rgb_to_cmyk_arr(r: u8, g: u8, b: u8) -> [u64; 4] {
    let rf = f64::from(r) / 255.0;
    let gf = f64::from(g) / 255.0;
    let bf = f64::from(b) / 255.0;
    let k = 1.0 - rf.max(gf).max(bf);
    if (1.0 - k).abs() < 1e-9 {
        return [0, 0, 0, 100];
    }
    [
        ((1.0 - rf - k) / (1.0 - k) * 100.0).round() as u64,
        ((1.0 - gf - k) / (1.0 - k) * 100.0).round() as u64,
        ((1.0 - bf - k) / (1.0 - k) * 100.0).round() as u64,
        (k * 100.0).round() as u64,
    ]
}

pub fn run(slug: &str, input: &Value) -> Result<ToolOutput> {
    let explicit_seed = input.get("seed").and_then(Value::as_u64).or_else(|| {
        input
            .get("seed")
            .and_then(Value::as_str)
            .and_then(|s| s.trim().parse().ok())
    });
    let mut rng = match explicit_seed {
        Some(s) => FlexRng::Seeded(Box::new(rand::rngs::StdRng::seed_from_u64(s))),
        None => FlexRng::Os(rand::rng()),
    };

    let out = match slug {
        "random-wheel" => {
            let mut items: Vec<String> =
                if let Some(arr) = input.get("items").and_then(Value::as_array) {
                    arr.iter()
                        .filter_map(|v| {
                            v.as_str()
                                .map(ToOwned::to_owned)
                                .or_else(|| v.as_i64().map(|x| x.to_string()))
                        })
                        .collect()
                } else if let Some(txt) = str_field(input, &["items", "text", "list"]) {
                    txt.split(['\n', ','])
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToOwned::to_owned)
                        .collect()
                } else {
                    Vec::new()
                };
            if bool_or(input, "dedup", false) {
                let mut seen = HashSet::new();
                items.retain(|x| seen.insert(x.clone()));
            }
            if items.is_empty() {
                return Err(ToolError::field("items", "item list is required"));
            }
            let mode = str_field(input, &["mode"]).unwrap_or("pick");
            if mode == "shuffle" {
                let mut shuffled = items.clone();
                shuffled.shuffle(&mut rng);
                json!({"mode": "shuffle", "items": shuffled, "pick": shuffled.first(), "seed": explicit_seed})
            } else if mode == "teams" || input.get("teams").is_some() {
                let tcount =
                    int(input, &["teams", "team_count"], 2).clamp(1, items.len() as i64) as usize;
                let mut shuffled = items.clone();
                shuffled.shuffle(&mut rng);
                let mut teams = vec![Vec::<String>::new(); tcount];
                for (i, item) in shuffled.into_iter().enumerate() {
                    teams[i % tcount].push(item);
                }
                json!({"mode": "teams", "teams": teams, "pick": teams.first().and_then(|t| t.first()), "seed": explicit_seed})
            } else {
                let count = int(input, &["count"], 1).clamp(1, items.len() as i64) as usize;
                let mut pool = items.clone();
                pool.shuffle(&mut rng);
                let picks: Vec<String> = pool.into_iter().take(count).collect();
                json!({"mode": "pick", "pick": picks[0], "picks": picks, "seed": explicit_seed})
            }
        }
        "random-number-generator" => {
            let preset = str_field(input, &["preset"]).unwrap_or("");
            let (min, max, count, unique) = match preset {
                "vietlott_645" | "6/45" => (1i64, 45i64, 6usize, true),
                "vietlott_655" | "6/55" => (1i64, 55i64, 6usize, true),
                _ => (
                    int(input, &["min"], 1),
                    int(input, &["max"], 100),
                    int(input, &["count"], 1).clamp(1, 10_000) as usize,
                    bool_or(input, "unique", false),
                ),
            };
            if min > max {
                return Err(ToolError::field("min", "min must not be greater than max"));
            }
            let decimals = int(input, &["decimals"], 0).clamp(0, 6) as u32;
            let sort = str_field(input, &["sort"]).unwrap_or("");
            if decimals > 0 {
                let mut vals: Vec<f64> = (0..count)
                    .map(|_| {
                        let f: f64 = rng.random_range(min as f64..=max as f64);
                        let p = 10_f64.powi(decimals as i32);
                        (f * p).round() / p
                    })
                    .collect();
                if sort == "asc" {
                    vals.sort_by(|a, b| a.total_cmp(b));
                } else if sort == "desc" {
                    vals.sort_by(|a, b| b.total_cmp(a));
                }
                json!({"number": vals[0], "numbers": vals, "count": count, "seed": explicit_seed})
            } else {
                let span = (i128::from(max) - i128::from(min) + 1) as u128;
                if unique && (count as u128) > span {
                    return Err(ToolError::field(
                        "count",
                        "count exceeds the number of unique values in range",
                    ));
                }
                let mut vals: Vec<i64> = if unique {
                    let mut chosen = HashSet::with_capacity(count);
                    let mut out = Vec::with_capacity(count);
                    if span <= 20_000 {
                        let mut pool: Vec<i64> = (min..=max).collect();
                        pool.shuffle(&mut rng);
                        out.extend(pool.into_iter().take(count));
                    } else {
                        while out.len() < count {
                            let x = rng.random_range(min..=max);
                            if chosen.insert(x) {
                                out.push(x);
                            }
                        }
                    }
                    out
                } else {
                    (0..count).map(|_| rng.random_range(min..=max)).collect()
                };
                if sort == "asc" {
                    vals.sort_unstable();
                } else if sort == "desc" {
                    vals.sort_unstable_by(|a, b| b.cmp(a));
                }
                json!({"number": vals[0], "numbers": vals, "count": count, "seed": explicit_seed})
            }
        }
        "dice-roller" => {
            let (n, sides, modifier) = if let Some(not) = str_field(input, &["notation"]) {
                parse_dice_notation(not)?
            } else {
                (
                    int(input, &["dice", "count"], 2).clamp(1, 100),
                    int(input, &["sides"], 6).clamp(2, 1_000_000),
                    int(input, &["modifier"], 0),
                )
            };
            let rolls: Vec<i64> = (0..n).map(|_| rng.random_range(1..=sides)).collect();
            let raw_sum: i64 = rolls.iter().sum();
            let total = raw_sum + modifier;
            let min_possible = n + modifier;
            let max_possible = n * sides + modifier;
            let expected = n as f64 * (sides as f64 + 1.0) / 2.0 + modifier as f64;
            json!({
                "rolls": rolls,
                "modifier": modifier,
                "raw_total": raw_sum,
                "total": total,
                "min": min_possible,
                "max": max_possible,
                "expected_mean": (expected * 100.0).round() / 100.0,
                "seed": explicit_seed
            })
        }
        "random-name-generator" => {
            let lang = str_field(input, &["lang", "language"])
                .unwrap_or("vi")
                .trim()
                .to_ascii_lowercase();
            let gender = str_field(input, &["gender"])
                .unwrap_or("any")
                .trim()
                .to_ascii_lowercase();
            let count = int(input, &["count"], 1).clamp(1, 500) as usize;
            let include_middle = bool_or(input, "include_middle", true);
            let no_diacritics = bool_or(input, "no_diacritics", false);

            let mut names = Vec::with_capacity(count);
            for _ in 0..count {
                let is_male = match gender.as_str() {
                    "male" | "nam" | "m" => true,
                    "female" | "nu" | "f" => false,
                    _ => rng.random_bool(0.5),
                };
                let full = if lang == "en" {
                    let f = if is_male {
                        EN_FIRST_MALE.choose(&mut rng).copied().unwrap_or("Liam")
                    } else {
                        EN_FIRST_FEMALE
                            .choose(&mut rng)
                            .copied()
                            .unwrap_or("Olivia")
                    };
                    let l = EN_LAST.choose(&mut rng).copied().unwrap_or("Smith");
                    format!("{f} {l}")
                } else {
                    let sur = pick_weighted(VN_SURNAMES, &mut rng);
                    let given = if is_male {
                        VN_GIVEN_MALE.choose(&mut rng).copied().unwrap_or("Minh")
                    } else {
                        VN_GIVEN_FEMALE.choose(&mut rng).copied().unwrap_or("Linh")
                    };
                    if include_middle {
                        let mid = if is_male {
                            VN_MIDDLE_MALE.choose(&mut rng).copied().unwrap_or("Văn")
                        } else {
                            VN_MIDDLE_FEMALE.choose(&mut rng).copied().unwrap_or("Thị")
                        };
                        format!("{sur} {mid} {given}")
                    } else {
                        format!("{sur} {given}")
                    }
                };
                names.push(if no_diacritics { fold(&full) } else { full });
            }
            json!({"name": names[0], "names": names, "count": count, "lang": lang, "seed": explicit_seed})
        }
        _ => {
            let count = int(input, &["count"], 5).clamp(1, 12) as usize;
            let style = str_field(input, &["style", "mode"])
                .unwrap_or("any")
                .trim()
                .to_ascii_lowercase();
            let base_hue = rng.random_range(0..360);
            let mut colors = Vec::with_capacity(count);
            let mut css_vars = Vec::with_capacity(count);

            for i in 0..count {
                let (h, s, l) = match style.as_str() {
                    "pastel" => (
                        rng.random_range(0..360),
                        rng.random_range(0.45..0.75),
                        rng.random_range(0.75..0.88),
                    ),
                    "vivid" => (
                        rng.random_range(0..360),
                        rng.random_range(0.78..0.98),
                        rng.random_range(0.45..0.60),
                    ),
                    "dark" => (
                        rng.random_range(0..360),
                        rng.random_range(0.30..0.75),
                        rng.random_range(0.14..0.32),
                    ),
                    "mono" => (
                        base_hue,
                        rng.random_range(0.08..0.35),
                        (0.20 + i as f64 * (0.65 / count.max(1) as f64)).clamp(0.15, 0.90),
                    ),
                    _ => (
                        rng.random_range(0..360),
                        rng.random_range(0.45..0.85),
                        rng.random_range(0.35..0.68),
                    ),
                };
                let (r, g, b) = hsl_to_rgb(f64::from(h), s, l);
                let hex = format!("#{r:02x}{g:02x}{b:02x}");
                let hsl_s = format!("hsl({h}, {:.0}%, {:.0}%)", s * 100.0, l * 100.0);
                let cmyk = rgb_to_cmyk_arr(r, g, b);
                let oklch = rgb_to_oklch_tuple(r, g, b);
                let lum = 0.2126 * (f64::from(r) / 255.0).powf(2.2)
                    + 0.7152 * (f64::from(g) / 255.0).powf(2.2)
                    + 0.0722 * (f64::from(b) / 255.0).powf(2.2);
                let text_col = if lum > 0.35 { "#000000" } else { "#ffffff" };
                css_vars.push(format!("  --palette-{}: {hex};", i + 1));
                colors.push(json!({
                    "hex": hex,
                    "rgb": [r, g, b],
                    "hsl": hsl_s,
                    "cmyk": cmyk,
                    "oklch": oklch,
                    "text_color": text_col
                }));
            }
            let first = &colors[0];
            json!({
                "hex": first["hex"],
                "rgb": first["rgb"],
                "hsl": first["hsl"],
                "cmyk": first["cmyk"],
                "oklch": first["oklch"],
                "style": style,
                "colors": colors,
                "css": format!(":root {{\n{}\n}}", css_vars.join("\n")),
                "seed": explicit_seed
            })
        }
    };
    Ok(ToolOutput::json(out))
}
