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
    "gross-net-salary-calculator",
    "loan-interest-calculator",
    "emi-calculator",
    "mortgage-calculator",
    "compound-interest-calculator",
    "simple-interest-calculator",
    "sip-calculator",
    "cagr-calculator",
    "inflation-calculator",
    "rule-of-72-calculator",
    "savings-goal-calculator",
    "roi-calculator",
    "vat-calculator",
    "freelance-rate-calculator",
    "discount-calculator",
    "tip-calculator",
    "bill-splitter",
    "compare-unit-price",
    "fuel-cost-calculator",
    "electricity-bill-calculator",
    "amount-to-words",
    "number-to-words",
    "percentage-calculator",
    "percentage-change-calculator",
    "average-calculator",
    "weighted-average-calculator",
    "ratio-calculator",
    "rule-of-three-calculator",
    "exponent-calculator",
    "factorial-calculator",
    "fraction-calculator",
    "gcd-lcm-calculator",
    "logarithm-calculator",
    "modulo-calculator",
    "prime-checker",
    "quadratic-equation-solver",
    "roman-numeral-converter",
    "bmi-calculator",
    "daily-calorie-calculator",
    "running-pace-calculator",
    "resolution-calculator",
    "age-calculator",
    "date-difference-calculator",
    "date-add-subtract",
    "workday-counter",
    "duration-calculator",
    "time-add-subtract",
    "week-number-calculator",
    "iso-8601-formatter",
    "relative-time-formatter",
    "profit-margin-calculator",
    "break-even-calculator",
    "roas-calculator",
    "markup-calculator",
    "commission-calculator",
    "conversion-rate-calculator",
    "cpc-calculator",
    "cpm-calculator",
    "ctr-calculator",
    "revenue-forecast-calculator",
    "length-converter",
    "mass-converter",
    "area-converter",
    "volume-converter",
    "speed-converter",
    "temperature-converter",
    "data-size-converter",
    "stopwatch",
    "countdown-timer",
    "event-countdown",
    "pomodoro-timer",
    "world-clock",
    "timezone-converter",
    "random-wheel",
    "random-number-generator",
    "dice-roller",
    "random-name-generator",
    "random-color-generator",
    "scientific-calculator",
    "unit-converter",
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
        .map_err(|_| ToolError::field(keys[0], "invalid date (YYYY-MM-DD)"))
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
        "gross-net-salary-calculator" => salary_tax::run_salary(input),
        "electricity-bill-calculator" => salary_tax::run_electricity(input),
        "amount-to-words" | "number-to-words" => words::run(slug, input),
        "loan-interest-calculator"
        | "emi-calculator"
        | "mortgage-calculator"
        | "compound-interest-calculator"
        | "simple-interest-calculator"
        | "sip-calculator"
        | "cagr-calculator"
        | "inflation-calculator"
        | "rule-of-72-calculator"
        | "savings-goal-calculator"
        | "roi-calculator"
        | "vat-calculator"
        | "freelance-rate-calculator"
        | "discount-calculator"
        | "tip-calculator"
        | "bill-splitter"
        | "compare-unit-price"
        | "fuel-cost-calculator"
        | "profit-margin-calculator"
        | "break-even-calculator"
        | "roas-calculator"
        | "markup-calculator"
        | "commission-calculator"
        | "conversion-rate-calculator"
        | "cpc-calculator"
        | "cpm-calculator"
        | "ctr-calculator"
        | "revenue-forecast-calculator" => finance::run(slug, input),
        "percentage-calculator"
        | "percentage-change-calculator"
        | "average-calculator"
        | "weighted-average-calculator"
        | "ratio-calculator"
        | "rule-of-three-calculator"
        | "exponent-calculator"
        | "factorial-calculator"
        | "fraction-calculator"
        | "gcd-lcm-calculator"
        | "logarithm-calculator"
        | "modulo-calculator"
        | "prime-checker"
        | "quadratic-equation-solver"
        | "roman-numeral-converter" => math::run(slug, input),
        "bmi-calculator"
        | "daily-calorie-calculator"
        | "running-pace-calculator"
        | "resolution-calculator" => health_biz::run(slug, input),
        "age-calculator"
        | "date-difference-calculator"
        | "date-add-subtract"
        | "workday-counter"
        | "duration-calculator"
        | "time-add-subtract"
        | "week-number-calculator"
        | "iso-8601-formatter"
        | "relative-time-formatter"
        | "stopwatch"
        | "countdown-timer"
        | "event-countdown"
        | "pomodoro-timer"
        | "world-clock"
        | "timezone-converter" => time::run(slug, input, opts),
        "unit-converter" => {
            let group = str_field(input, &["group"]).unwrap_or("length");
            units::convert_unit(input, group)
        }
        "length-converter" => units::convert_unit(input, "length"),
        "mass-converter" => units::convert_unit(input, "weight"),
        "area-converter" => units::convert_unit(input, "area"),
        "volume-converter" => units::convert_unit(input, "volume"),
        "speed-converter" => units::convert_unit(input, "speed"),
        "temperature-converter" => units::convert_unit(input, "temperature"),
        "data-size-converter" => units::convert_unit(input, "bytes"),
        "random-wheel"
        | "random-number-generator"
        | "dice-roller"
        | "random-name-generator"
        | "random-color-generator" => random::run(slug, input),
        "scientific-calculator" => eval::run(input),
        _ => Err(ToolError::new(
            ErrorCode::NotFound,
            format!("calc handler does not support `{slug}`"),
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
            "gross-net-salary-calculator",
            &json!({"gross": 30_000_000}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(s26.result["regime"], "2026");
        assert_eq!(s26.result["deductions"]["personal"], 15_500_000.0);

        let evn = run(
            "electricity-bill-calculator",
            &json!({"kwh": 100}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        // 50 * 1984 + 50 * 2050 = 99200 + 102500 = 201700
        assert_eq!(evn.result["cost_before_vat"], 201_700.0);
        assert_eq!(evn.result["cost_with_vat_8"], 217_836.0);

        let fl = run("freelance-rate-calculator", &json!({"monthly_income": 40_000_000, "monthly_expenses": 0, "billable_hours_per_week": 20, "billable_weeks": 50, "tax_percent": 0, "buffer_percent": 0}), &ExecuteOptions::default()).unwrap();
        assert_eq!(fl.result["hourly_rate"], 480_000.0);

        let split = run(
            "bill-splitter",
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
            "number-to-words",
            &json!({"amount": "1234567890123456789012345"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(words.result["digits"], 25);

        let dec_words = run(
            "number-to-words",
            &json!({"amount": "3.14"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(dec_words.result["text"], "ba phẩy mười bốn");

        let fact = run(
            "factorial-calculator",
            &json!({"n": 50}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(fact.result["digits"], 65);

        let frac = run(
            "fraction-calculator",
            &json!({"f1": "1/2", "f2": "1/3", "op": "add"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(frac.result["formatted"], "5/6");

        let ratio = run(
            "ratio-calculator",
            &json!({"a": 16, "b": 9, "c": 1920}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(ratio.result["x"], 1080.0);

        let sci = run(
            "scientific-calculator",
            &json!({"expression": "2(3+4)^2 + 5! - sin(30)", "angle": "deg"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(sci.result["value"], 98.0 + 120.0 - 0.5);

        let unit = run(
            "unit-converter",
            &json!({"group": "area", "value": 1, "from": "sào", "to": "m2"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(unit.result["value"], 360.0);

        let lunar_new_year = run(
            "event-countdown",
            &json!({"event": "lunar_new_year"}),
            &ExecuteOptions {
                now: Some("2025-01-01T00:00:00Z".into()),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();
        assert_eq!(lunar_new_year.result["target_date"], "2025-01-29");
    }

    #[test]
    fn pit_2025_evn_devices_math_stats_time_units_random() {
        let s25 = run(
            "gross-net-salary-calculator",
            &json!({"gross": 30_000_000, "regime": "2025"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(s25.result["regime"], "2025");
        assert_eq!(s25.result["deductions"]["personal"], 11_000_000.0);

        let evn_dev = run("electricity-bill-calculator", &json!({"devices": [{"name": "Điều hòa", "watts": 1000, "qty": 1, "hours_per_day": 5, "days": 20}], "vat": true}), &ExecuteOptions::default()).unwrap();
        assert_eq!(evn_dev.result["kwh"], 100.0);
        assert_eq!(evn_dev.result["cost"], 217_836.0);

        let mort = run("mortgage-calculator", &json!({"price": 3_000_000_000_i64, "down_percent": 30, "rate": 9, "years": 20, "method": "declining"}), &ExecuteOptions::default()).unwrap();
        assert_eq!(mort.result["loan_amount"], 2_100_000_000.0);
        assert_eq!(mort.result["yearly_schedule"].as_array().unwrap().len(), 20);

        let split_custom = run(
            "bill-splitter",
            &json!({"items": [{"name": "Phở", "price": 100_000, "owners": ["An", "Bình"]}]}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(split_custom.result["breakdown"][0]["total"], 50_000.0);

        let f5000 = run(
            "factorial-calculator",
            &json!({"n": 5000}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(f5000.result["digits"], 16326);

        let mod_euc = run(
            "modulo-calculator",
            &json!({"a": -7, "b": 3, "mode": "euclidean"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(mod_euc.result["remainder"], 2);

        let quad_c = run(
            "quadratic-equation-solver",
            &json!({"a": 1, "b": 0, "c": 1}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(quad_c.result["kind"], "complex-roots");

        let stats = run(
            "average-calculator",
            &json!({"numbers": "7,5 8,5"}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(stats.result["mean"], 8.0);

        let dur = run(
            "duration-calculator",
            &json!({"start": "22:00", "end": "06:30", "break_minutes": 30}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(dur.result["formatted"], "08:00:00");

        let tcalc = run(
            "time-add-subtract",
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
                "unit-converter",
                &json!({"group": grp, "value": 1, "from": from, "to": to}),
                &ExecuteOptions::default(),
            )
            .unwrap();
            assert!(u.result["value"].as_f64().unwrap() > 0.0);
        }

        let names = run(
            "random-name-generator",
            &json!({"count": 5, "seed": 42}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(names.result["names"].as_array().unwrap().len(), 5);

        let colors = run(
            "random-color-generator",
            &json!({"count": 4, "style": "pastel", "seed": 42}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(colors.result["colors"].as_array().unwrap().len(), 4);
        assert!(colors.result["colors"][0]["oklch"].is_array());
    }
}
