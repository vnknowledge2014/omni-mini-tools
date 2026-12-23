//! Calculators, units, dates, timers, clocks and random tools.

mod eval;
mod finance;
mod health_biz;
mod math;
mod random;
mod salary_tax;
mod time;
mod units;
mod words;

pub(crate) use words::vn_words_amount_str;

use crate::common::*;
use chrono::NaiveDate;
use omni_utility_core::{ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::Value;

pub const SLUGS: &[&str] = &[
    "tinh-luong-gross-net",
    "tinh-lai-vay",
    "tinh-tra-gop-emi",
    "tinh-vay-mua-nha",
    "tinh-lai-kep",
    "tinh-lai-don",
    "tinh-dau-tu-dinh-ky",
    "tinh-cagr",
    "tinh-lam-phat",
    "quy-tac-72",
    "muc-tieu-tiet-kiem",
    "tinh-roi",
    "tinh-thue-vat",
    "tinh-gia-freelance",
    "tinh-giam-gia",
    "tinh-tien-tip",
    "chia-tien-hoa-don",
    "so-sanh-don-gia",
    "chi-phi-xang-xe",
    "tinh-tien-dien",
    "doc-so-tien-bang-chu",
    "doc-so-thanh-chu",
    "tinh-phan-tram",
    "phan-tram-thay-doi",
    "tinh-trung-binh-cong",
    "trung-binh-co-trong-so",
    "tinh-ty-le",
    "quy-tac-tam-suat",
    "tinh-luy-thua",
    "tinh-giai-thua",
    "tinh-phan-so",
    "ucln-bcnn",
    "tinh-logarit",
    "phep-chia-lay-du",
    "kiem-tra-so-nguyen-to",
    "giai-phuong-trinh-bac-hai",
    "doi-so-la-ma",
    "tinh-chi-so-bmi",
    "tinh-calo-hang-ngay",
    "tinh-pace-chay-bo",
    "tinh-do-phan-giai",
    "tinh-tuoi",
    "khoang-cach-giua-hai-ngay",
    "cong-tru-ngay",
    "dem-ngay-lam-viec",
    "tinh-thoi-luong",
    "cong-tru-thoi-gian",
    "tuan-thu-may",
    "dinh-dang-iso-8601",
    "thoi-gian-tuong-doi",
    "tinh-bien-loi-nhuan",
    "diem-hoa-von",
    "tinh-roas",
    "tinh-markup",
    "tinh-hoa-hong",
    "ty-le-chuyen-doi",
    "tinh-cpc",
    "tinh-cpm",
    "tinh-ctr",
    "du-phong-doanh-thu",
    "doi-don-vi-chieu-dai",
    "doi-don-vi-khoi-luong",
    "doi-don-vi-dien-tich",
    "doi-don-vi-the-tich",
    "doi-don-vi-toc-do",
    "doi-don-vi-nhiet-do",
    "doi-don-vi-du-lieu",
    "dong-ho-bam-gio",
    "hen-gio-dem-nguoc",
    "dem-nguoc-su-kien",
    "dong-ho-pomodoro",
    "dong-ho-the-gioi",
    "doi-mui-gio",
    "vong-quay-ngau-nhien",
    "tao-so-ngau-nhien",
    "gieo-xuc-xac",
    "tao-ten-ngau-nhien",
    "tao-mau-ngau-nhien",
    "may-tinh-khoa-hoc",
    "doi-don-vi",
];

pub(super) fn num(input: &Value, keys: &[&str], default: f64) -> f64 {
    for k in keys {
        if let Some(v) = input.get(*k) {
            if let Some(f) = v.as_f64() {
                return f;
            }
            if let Some(s) = v.as_str() {
                let s = s.trim();
                if let Ok(f) = s.parse::<f64>() {
                    return f;
                }
                let normalized = s.replace('.', "").replace(',', ".");
                if let Ok(f) = normalized.parse::<f64>() {
                    return f;
                }
            }
        }
    }
    default
}

pub(super) fn int(input: &Value, keys: &[&str], default: i64) -> i64 {
    for k in keys {
        if let Some(v) = input.get(*k) {
            if let Some(i) = v.as_i64() {
                return i;
            }
            if let Some(u) = v.as_u64() {
                if let Ok(i) = i64::try_from(u) {
                    return i;
                }
            }
        }
    }
    num(input, keys, default as f64) as i64
}

pub(super) fn int_str_arg(input: &Value, keys: &[&str], default: &str) -> String {
    for k in keys {
        if let Some(v) = input.get(*k) {
            if let Some(s) = v.as_str() {
                return s.to_owned();
            }
            if let Some(i) = v.as_i64() {
                return i.to_string();
            }
            if let Some(u) = v.as_u64() {
                return u.to_string();
            }
            if let Some(f) = v.as_f64() {
                return f.to_string();
            }
        }
    }
    default.to_owned()
}

pub(super) fn pct(v: f64) -> f64 {
    v / 100.0
}

pub(super) fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub(super) fn round4(v: f64) -> f64 {
    (v * 10000.0).round() / 10000.0
}

pub(super) fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

pub(super) fn reduce(a: i64, b: i64) -> (i64, i64) {
    let g = gcd(a.unsigned_abs(), b.unsigned_abs()).max(1) as i64;
    (a / g, b / g)
}

pub(super) fn parse_date(input: &Value, keys: &[&str]) -> Result<NaiveDate> {
    let raw = str_field(input, keys).unwrap_or("");
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(raw.trim(), "%d/%m/%Y"))
        .map_err(|_| ToolError::field(keys[0], "ngày không hợp lệ (YYYY-MM-DD)"))
}

