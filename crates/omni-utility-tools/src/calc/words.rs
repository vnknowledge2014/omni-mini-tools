//! Vietnamese, English, and Chinese number-to-words & amount-in-words (BigInt up to 36+ digits + decimals).

use super::{int_str_arg, str_field};
use omni_utility_core::{Result, ToolError, ToolOutput};
use serde_json::{json, Value};

const VN_DIGITS: [&str; 10] = [
    "không", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín",
];

const VN_UNITS: [&str; 12] = [
    "",
    "nghìn",
    "triệu",
    "tỷ",
    "nghìn tỷ",
    "triệu tỷ",
    "tỷ tỷ",
    "nghìn tỷ tỷ",
    "triệu tỷ tỷ",
    "tỷ tỷ tỷ",
    "nghìn tỷ tỷ tỷ",
    "triệu tỷ tỷ tỷ",
];

const VN_UNITS_SOUTH: [&str; 12] = [
    "",
    "ngàn",
    "triệu",
    "tỷ",
    "ngàn tỷ",
    "triệu tỷ",
    "tỷ tỷ",
    "ngàn tỷ tỷ",
    "triệu tỷ tỷ",
    "tỷ tỷ tỷ",
    "ngàn tỷ tỷ tỷ",
    "triệu tỷ tỷ tỷ",
];

#[derive(Clone, Copy)]
struct VnDialect {
    south: bool,
    zero_tens_word: &'static str,
    use_four_variant: bool,
    use_five_variant: bool,
}

fn group3_vn(n: u16, full: bool, d: VnDialect) -> String {
    let h = (n / 100) as usize;
    let t = ((n % 100) / 10) as usize;
    let u = (n % 10) as usize;
    let mut s = String::new();
    if h > 0 || full {
        s.push_str(VN_DIGITS[h]);
        s.push_str(" trăm");
    }
    if t > 1 {
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(VN_DIGITS[t]);
        s.push_str(" mươi");
        if u == 1 {
            s.push_str(" mốt");
        } else if u == 4 && d.use_four_variant {
            s.push_str(" tư");
        } else if u == 5 {
            s.push_str(if d.use_five_variant {
                " nhăm"
            } else {
                " lăm"
            });
        } else if u > 0 {
            s.push(' ');
            s.push_str(VN_DIGITS[u]);
        }
    } else if t == 1 {
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str("mười");
        if u == 5 {
            s.push_str(if d.use_five_variant {
                " nhăm"
            } else {
                " lăm"
            });
        } else if u > 0 {
            s.push(' ');
            s.push_str(VN_DIGITS[u]);
        }
    } else if u > 0 {
        if !s.is_empty() {
            s.push(' ');
            s.push_str(d.zero_tens_word);
            s.push(' ');
        }
        s.push_str(VN_DIGITS[u]);
    }
    s
}

fn read_int_digits_vn(digits: &str, d: VnDialect) -> Result<String> {
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        return Ok("không".to_owned());
    }
    if trimmed.len() > VN_UNITS.len() * 3 {
        return Err(ToolError::field("amount", "number exceeds 36 digits"));
    }
    let units = if d.south { &VN_UNITS_SOUTH } else { &VN_UNITS };
    let mut groups = Vec::new();
    let mut end = trimmed.len();
    while end > 0 {
        let start = end.saturating_sub(3);
        let val: u16 = trimmed[start..end].parse().unwrap_or(0);
        groups.push(val);
        end = start;
    }
    let mut out = Vec::new();
    for (i, g) in groups.iter().enumerate().rev() {
        if *g == 0 {
            continue;
        }
        let full = i < groups.len() - 1;
        let mut part = group3_vn(*g, full, d);
        if !units[i].is_empty() {
            part.push(' ');
            part.push_str(units[i]);
        }
        out.push(part);
    }
    Ok(if out.is_empty() {
        "không".to_owned()
    } else {
        out.join(" ")
    })
}

