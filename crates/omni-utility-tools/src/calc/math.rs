//! Math, statistics, BigInt factorial/power/fraction/GCD-LCM/modulo/primes, quadratic & Roman numerals.

use super::{int, num, round2, round4};
use crate::common::*;
use num_bigint::{BigInt, BigUint};
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};
use omni_utility_core::{Result, ToolError, ToolOutput};
use serde_json::{json, Value};

fn parse_locale_nums(input: &Value) -> Vec<f64> {
    if let Some(a) = input.get("values").and_then(Value::as_array) {
        return a
            .iter()
            .filter_map(|v| v.as_f64().or_else(|| v.as_str().and_then(parse_single_num)))
            .collect();
    }
    let raw = str_field(input, &["numbers", "text", "values"]).unwrap_or("");
    let decimal_comma_mode = raw.contains(';')
        || raw.contains('\n')
        || (raw.split_whitespace().any(|tok| tok.contains(','))
            && raw.split_whitespace().count() > 1
            && !raw.contains(", "));
    if decimal_comma_mode {
        raw.split(|c: char| c.is_whitespace() || c == ';')
            .filter_map(parse_single_num)
            .collect()
    } else if raw.contains(',') && !raw.contains(' ') && raw.matches(',').count() == 1 {
        // Single token `"7,5"` vs `"1,2"` -> treat single comma as decimal if ambiguous? Wait: `"1,2,3"` has count >= 2
        if let Some(v) = parse_single_num(raw) {
            vec![v]
        } else {
            Vec::new()
        }
    } else {
        raw.split(|c: char| c.is_whitespace() || c == ',' || c == ';')
            .filter_map(parse_single_num)
            .collect()
    }
}

fn parse_single_num(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(v) = t.parse::<f64>() {
        return Some(v);
    }
    // Handle VN format `1.234,56` vs US format `1,234.56`
    if let (Some(cpos), Some(dpos)) = (t.rfind(','), t.rfind('.')) {
        if cpos > dpos {
            t.replace('.', "").replace(',', ".").parse::<f64>().ok()
        } else {
            t.replace(',', "").parse::<f64>().ok()
        }
    } else {
        t.replace(',', ".").parse::<f64>().ok()
    }
}

fn parse_bigint_str(input: &Value, keys: &[&str], default: &str) -> Result<BigInt> {
    for k in keys {
        if let Some(v) = input.get(*k) {
            if let Some(i) = v.as_i64() {
                return Ok(BigInt::from(i));
            }
            if let Some(u) = v.as_u64() {
                return Ok(BigInt::from(u));
            }
            if let Some(s) = v.as_str() {
                return s
                    .trim()
                    .replace('_', "")
                    .parse::<BigInt>()
                    .map_err(|_| ToolError::field(keys[0], format!("invalid integer `{k}`")));
            }
        }
    }
    default
        .parse::<BigInt>()
        .map_err(|_| ToolError::field(keys[0], "invalid integer"))
}

fn parse_fraction_token(raw: &str) -> Result<(BigInt, BigInt)> {
    let s = raw.trim();
    if s.is_empty() {
        return Err(ToolError::field("a", "missing fraction"));
    }
    // Mixed number `"1 1/2"` or `"-1 1/2"`
    if let Some((whole_s, frac_s)) = s.split_once(' ') {
        let whole: BigInt = whole_s
            .trim()
            .parse()
            .map_err(|_| ToolError::field("a", "invalid mixed number"))?;
        let (fn_, fd_) = parse_fraction_token(frac_s.trim())?;
        let combined = if whole.is_negative() {
            whole * &fd_ - fn_
        } else {
            whole * &fd_ + fn_
        };
        return Ok((combined, fd_));
    }
    // Fraction `"a/b"`
    if let Some((a_s, b_s)) = s.split_once('/') {
        let a: BigInt = a_s
            .trim()
            .parse()
            .map_err(|_| ToolError::field("a", "invalid numerator"))?;
        let b: BigInt = b_s
            .trim()
            .parse()
            .map_err(|_| ToolError::field("b", "invalid denominator"))?;
        if b.is_zero() {
            return Err(ToolError::field("b", "denominator must not be 0"));
        }
        return Ok((a, b));
    }
    // Decimal `"0.25"` or `"0,25"`
    let norm = s.replace(',', ".");
    if let Some((int_p, dec_p)) = norm.split_once('.') {
        let neg = int_p.starts_with('-');
        let int_abs = int_p.trim_start_matches(['-', '+']);
        let combined_s = format!("{int_abs}{dec_p}");
        let mut num_bi: BigInt = combined_s
            .parse()
            .map_err(|_| ToolError::field("a", "invalid decimal number"))?;
        if neg {
            num_bi = -num_bi;
        }
        let den_bi = BigInt::from(10u8).pow(dec_p.len() as u32);
        return Ok((num_bi, den_bi));
    }
    let int_v: BigInt = norm
        .parse()
        .map_err(|_| ToolError::field("a", "invalid fraction"))?;
    Ok((int_v, BigInt::one()))
}