pub(super) fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

/// Run a calculator/date/unit/random tool.
pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "tinh-luong-gross-net" => salary_tax::run_salary(input),
        "tinh-tien-dien" => salary_tax::run_electricity(input),
        "doc-so-tien-bang-chu" | "doc-so-thanh-chu" => words::run(slug, input),
        "tinh-lai-vay"
        | "tinh-tra-gop-emi"
        | "tinh-vay-mua-nha"
        | "tinh-lai-kep"
        | "tinh-lai-don"
        | "tinh-dau-tu-dinh-ky"
        | "tinh-cagr"
        | "tinh-lam-phat"
        | "quy-tac-72"
        | "muc-tieu-tiet-kiem"
        | "tinh-roi"
        | "tinh-thue-vat"
        | "tinh-gia-freelance"
        | "tinh-giam-gia"
        | "tinh-tien-tip"
        | "chia-tien-hoa-don"
        | "so-sanh-don-gia"
        | "chi-phi-xang-xe"
        | "tinh-bien-loi-nhuan"
        | "diem-hoa-von"
        | "tinh-roas"
        | "tinh-markup"
        | "tinh-hoa-hong"
        | "ty-le-chuyen-doi"
        | "tinh-cpc"
        | "tinh-cpm"
        | "tinh-ctr"
        | "du-phong-doanh-thu" => finance::run(slug, input),
        "tinh-phan-tram"
        | "phan-tram-thay-doi"
        | "tinh-trung-binh-cong"
        | "trung-binh-co-trong-so"
        | "tinh-ty-le"
        | "quy-tac-tam-suat"
        | "tinh-luy-thua"
        | "tinh-giai-thua"
        | "tinh-phan-so"
        | "ucln-bcnn"
        | "tinh-logarit"
        | "phep-chia-lay-du"
        | "kiem-tra-so-nguyen-to"
        | "giai-phuong-trinh-bac-hai"
        | "doi-so-la-ma" => math::run(slug, input),
        "tinh-chi-so-bmi" | "tinh-calo-hang-ngay" | "tinh-pace-chay-bo" | "tinh-do-phan-giai" => {
            health_biz::run(slug, input)
        }
        "tinh-tuoi"
        | "khoang-cach-giua-hai-ngay"
        | "cong-tru-ngay"
        | "dem-ngay-lam-viec"
        | "tinh-thoi-luong"
        | "cong-tru-thoi-gian"
        | "tuan-thu-may"
        | "dinh-dang-iso-8601"
        | "thoi-gian-tuong-doi"
        | "dong-ho-bam-gio"
        | "hen-gio-dem-nguoc"
        | "dem-nguoc-su-kien"
        | "dong-ho-pomodoro"
        | "dong-ho-the-gioi"
        | "doi-mui-gio" => time::run(slug, input, opts),
        "doi-don-vi" => {
            let group = str_field(input, &["group"]).unwrap_or("length");
            units::convert_unit(input, group)
        }
        "doi-don-vi-chieu-dai" => units::convert_unit(input, "length"),
        "doi-don-vi-khoi-luong" => units::convert_unit(input, "weight"),
        "doi-don-vi-dien-tich" => units::convert_unit(input, "area"),
        "doi-don-vi-the-tich" => units::convert_unit(input, "volume"),
        "doi-don-vi-toc-do" => units::convert_unit(input, "speed"),
        "doi-don-vi-nhiet-do" => units::convert_unit(input, "temperature"),
        "doi-don-vi-du-lieu" => units::convert_unit(input, "bytes"),
        "vong-quay-ngau-nhien"
        | "tao-so-ngau-nhien"
        | "gieo-xuc-xac"
        | "tao-ten-ngau-nhien"
        | "tao-mau-ngau-nhien" => random::run(slug, input),
        "may-tinh-khoa-hoc" => eval::run(input),
        _ => Err(ToolError::new(
            ErrorCode::NotFound,
            format!("calc handler không có `{slug}`"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pit_2026_and_evn_and_freelance_and_bill() {
        let s26 = run(
            "tinh-luong-gross-net",
            &json!({"gross": 30_000_000}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(s26.result["regime"], "2026");
        assert_eq!(s26.result["deductions"]["personal"], 15_500_000.0);

        let evn = run(
            "tinh-tien-dien",
            &json!({"kwh": 100}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        // 50 * 1984 + 50 * 2050 = 99200 + 102500 = 201700
        assert_eq!(evn.result["cost_before_vat"], 201_700.0);
        assert_eq!(evn.result["cost_with_vat_8"], 217_836.0);

        let fl = run("tinh-gia-freelance", &json!({"monthly_income": 40_000_000, "monthly_expenses": 0, "billable_hours_per_week": 20, "billable_weeks": 50, "tax_percent": 0, "buffer_percent": 0}), &ExecuteOptions::default()).unwrap();
        assert_eq!(fl.result["hourly_rate"], 480_000.0);

        let split = run(
            "chia-tien-hoa-don",
            &json!({"bill": 200_000, "people": 2}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(split.result["tip"], 0.0);
        assert_eq!(split.result["per_person"], 100_000.0);
    }

    #[test]
    fn math_bigint_units_sci_eval() {
        let words = run(
            "doc-so-thanh-chu",
            &json!({"amount": "1234567890123456789012345"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(words.result["digits"], 25);

        let dec_words = run(
            "doc-so-thanh-chu",
            &json!({"amount": "3.14"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(dec_words.result["text"], "ba phẩy mười bốn");

        let fact = run(
            "tinh-giai-thua",
            &json!({"n": 50}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(fact.result["digits"], 65);

        let frac = run(
            "tinh-phan-so",
            &json!({"f1": "1/2", "f2": "1/3", "op": "add"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(frac.result["formatted"], "5/6");

        let ratio = run(
            "tinh-ty-le",
            &json!({"a": 16, "b": 9, "c": 1920}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(ratio.result["x"], 1080.0);

        let sci = run(
            "may-tinh-khoa-hoc",
            &json!({"expression": "2(3+4)^2 + 5! - sin(30)", "angle": "deg"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(sci.result["value"], 98.0 + 120.0 - 0.5);

        let unit = run(
            "doi-don-vi",
            &json!({"group": "area", "value": 1, "from": "sào", "to": "m2"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(unit.result["value"], 360.0);

        let tet = run(
            "dem-nguoc-su-kien",
            &json!({"event": "tet"}),
            &ExecuteOptions {
                now: Some("2025-01-01T00:00:00Z".into()),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();
        assert_eq!(tet.result["target_date"], "2025-01-29");
    }

    #[test]
    fn pit_2025_evn_devices_math_stats_time_units_random() {
        let s25 = run(
            "tinh-luong-gross-net",
            &json!({"gross": 30_000_000, "regime": "2025"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(s25.result["regime"], "2025");
        assert_eq!(s25.result["deductions"]["personal"], 11_000_000.0);

        let evn_dev = run("tinh-tien-dien", &json!({"devices": [{"name": "Điều hòa", "watts": 1000, "qty": 1, "hours_per_day": 5, "days": 20}], "vat": true}), &ExecuteOptions::default()).unwrap();
        assert_eq!(evn_dev.result["kwh"], 100.0);
        assert_eq!(evn_dev.result["cost"], 217_836.0);

        let mort = run("tinh-vay-mua-nha", &json!({"price": 3_000_000_000_i64, "down_percent": 30, "rate": 9, "years": 20, "method": "declining"}), &ExecuteOptions::default()).unwrap();
        assert_eq!(mort.result["loan_amount"], 2_100_000_000.0);
        assert_eq!(mort.result["yearly_schedule"].as_array().unwrap().len(), 20);

        let split_custom = run(
            "chia-tien-hoa-don",
            &json!({"items": [{"name": "Phở", "price": 100_000, "owners": ["An", "Bình"]}]}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(split_custom.result["breakdown"][0]["total"], 50_000.0);

        let f5000 = run(
            "tinh-giai-thua",
            &json!({"n": 5000}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(f5000.result["digits"], 16326);

        let mod_euc = run(
            "phep-chia-lay-du",
            &json!({"a": -7, "b": 3, "mode": "euclidean"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(mod_euc.result["remainder"], 2);

        let quad_c = run(
            "giai-phuong-trinh-bac-hai",
            &json!({"a": 1, "b": 0, "c": 1}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(quad_c.result["kind"], "nghiem-phuc");

        let stats = run(
            "tinh-trung-binh-cong",
            &json!({"numbers": "7,5 8,5"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(stats.result["mean"], 8.0);

        let dur = run(
            "tinh-thoi-luong",
            &json!({"start": "22:00", "end": "06:30", "break_minutes": 30}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(dur.result["formatted"], "08:00:00");

        let tcalc = run(
            "cong-tru-thoi-gian",
            &json!({"durations": "1:30:00\n45m\n-0:15:00"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(tcalc.result["formatted"], "02:00:00");

        for (grp, from, to) in [
            ("pressure", "bar", "psi"),
            ("energy", "kwh", "kj"),
            ("power", "hp", "w"),
            ("time", "h", "s"),
        ] {
            let u = run(
                "doi-don-vi",
                &json!({"group": grp, "value": 1, "from": from, "to": to}),
                &ExecuteOptions::default(),
            )
            .unwrap();
            assert!(u.result["value"].as_f64().unwrap() > 0.0);
        }

        let names = run(
            "tao-ten-ngau-nhien",
            &json!({"count": 5, "seed": 42}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(names.result["names"].as_array().unwrap().len(), 5);

        let colors = run(
            "tao-mau-ngau-nhien",
            &json!({"count": 4, "style": "pastel", "seed": 42}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(colors.result["colors"].as_array().unwrap().len(), 4);
        assert!(colors.result["colors"][0]["oklch"].is_array());
    }
}