fn read_int_digits_en(digits: &str) -> Result<String> {
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        return Ok("zero".to_owned());
    }
    if trimmed.len() > 36 {
        return Err(ToolError::field("amount", "number exceeds 36 digits"));
    }
    const ONES: [&str; 20] = [
        "",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] = [
        "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    const SCALES: [&str; 12] = [
        "",
        "thousand",
        "million",
        "billion",
        "trillion",
        "quadrillion",
        "quintillion",
        "sextillion",
        "septillion",
        "octillion",
        "nonillion",
        "decillion",
    ];
    let g3 = |n: u16| -> String {
        let h = (n / 100) as usize;
        let rem = (n % 100) as usize;
        let mut parts = Vec::new();
        if h > 0 {
            parts.push(format!("{} hundred", ONES[h]));
        }
        if rem >= 20 {
            let t = rem / 10;
            let o = rem % 10;
            if o > 0 {
                parts.push(format!("{}-{}", TENS[t], ONES[o]));
            } else {
                parts.push(TENS[t].to_owned());
            }
        } else if rem > 0 {
            parts.push(ONES[rem].to_owned());
        }
        parts.join(" ")
    };
    let mut groups = Vec::new();
    let mut end = trimmed.len();
    while end > 0 {
        let start = end.saturating_sub(3);
        groups.push(trimmed[start..end].parse::<u16>().unwrap_or(0));
        end = start;
    }
    let mut out = Vec::new();
    for (i, g) in groups.iter().enumerate().rev() {
        if *g == 0 {
            continue;
        }
        let mut part = g3(*g);
        if !SCALES[i].is_empty() {
            part.push(' ');
            part.push_str(SCALES[i]);
        }
        out.push(part);
    }
    Ok(out.join(" "))
}

fn read_int_digits_zh(digits: &str) -> Result<String> {
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        return Ok("零".to_owned());
    }
    if trimmed.len() > 36 {
        return Err(ToolError::field("amount", "number exceeds 36 digits"));
    }
    const DIGS: [&str; 10] = ["零", "壹", "贰", "叁", "肆", "伍", "陆", "柒", "捌", "玖"];
    const SMALL: [&str; 4] = ["", "拾", "佰", "仟"];
    const BIG: [&str; 9] = ["", "万", "亿", "兆", "京", "垓", "秭", "穰", "沟"];
    let mut groups = Vec::new();
    let mut end = trimmed.len();
    while end > 0 {
        let start = end.saturating_sub(4);
        groups.push(&trimmed[start..end]);
        end = start;
    }
    let mut out = String::new();
    let mut need_zero = false;
    for (gi, grp) in groups.iter().enumerate().rev() {
        let val: u16 = grp.parse().unwrap_or(0);
        if val == 0 {
            need_zero = !out.is_empty();
            continue;
        }
        if need_zero {
            out.push('零');
            need_zero = false;
        }
        let chars: Vec<char> = grp.chars().collect();
        let len = chars.len();
        let mut zero_pending = false;
        for (idx, &ch) in chars.iter().enumerate() {
            let d = ch.to_digit(10).unwrap_or(0) as usize;
            let pos = len - 1 - idx;
            if d == 0 {
                zero_pending = true;
            } else {
                if zero_pending && !out.is_empty() && !out.ends_with('零') {
                    out.push('零');
                }
                zero_pending = false;
                out.push_str(DIGS[d]);
                out.push_str(SMALL[pos]);
            }
        }
        out.push_str(BIG.get(gi).copied().unwrap_or(""));
    }
    Ok(out)
}