fn reduce_fraction(num: BigInt, den: BigInt) -> Result<(BigInt, BigInt)> {
    if den.is_zero() {
        return Err(ToolError::field("b", "denominator must not be 0"));
    }
    let g = num.abs().gcd(&den.abs());
    let (mut n, mut d) = (num / &g, den / &g);
    if d.is_negative() {
        n = -n;
        d = -d;
    }
    Ok((n, d))
}

fn mod_pow_u128(mut base: u128, mut exp: u128, m: u128) -> u128 {
    let mut res = 1u128;
    base %= m;
    while exp > 0 {
        if exp & 1 == 1 {
            res = mul_mod_u128(res, base, m);
        }
        base = mul_mod_u128(base, base, m);
        exp >>= 1;
    }
    res
}

fn mul_mod_u128(a: u128, b: u128, m: u128) -> u128 {
    let mut res = 0u128;
    let mut x = a % m;
    let mut y = b % m;
    while y > 0 {
        if y & 1 == 1 {
            res = (res + x) % m;
        }
        x = (x << 1) % m;
        y >>= 1;
    }
    res
}

pub fn is_prime_u128(n: u128) -> bool {
    if n < 2 {
        return false;
    }
    const SMALL: [u128; 12] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];
    for p in SMALL {
        if n == p {
            return true;
        }
        if n.is_multiple_of(p) {
            return false;
        }
    }
    if n < 41 * 41 {
        return true;
    }
    let mut d = n - 1;
    let mut s = 0u32;
    while d.is_multiple_of(2) {
        d /= 2;
        s += 1;
    }
    'witness: for a in SMALL {
        if a >= n {
            continue;
        }
        let mut x = mod_pow_u128(a, d, n);
        if x == 1 || x == n - 1 {
            continue;
        }
        for _ in 1..s {
            x = mul_mod_u128(x, x, n);
            if x == n - 1 {
                continue 'witness;
            }
        }
        return false;
    }
    true
}

fn pollard_rho_u128(n: u128) -> u128 {
    if n.is_multiple_of(2) {
        return 2;
    }
    for c in 1u128..64 {
        let f = |x: u128| (mul_mod_u128(x, x, n) + c) % n;
        let mut x = 2u128;
        let mut y = 2u128;
        let mut d = 1u128;
        let mut steps = 0usize;
        while d == 1 && steps < 200_000 {
            x = f(x);
            y = f(f(y));
            d = x.abs_diff(y).gcd(&n);
            steps += 1;
        }
        if d > 1 && d < n {
            return d;
        }
    }
    n
}

fn factorize_u128(n: u128, out: &mut Vec<u128>) {
    if n <= 1 {
        return;
    }
    if is_prime_u128(n) {
        out.push(n);
        return;
    }
    let d = pollard_rho_u128(n);
    if d == n {
        out.push(n);
        return;
    }
    factorize_u128(d, out);
    factorize_u128(n / d, out);
}

fn to_roman(mut n: i64) -> String {
    let table = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (v, s) in table {
        while n >= v {
            out.push_str(s);
            n -= v;
        }
    }
    out
}