fn clean_number_string(raw: &str) -> Result<(bool, String, Option<String>)> {
    let mut s = raw.trim().replace(' ', "");
    if s.is_empty() {
        return Ok((false, "0".to_owned(), None));
    }
    let neg = if let Some(rest) = s.strip_prefix('-') {
        s = rest.to_owned();
        true
    } else if let Some(rest) = s.strip_prefix('+') {
        s = rest.to_owned();
        false
    } else {
        false
    };

    // Handle Vietnamese grouping dots (`1.000.000` or `1.234.567,89`) vs standard decimal (`3.14`)
    let (int_raw, frac_raw) = if s.contains(',') && s.contains('.') {
        let no_dots = s.replace('.', "");
        let (a, b) = no_dots.split_once(',').unwrap_or((&no_dots, ""));
        (a.to_owned(), Some(b.to_owned()))
    } else if let Some((a, b)) = s.split_once(',') {
        // Check if comma is thousand-grouping (`1,000,000`) or decimal (`3,14`)
        if s.matches(',').count() > 1 || (b.len() == 3 && a.len() <= 3 && a != "0") {
            (s.replace(',', ""), None)
        } else {
            (a.to_owned(), Some(b.to_owned()))
        }
    } else if s.matches('.').count() > 1 {
        (s.replace('.', ""), None)
    } else if let Some((a, b)) = s.split_once('.') {
        (a.to_owned(), Some(b.to_owned()))
    } else {
        (s, None)
    };

    if int_raw.is_empty() && frac_raw.as_ref().is_none_or(String::is_empty) {
        return Err(ToolError::field("amount", "invalid number"));
    }
    let int_clean = if int_raw.is_empty() {
        "0".to_owned()
    } else {
        int_raw
    };
    if !int_clean.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ToolError::field(
            "amount",
            "number contains invalid characters",
        ));
    }
    if let Some(ref f) = frac_raw {
        if !f.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ToolError::field("amount", "invalid fractional part"));
        }
    }
    let frac = frac_raw.and_then(|f| {
        let trimmed = f.trim_end_matches('0');
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_owned())
        }
    });
    Ok((neg, int_clean, frac))
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

/// Shared Vietnamese currency words formatter used by `business.rs`.
pub(crate) fn vn_words_amount_str(amount: f64, currency: &str, capitalize: bool) -> String {
    let cur = currency.trim().to_ascii_uppercase();
    let d = VnDialect {
        south: false,
        zero_tens_word: "linh",
        use_four_variant: false,
        use_five_variant: false,
    };
    let neg = amount < -0.000_001;
    let abs = amount.abs();
    let (int_str, frac_str) = if matches!(cur.as_str(), "" | "VND" | "JPY" | "KRW") {
        (format!("{}", abs.round() as u128), None)
    } else {
        let rounded = (abs * 100.0).round() as u128;
        let i = rounded / 100;
        let f = rounded % 100;
        (
            i.to_string(),
            if f > 0 { Some(format!("{f:02}")) } else { None },
        )
    };
    let mut text = read_int_digits_vn(&int_str, d).unwrap_or_else(|_| "không".to_owned());
    if neg && text != "không" {
        text = format!("âm {text}");
    }
    let suffix = match cur.as_str() {
        "" | "VND" => "đồng",
        "USD" => "đô la Mỹ",
        "EUR" => "euro",
        "GBP" => "bảng Anh",
        "JPY" => "yên Nhật",
        "CNY" => "nhân dân tệ",
        _ => cur.as_str(),
    };
    let out = if let Some(frac) = frac_str {
        let cents = read_int_digits_vn(frac.trim_start_matches('0'), d).unwrap_or_default();
        match cur.as_str() {
            "USD" => format!("{text} đô la Mỹ và {cents} xu"),
            "EUR" => format!("{text} euro và {cents} xu"),
            _ => format!("{text} phẩy {cents} {suffix}"),
        }
    } else {
        format!("{text} {suffix}")
    };
    if capitalize {
        capitalize_first(&out)
    } else {
        out
    }
}