fn from_roman(raw: &str) -> Result<i64> {
    let s = raw.trim().to_ascii_uppercase();
    if s.is_empty() {
        return Err(ToolError::field("roman", "missing Roman numeral"));
    }
    let val = |c: char| -> Option<i64> {
        match c {
            'I' => Some(1),
            'V' => Some(5),
            'X' => Some(10),
            'L' => Some(50),
            'C' => Some(100),
            'D' => Some(500),
            'M' => Some(1000),
            _ => None,
        }
    };
    let chars: Vec<char> = s.chars().collect();
    let mut total = 0i64;
    for i in 0..chars.len() {
        let cur = val(chars[i])
            .ok_or_else(|| ToolError::field("roman", "invalid Roman numeral character"))?;
        let next = chars.get(i + 1).and_then(|&c| val(c)).unwrap_or(0);
        if cur < next {
            total -= cur;
        } else {
            total += cur;
        }
    }
    if !(1..=3999).contains(&total) || to_roman(total) != s {
        return Err(ToolError::field(
            "roman",
            "non-standard Roman numeral (1..3999)",
        ));
    }
    Ok(total)
}

pub fn run(slug: &str, input: &Value) -> Result<ToolOutput> {
    let out = match slug {
        "percentage-calculator" => {
            let a = num(input, &["a", "x", "value"], 0.0);
            let b = num(input, &["b", "y", "total"], 0.0);
            let mode = str_field(input, &["mode"]).unwrap_or("all");
            if b == 0.0 && matches!(mode, "all" | "what_percent") {
                return Err(ToolError::field("b", "denominator must not be 0"));
            }
            let what_pct = if b != 0.0 { round2(a / b * 100.0) } else { 0.0 };
            let pct_of = round2(b * a / 100.0);
            let whole = if b != 0.0 { round2(a * 100.0 / b) } else { 0.0 };
            let add_res = round2(b * (1.0 + a / 100.0));
            let sub_res = round2(b * (1.0 - a / 100.0));
            let result = match mode {
                "whole" => whole,
                "add" => add_res,
                "sub" => sub_res,
                "percent_of" => pct_of,
                _ => what_pct,
            };
            json!({
                "mode": mode,
                "result": result,
                "percent": what_pct,
                "of": pct_of,
                "whole": whole,
                "add": add_res,
                "sub": sub_res
            })
        }
        "percentage-change-calculator" => {
            let old = num(input, &["old", "from"], 0.0);
            let new = num(input, &["new", "to"], 0.0);
            if old == 0.0 {
                return Err(ToolError::field("old", "old value must not be 0"));
            }
            let diff = new - old;
            let change = diff / old.abs() * 100.0;
            let avg = (old.abs() + new.abs()) / 2.0;
            let sym_diff = if avg > 0.0 {
                diff.abs() / avg * 100.0
            } else {
                0.0
            };
            let reverse_pct = if new != 0.0 {
                (old - new) / new.abs() * 100.0
            } else {
                0.0
            };
            json!({
                "change": round2(change),
                "difference": round2(diff),
                "symmetric_diff_percent": round2(sym_diff),
                "ratio": round4(new / old),
                "reverse_percent": round2(reverse_pct)
            })
        }
        "average-calculator" => {
            let mut nums = parse_locale_nums(input);
            if nums.is_empty() {
                return Err(ToolError::field("values", "a list of numbers is required"));
            }
            let n = nums.len() as f64;
            let sum: f64 = nums.iter().sum();
            let mean = sum / n;
            nums.sort_by(|a, b| a.total_cmp(b));
            let min = nums[0];
            let max = nums[nums.len() - 1];
            let median = if nums.len() % 2 == 1 {
                nums[nums.len() / 2]
            } else {
                0.5 * (nums[nums.len() / 2 - 1] + nums[nums.len() / 2])
            };
            let q1 = {
                let lo = &nums[..nums.len() / 2];
                if lo.is_empty() {
                    min
                } else if lo.len() % 2 == 1 {
                    lo[lo.len() / 2]
                } else {
                    0.5 * (lo[lo.len() / 2 - 1] + lo[lo.len() / 2])
                }
            };
            let q3 = {
                let hi = &nums[nums.len().div_ceil(2)..];
                if hi.is_empty() {
                    max
                } else if hi.len() % 2 == 1 {
                    hi[hi.len() / 2]
                } else {
                    0.5 * (hi[hi.len() / 2 - 1] + hi[hi.len() / 2])
                }
            };
            let mut freq = std::collections::BTreeMap::<String, (usize, f64)>::new();
            for &v in &nums {
                let key = format!("{v:.6}");
                let entry = freq.entry(key).or_insert((0, v));
                entry.0 += 1;
            }
            let max_freq = freq.values().map(|(c, _)| *c).max().unwrap_or(1);
            let modes: Vec<f64> = if max_freq > 1 {
                freq.values()
                    .filter(|(c, _)| *c == max_freq)
                    .map(|(_, v)| *v)
                    .collect()
            } else {
                Vec::new()
            };
            let sq_sum: f64 = nums.iter().map(|v| (v - mean).powi(2)).sum();
            let var_pop = sq_sum / n;
            let var_sample = if nums.len() > 1 {
                sq_sum / (n - 1.0)
            } else {
                0.0
            };
            let stdev_pop = var_pop.sqrt();
            let stdev_sample = var_sample.sqrt();
            let skewness = if stdev_pop > 0.0 {
                nums.iter()
                    .map(|v| ((v - mean) / stdev_pop).powi(3))
                    .sum::<f64>()
                    / n
            } else {
                0.0
            };
            let geo_mean = if nums.iter().all(|&v| v > 0.0) {
                Some(round4((nums.iter().map(|v| v.ln()).sum::<f64>() / n).exp()))
            } else {
                None
            };
            let harm_mean = if nums.iter().all(|&v| v > 0.0) {
                Some(round4(n / nums.iter().map(|v| 1.0 / v).sum::<f64>()))
            } else {
                None
            };
            json!({
                "count": nums.len(),
                "n": nums.len(),
                "sum": round4(sum),
                "min": min,
                "max": max,
                "range": round4(max - min),
                "mean": round2(mean),
                "median": round4(median),
                "modes": modes,
                "variance_pop": round4(var_pop),
                "variance_sample": round4(var_sample),
                "stdev_pop": round4(stdev_pop),
                "stdev_sample": round4(stdev_sample),
                "q1": round4(q1),
                "q3": round4(q3),
                "iqr": round4(q3 - q1),
                "skewness": round4(skewness),
                "geometric_mean": geo_mean,
                "harmonic_mean": harm_mean
            })
        }
        "weighted-average-calculator" => {
            let mut pairs: Vec<(f64, f64)> = Vec::new();
            if let (Some(vs), Some(ws)) = (
                input.get("values").and_then(Value::as_array),
                input.get("weights").and_then(Value::as_array),
            ) {
                for (v, w) in vs.iter().zip(ws.iter()) {
                    let vf = v.as_f64().or_else(|| v.as_str().and_then(parse_single_num));
                    let wf = w.as_f64().or_else(|| w.as_str().and_then(parse_single_num));
                    if let (Some(vf), Some(wf)) = (vf, wf) {
                        pairs.push((vf, wf));
                    }
                }
            } else if let Some(txt) = str_field(input, &["text", "lines"]) {
                for line in txt.lines() {
                    let parts: Vec<f64> = line
                        .split(|c: char| c.is_whitespace() || c == ';')
                        .filter_map(parse_single_num)
                        .collect();
                    if parts.len() >= 2 {
                        pairs.push((parts[0], parts[1]));
                    }
                }
            }
            if pairs.is_empty() {
                return Err(ToolError::field(
                    "weights",
                    "lists of values and weights are required",
                ));
            }
            let sum: f64 = pairs.iter().map(|(v, w)| v * w).sum();
            let wsum: f64 = pairs.iter().map(|(_, w)| *w).sum();
            if wsum <= 0.0 {
                return Err(ToolError::field("weights", "sum of weights must be > 0"));
            }
            let unweighted = pairs.iter().map(|(v, _)| *v).sum::<f64>() / pairs.len() as f64;
            json!({
                "weighted_mean": round2(sum / wsum),
                "unweighted_mean": round2(unweighted),
                "total_weight": round4(wsum),
                "count": pairs.len(),
                "details": pairs.iter().map(|(v, w)| json!({"value": v, "weight": w, "product": round4(v * w)})).collect::<Vec<_>>()
            })
        }
        "ratio-calculator" => {
            let mode = str_field(input, &["mode"]).unwrap_or("scale");
            let a = num(input, &["a"], 0.0);
            let b = num(input, &["b"], 0.0);
            let c = num(input, &["c"], 0.0);
            if mode == "split" || input.get("total").is_some() {
                let total = num(input, &["total"], 0.0);
                let parts: Vec<f64> = input
                    .get("parts")
                    .and_then(Value::as_array)
                    .map(|arr| arr.iter().filter_map(Value::as_f64).collect())
                    .unwrap_or_else(|| vec![a, b]);
                let psum: f64 = parts.iter().sum();
                if psum == 0.0 {
                    return Err(ToolError::field("a", "sum of ratios must not be 0"));
                }
                let shares: Vec<f64> = parts.iter().map(|p| round2(total * p / psum)).collect();
                return Ok(ToolOutput::json(json!({
                    "mode": "split",
                    "total": total,
                    "parts": parts,
                    "shares": shares
                })));
            }
            if a == 0.0 {
                return Err(ToolError::field("a", "value `a` must not be 0"));
            }
            // A : B = C : D  =>  D = C * B / A
            let d = c * b / a;
            let ia = (a * 1000.0).round() as i64;
            let ib = (b * 1000.0).round() as i64;
            let (ra, rb) = super::reduce(ia, ib);
            json!({
                "x": round2(d),
                "d": round4(d),
                "ratio": format!("{ra}:{rb}"),
                "unit_ratio": format!("1:{}", round4(b / a))
            })
        }
        "rule-of-three-calculator" => {
            let a = num(input, &["a"], 0.0);
            let b = num(input, &["b"], 0.0);
            let c = num(input, &["c"], 0.0);
            let inverse = bool_or(input, "inverse", false);
            if inverse {
                if c == 0.0 {
                    return Err(ToolError::field("c", "value `c` must not be 0"));
                }
                let x = a * b / c;
                json!({"inverse": true, "x": round2(x), "exact": x})
            } else {
                if a == 0.0 {
                    return Err(ToolError::field("a", "value `a` must not be 0"));
                }
                let x = b * c / a;
                json!({"inverse": false, "x": round2(x), "exact": x, "ratio": format!("1:{}", b / a)})
            }
        }
        "exponent-calculator" => {
            let base_raw = str_field(input, &["base", "a"]);
            let exp_raw = str_field(input, &["exponent", "n"]);
            if let (Some(bs), Some(es)) = (base_raw, exp_raw) {
                if let (Ok(bi), Ok(ei)) = (bs.trim().parse::<BigInt>(), es.trim().parse::<u32>()) {
                    if ei <= 10_000 && bi.to_string().len() * (ei as usize) <= 50_000 {
                        let exact = bi.pow(ei).to_string();
                        return Ok(ToolOutput::json(json!({
                            "result": bs.parse::<f64>().unwrap_or(0.0).powi(ei as i32),
                            "exact": exact,
                            "digits": exact.trim_start_matches('-').len()
                        })));
                    }
                }
            }
            let base = num(input, &["base", "a"], 0.0);
            let exp = num(input, &["exponent", "n"], 0.0);
            let val = base.powf(exp);
            if !val.is_finite() {
                return Err(ToolError::field(
                    "exponent",
                    "result is undefined or overflows floating-point range",
                ));
            }
            let nth_root = if exp != 0.0 && base >= 0.0 {
                Some(base.powf(1.0 / exp))
            } else {
                None
            };
            json!({
                "result": val,
                "scientific": format!("{val:.6e}"),
                "nth_root": nth_root
            })
        }
        "factorial-calculator" => {
            let n = int(input, &["n", "number"], 0);
            if !(0..=5000).contains(&n) {
                return Err(ToolError::field("n", "n must be in 0..5000"));
            }
            let mut acc = BigUint::one();
            for k in 2..=(n as u32) {
                acc *= k;
            }
            let exact = acc.to_string();
            let trailing_zeros = (1..=6).map(|p| (n as u64) / 5u64.pow(p)).sum::<u64>();
            let result_val = if n <= 20 {
                json!(exact.parse::<u64>().unwrap_or(0))
            } else {
                json!(exact)
            };
            json!({
                "n": n,
                "result": result_val,
                "exact": exact,
                "digits": exact.len(),
                "trailing_zeros": trailing_zeros
            })
        }
        "fraction-calculator" => {
            let op = str_field(input, &["op", "operation"])
                .unwrap_or(
                    if input.get("c").is_some()
                        || input.get("f2").is_some()
                        || input.get("b_frac").is_some()
                    {
                        "add"
                    } else {
                        "simplify"
                    },
                )
                .trim()
                .to_ascii_lowercase();
            let (n1, d1) = if let Some(s) = str_field(input, &["f1", "a_frac", "fraction1"]) {
                parse_fraction_token(s)?
            } else {
                let a = parse_bigint_str(input, &["a", "numerator", "n1"], "0")?;
                let b = parse_bigint_str(input, &["b", "denominator", "d1"], "1")?;
                (a, b)
            };
            let (num_res, den_res) = if op == "simplify" {
                reduce_fraction(n1, d1)?
            } else {
                let (n2, d2) = if let Some(s) = str_field(input, &["f2", "b_frac", "fraction2"]) {
                    parse_fraction_token(s)?
                } else {
                    let c = parse_bigint_str(input, &["c", "numerator2", "n2"], "0")?;
                    let d = parse_bigint_str(input, &["d", "denominator2", "d2"], "1")?;
                    (c, d)
                };
                match op.as_str() {
                    "sub" | "-" => reduce_fraction(n1 * &d2 - n2 * &d1, d1 * d2)?,
                    "mul" | "*" => reduce_fraction(n1 * n2, d1 * d2)?,
                    "div" | "/" => {
                        if n2.is_zero() {
                            return Err(ToolError::field("c", "cannot divide by zero fraction"));
                        }
                        reduce_fraction(n1 * d2, d1 * n2)?
                    }
                    _ => reduce_fraction(n1 * &d2 + n2 * &d1, d1 * d2)?,
                }
            };
            let dec = num_res.to_f64().unwrap_or(0.0) / den_res.to_f64().unwrap_or(1.0);
            let whole = &num_res / &den_res;
            let rem = (&num_res % &den_res).abs();
            let mixed = if rem.is_zero() {
                whole.to_string()
            } else if whole.is_zero() {
                format!("{num_res}/{den_res}")
            } else {
                format!("{whole} {rem}/{den_res}")
            };
            json!({
                "op": op,
                "numerator": num_res.to_i64().map(|v| json!(v)).unwrap_or_else(|| json!(num_res.to_string())),
                "denominator": den_res.to_i64().map(|v| json!(v)).unwrap_or_else(|| json!(den_res.to_string())),
                "formatted": if den_res == BigInt::one() { num_res.to_string() } else { format!("{num_res}/{den_res}") },
                "mixed": mixed,
                "decimal": dec,
                "percent": round2(dec * 100.0)
            })
        }
        "gcd-lcm-calculator" => {
            let mut vals: Vec<BigUint> = Vec::new();
            if let Some(arr) = input
                .get("numbers")
                .or_else(|| input.get("values"))
                .and_then(Value::as_array)
            {
                for v in arr {
                    if let Some(u) = v.as_u64() {
                        vals.push(BigUint::from(u));
                    } else if let Some(s) = v.as_str() {
                        if let Ok(bi) = s.trim().parse::<BigInt>() {
                            vals.push(bi.abs().to_biguint().unwrap_or_default());
                        }
                    }
                }
            } else if let Some(txt) = str_field(input, &["numbers", "text"]) {
                for tok in txt.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
                    if let Ok(bi) = tok.trim().parse::<BigInt>() {
                        vals.push(bi.abs().to_biguint().unwrap_or_default());
                    }
                }
            }
            if vals.is_empty() {
                let a = parse_bigint_str(input, &["a"], "0")?
                    .abs()
                    .to_biguint()
                    .unwrap_or_default();
                let b = parse_bigint_str(input, &["b"], "0")?
                    .abs()
                    .to_biguint()
                    .unwrap_or_default();
                vals = vec![a, b];
            }
            let mut g = vals[0].clone();
            let mut l = vals[0].clone();
            for v in vals.iter().skip(1) {
                g = g.gcd(v);
                l = if l.is_zero() || v.is_zero() {
                    BigUint::zero()
                } else {
                    (&l / l.gcd(v)) * v
                };
            }
            let g_json = g
                .to_u64()
                .map(|u| json!(u))
                .unwrap_or_else(|| json!(g.to_string()));
            let l_json = l
                .to_u64()
                .map(|u| json!(u))
                .unwrap_or_else(|| json!(l.to_string()));
            json!({
                "gcd": g_json,
                "lcm": l_json,
                "coprime": g == BigUint::one(),
                "count": vals.len()
            })
        }
        "logarithm-calculator" => {
            let x = num(input, &["x", "value"], 0.0);
            let base = if let Some(bs) = str_field(input, &["base"]) {
                if bs.eq_ignore_ascii_case("e") {
                    std::f64::consts::E
                } else {
                    bs.trim().replace(',', ".").parse::<f64>().unwrap_or(10.0)
                }
            } else {
                num(input, &["base"], 10.0)
            };
            if x <= 0.0 || base <= 0.0 || (base - 1.0).abs() < 1e-12 {
                return Err(ToolError::field("x", "x>0, base>0, base≠1"));
            }
            let snap = |v: f64| {
                if (v - v.round()).abs() < 1e-12 {
                    v.round()
                } else {
                    v
                }
            };
            json!({
                "result": snap(x.log(base)),
                "ln": snap(x.ln()),
                "log10": snap(x.log10()),
                "log2": snap(x.log2())
            })
        }
        "modulo-calculator" => {
            let a = parse_bigint_str(input, &["a"], "0")?;
            let b = parse_bigint_str(input, &["b"], "1")?;
            if b.is_zero() {
                return Err(ToolError::field("b", "divisor must not be 0"));
            }
            let (q_trunc, r_trunc) = a.div_rem(&b);
            let r_euc = ((&r_trunc % &b.abs()) + &b.abs()) % &b.abs();
            let q_euc = (&a - &r_euc) / &b;
            let mode = str_field(input, &["mode"]).unwrap_or("euclidean");
            let use_euc = mode == "euclidean";
            let primary_rem = if use_euc { &r_euc } else { &r_trunc };
            let primary_quot = if use_euc { &q_euc } else { &q_trunc };
            let to_j = |v: &BigInt| {
                v.to_i64()
                    .map(|x| json!(x))
                    .unwrap_or_else(|| json!(v.to_string()))
            };
            json!({
                "mode": mode,
                "remainder": to_j(primary_rem),
                "quotient": to_j(primary_quot),
                "euclidean_remainder": to_j(&r_euc),
                "euclidean_quotient": to_j(&q_euc),
                "truncated_remainder": to_j(&r_trunc),
                "truncated_quotient": to_j(&q_trunc)
            })
        }
        "prime-checker" => {
            let n_bi = parse_bigint_str(input, &["n", "number"], "0")?;
            if n_bi < BigInt::zero() || n_bi > BigInt::from(u128::MAX) {
                return Ok(ToolOutput::json(
                    json!({"is_prime": false, "n": n_bi.to_string()}),
                ));
            }
            let n = n_bi.to_u128().unwrap_or(0);
            let prime = is_prime_u128(n);
            let mut raw_factors = Vec::new();
            if n >= 2 {
                factorize_u128(n, &mut raw_factors);
                raw_factors.sort_unstable();
            }
            let mut counts: Vec<(u128, u32)> = Vec::new();
            for p in raw_factors {
                if let Some(last) = counts.last_mut() {
                    if last.0 == p {
                        last.1 += 1;
                        continue;
                    }
                }
                counts.push((p, 1));
            }
            let divisors_count: u128 = if n == 0 {
                0
            } else {
                counts.iter().map(|(_, e)| u128::from(*e) + 1).product()
            };
            let factorization = counts
                .iter()
                .map(|(p, e)| {
                    if *e == 1 {
                        p.to_string()
                    } else {
                        format!("{p}^{e}")
                    }
                })
                .collect::<Vec<_>>()
                .join(" × ");
            let prev_prime = if n > 2 {
                let mut cand = n - 1;
                while cand >= 2 && !is_prime_u128(cand) {
                    cand -= 1;
                }
                if cand >= 2 {
                    Some(cand)
                } else {
                    None
                }
            } else {
                None
            };
            let mut next_prime = n.saturating_add(1).max(2);
            while next_prime < u128::MAX && !is_prime_u128(next_prime) {
                next_prime += 1;
            }
            let u128_j = |v: u128| {
                u64::try_from(v)
                    .map(|x| json!(x))
                    .unwrap_or_else(|_| json!(v.to_string()))
            };
            json!({
                "is_prime": prime,
                "n": u128_j(n),
                "factors": counts.iter().map(|(p, e)| json!([u128_j(*p), e])).collect::<Vec<_>>(),
                "factorization": factorization,
                "divisors_count": u128_j(divisors_count),
                "prev_prime": prev_prime.map(u128_j),
                "next_prime": u128_j(next_prime)
            })
        }
        "quadratic-equation-solver" => {
            let a = num(input, &["a"], 0.0);
            let b = num(input, &["b"], 0.0);
            let c = num(input, &["c"], 0.0);
            if a == 0.0 {
                if b == 0.0 {
                    if c == 0.0 {
                        json!({"kind": "infinite-solutions"})
                    } else {
                        json!({"kind": "no-solution"})
                    }
                } else {
                    json!({"kind": "linear", "x": -c / b})
                }
            } else {
                let d = b * b - 4.0 * a * c;
                let vx = -b / (2.0 * a);
                let vy = a * vx * vx + b * vx + c;
                let vieta_sum = -b / a;
                let vieta_prod = c / a;
                if d.abs() < 1e-12 {
                    json!({
                        "kind": "double-root",
                        "delta": 0.0,
                        "x1": vx,
                        "x2": vx,
                        "vertex": [round4(vx), round4(vy)],
                        "vieta": {"sum": round4(vieta_sum), "product": round4(vieta_prod)}
                    })
                } else if d < 0.0 {
                    let imag = (-d).sqrt() / (2.0 * a).abs();
                    json!({
                        "kind": "complex-roots",
                        "delta": d,
                        "real": round4(vx),
                        "imag": round4(imag),
                        "x1_str": format!("{} + {}i", round4(vx), round4(imag)),
                        "x2_str": format!("{} - {}i", round4(vx), round4(imag)),
                        "vertex": [round4(vx), round4(vy)],
                        "vieta": {"sum": round4(vieta_sum), "product": round4(vieta_prod)}
                    })
                } else {
                    // Citardauq stable quadratic formula
                    let q = -0.5 * (b + b.signum() * d.sqrt());
                    let (x1, x2) = if q.abs() > 1e-15 {
                        (q / a, c / q)
                    } else {
                        ((-b + d.sqrt()) / (2.0 * a), (-b - d.sqrt()) / (2.0 * a))
                    };
                    json!({
                        "kind": "two-real-roots",
                        "delta": d,
                        "x1": x1,
                        "x2": x2,
                        "vertex": [round4(vx), round4(vy)],
                        "vieta": {"sum": round4(vieta_sum), "product": round4(vieta_prod)}
                    })
                }
            }
        }
        "roman-numeral-converter" => {
            if let Some(roman_in) = str_field(input, &["roman", "text"]) {
                let t = roman_in.trim();
                if let Ok(n) = t.parse::<i64>() {
                    if !(1..=3999).contains(&n) {
                        return Err(ToolError::field("n", "1..3999"));
                    }
                    json!({"roman": to_roman(n), "number": n})
                } else {
                    let n = from_roman(t)?;
                    json!({"roman": t.to_ascii_uppercase(), "number": n})
                }
            } else {
                let n = int(input, &["n", "number", "value"], 0);
                if !(1..=3999).contains(&n) {
                    return Err(ToolError::field("n", "1..3999"));
                }
                json!({"roman": to_roman(n), "number": n})
            }
        }
        _ => return Err(ToolError::field("slug", "unsupported math handler")),
    };
    Ok(ToolOutput::json(out))
}