pub fn run(slug: &str, input: &Value) -> Result<ToolOutput> {
    let is_money = slug == "amount-to-words";
    let raw = int_str_arg(input, &["amount", "value", "number", "text"], "0");
    let (neg, int_digits, frac_opt) = clean_number_string(&raw)?;

    let lang = str_field(input, &["lang", "language"])
        .unwrap_or("vi")
        .trim()
        .to_ascii_lowercase();
    let dialect_s = str_field(input, &["dialect"])
        .unwrap_or("north")
        .trim()
        .to_ascii_lowercase();
    let zero_tens_word = str_field(input, &["zero_tens"]).unwrap_or(if dialect_s == "south" {
        "lẻ"
    } else {
        "linh"
    });
    let use_four_variant = input
        .get("four_variant")
        .and_then(Value::as_bool)
        .unwrap_or(dialect_s == "south");
    let use_five_variant = input
        .get("five_variant")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let d = VnDialect {
        south: dialect_s == "south",
        zero_tens_word: if zero_tens_word == "lẻ" {
            "lẻ"
        } else {
            "linh"
        },
        use_four_variant,
        use_five_variant,
    };
    let capitalize = input
        .get("capitalize")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let exact_suffix = input
        .get("exact_suffix")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let currency = str_field(input, &["currency"])
        .unwrap_or("VND")
        .trim()
        .to_ascii_uppercase();

    let mut base_words = match lang.as_str() {
        "en" => {
            let mut w = read_int_digits_en(&int_digits)?;
            if let Some(ref f) = frac_opt {
                if is_money && matches!(currency.as_str(), "USD" | "EUR") {
                    let cents_val: u16 = format!("{f:0<2}")[..2].parse().unwrap_or(0);
                    let cw = read_int_digits_en(&cents_val.to_string())?;
                    let cur_name = if currency == "EUR" {
                        "euros"
                    } else {
                        "dollars"
                    };
                    w = format!("{w} {cur_name} and {cw} cents");
                } else {
                    let fwords: Vec<String> = f
                        .chars()
                        .map(|c| {
                            let idx = c.to_digit(10).unwrap_or(0) as usize;
                            [
                                "zero", "one", "two", "three", "four", "five", "six", "seven",
                                "eight", "nine",
                            ][idx]
                                .to_owned()
                        })
                        .collect();
                    w = format!("{w} point {}", fwords.join(" "));
                }
            }
            if neg && !int_digits.trim_start_matches('0').is_empty() {
                w = format!("minus {w}");
            }
            w
        }
        "zh" => {
            let mut w = read_int_digits_zh(&int_digits)?;
            if neg && !int_digits.trim_start_matches('0').is_empty() {
                w = format!("负{w}");
            }
            if is_money {
                w.push('元');
                if frac_opt.is_none() {
                    w.push('整');
                }
            }
            w
        }
        _ => {
            let mut w = read_int_digits_vn(&int_digits, d)?;
            if let Some(ref f) = frac_opt {
                let f_read = if f.len() <= 3 && !f.starts_with('0') {
                    read_int_digits_vn(f, d)?
                } else {
                    f.chars()
                        .map(|c| VN_DIGITS[c.to_digit(10).unwrap_or(0) as usize])
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                w = format!("{w} phẩy {f_read}");
            }
            if neg && (!int_digits.trim_start_matches('0').is_empty() || frac_opt.is_some()) {
                w = format!("âm {w}");
            }
            w
        }
    };

    let words_only = base_words.clone();
    let mut full = if is_money && lang != "zh" {
        if lang == "en" && frac_opt.is_some() && matches!(currency.as_str(), "USD" | "EUR") {
            base_words
        } else {
            let cur_suffix = match (lang.as_str(), currency.as_str()) {
                ("en", "VND") => "dong",
                ("en", "USD") => "US dollars",
                ("en", "EUR") => "euros",
                ("en", "CNY") => "yuan",
                (_, "USD") => "đô la Mỹ",
                (_, "EUR") => "euro",
                (_, "CNY") => "nhân dân tệ",
                (_, "JPY") => "yên Nhật",
                _ => "đồng",
            };
            if exact_suffix && frac_opt.is_none() && lang == "vi" {
                format!("{base_words} {cur_suffix} chẵn")
            } else {
                format!("{base_words} {cur_suffix}")
            }
        }
    } else {
        base_words
    };

    if capitalize {
        full = capitalize_first(&full);
        base_words = capitalize_first(&words_only);
    } else {
        base_words = words_only;
    }

    Ok(ToolOutput::json(json!({
        "text": full,
        "words": base_words,
        "digits": int_digits.len(),
        "lang": lang,
        "dialect": dialect_s,
        "currency": if is_money { Some(currency) } else { None }
    })))
}
