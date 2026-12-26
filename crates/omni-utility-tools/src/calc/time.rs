//! Date, duration, calendar, Vietnamese Lunar Tet countdown, Pomodoro, and IANA timezone tools.

use super::{int, num, parse_date, round2, round4};
use crate::common::*;
use chrono::{
    DateTime, Datelike, Duration, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, TimeZone,
    Timelike, Utc,
};
use chrono_tz::Tz;
use omni_utility_core::{effective_now_utc, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::{json, Value};

const HEAVENLY_STEMS: [&str; 10] = [
    "Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý",
];
const EARTHLY_BRANCHES: [&str; 12] = [
    "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi",
];

// Vietnamese Tet Nguyen Dan (Mung 1 Tet) Gregorian dates 2025-2035+
const LUNAR_NEW_YEAR_DATES: [(i32, &str, &str); 12] = [
    (2025, "2025-01-29", "Tết Ất Tỵ 2025"),
    (2026, "2026-02-17", "Tết Bính Ngọ 2026"),
    (2027, "2027-02-06", "Tết Đinh Mùi 2027"),
    (2028, "2028-01-26", "Tết Mậu Thân 2028"),
    (2029, "2029-02-13", "Tết Kỷ Dậu 2029"),
    (2030, "2030-02-03", "Tết Canh Tuất 2030"),
    (2031, "2031-01-23", "Tết Tân Hợi 2031"),
    (2032, "2032-02-11", "Tết Nhâm Tý 2032"),
    (2033, "2033-01-31", "Tết Quý Sửu 2033"),
    (2034, "2034-02-19", "Tết Giáp Dần 2034"),
    (2035, "2035-02-08", "Tết Ất Mão 2035"),
    (2036, "2036-01-28", "Tết Bính Thìn 2036"),
];

const KINGS_COMMEMORATION_DATES: [(i32, &str); 11] = [
    (2025, "2025-04-07"),
    (2026, "2026-04-26"),
    (2027, "2027-04-16"),
    (2028, "2028-04-04"),
    (2029, "2029-04-23"),
    (2030, "2030-04-12"),
    (2031, "2031-05-01"),
    (2032, "2032-04-19"),
    (2033, "2033-04-09"),
    (2034, "2034-04-28"),
    (2035, "2035-04-17"),
];

fn sexagenary_cycle(year: i32) -> String {
    let idx = (year - 4).rem_euclid(60) as usize;
    format!(
        "{} {}",
        HEAVENLY_STEMS[idx % 10],
        EARTHLY_BRANCHES[idx % 12]
    )
}

fn vn_weekday(wd: chrono::Weekday) -> &'static str {
    match wd {
        chrono::Weekday::Mon => "Monday",
        chrono::Weekday::Tue => "Tuesday",
        chrono::Weekday::Wed => "Wednesday",
        chrono::Weekday::Thu => "Thursday",
        chrono::Weekday::Fri => "Friday",
        chrono::Weekday::Sat => "Saturday",
        chrono::Weekday::Sun => "Sunday",
    }
}

fn ymd_diff(a: NaiveDate, b: NaiveDate) -> (i32, i32, i32) {
    let (start, end) = if a <= b { (a, b) } else { (b, a) };
    let mut years = end.year() - start.year();
    let mut months = end.month() as i32 - start.month() as i32;
    let mut days = end.day() as i32 - start.day() as i32;
    if days < 0 {
        months -= 1;
        let prev_m = if end.month() == 1 {
            12
        } else {
            end.month() - 1
        };
        let prev_y = if end.month() == 1 {
            end.year() - 1
        } else {
            end.year()
        };
        let dim = days_in_month(prev_y, prev_m) as i32;
        days += dim;
    }
    if months < 0 {
        years -= 1;
        months += 12;
    }
    (years, months, days)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    let cur = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    (next.unwrap() - cur).num_days() as u32
}

fn add_months_clamped(d: NaiveDate, delta_months: i32) -> Option<NaiveDate> {
    let total = d.year() * 12 + (d.month() as i32 - 1) + delta_months;
    let new_y = total.div_euclid(12);
    let new_m = (total.rem_euclid(12) + 1) as u32;
    let dim = days_in_month(new_y, new_m);
    NaiveDate::from_ymd_opt(new_y, new_m, d.day().min(dim))
}

fn is_vn_fixed_holiday(d: NaiveDate) -> bool {
    matches!(
        (d.month(), d.day()),
        (1, 1) | (4, 30) | (5, 1) | (9, 1) | (9, 2)
    )
}

fn weekdays_between(a: NaiveDate, b: NaiveDate) -> i64 {
    if a > b {
        return -weekdays_between(b, a);
    }
    let total_days = (b - a).num_days();
    let full_weeks = total_days / 7;
    let rem = total_days % 7;
    let mut count = full_weeks * 5;
    let start_dow = i64::from(a.weekday().num_days_from_monday());
    for k in 1..=rem {
        if (start_dow + k) % 7 < 5 {
            count += 1;
        }
    }
    count
}

fn parse_flexible_dt(raw: &str, default_date: NaiveDate) -> Result<NaiveDateTime> {
    let s = raw.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Ok(dt.naive_local());
    }
    for fmt in [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%dT%H:%M",
        "%d/%m/%Y %H:%M:%S",
        "%d/%m/%Y %H:%M",
    ] {
        if let Ok(ndt) = NaiveDateTime::parse_from_str(s, fmt) {
            return Ok(ndt);
        }
    }
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(s, "%d/%m/%Y"))
    {
        return Ok(d.and_hms_opt(0, 0, 0).unwrap());
    }
    for fmt in ["%H:%M:%S", "%H:%M"] {
        if let Ok(t) = NaiveTime::parse_from_str(s, fmt) {
            return Ok(default_date.and_time(t));
        }
    }
    Err(ToolError::field(
        "datetime",
        format!("invalid datetime: `{raw}`"),
    ))
}

fn parse_duration_line(raw: &str) -> Option<f64> {
    let mut s = raw.trim().to_owned();
    if s.is_empty() {
        return None;
    }
    let sign = if let Some(rest) = s.strip_prefix('-') {
        s = rest.trim().to_owned();
        -1.0
    } else if let Some(rest) = s.strip_prefix('+') {
        s = rest.trim().to_owned();
        1.0
    } else {
        1.0
    };
    if s.contains(':') {
        let parts: Vec<&str> = s.split(':').collect();
        let secs = match parts.len() {
            2 => {
                let a: f64 = parts[0].trim().replace(',', ".").parse().ok()?;
                let b: f64 = parts[1].trim().replace(',', ".").parse().ok()?;
                a * 60.0 + b
            }
            3 => {
                let h: f64 = parts[0].trim().replace(',', ".").parse().ok()?;
                let m: f64 = parts[1].trim().replace(',', ".").parse().ok()?;
                let sec: f64 = parts[2].trim().replace(',', ".").parse().ok()?;
                h * 3600.0 + m * 60.0 + sec
            }
            _ => return None,
        };
        return Some(sign * secs);
    }
    let low = s
        .to_ascii_lowercase()
        .replace("giờ", "h")
        .replace("phút", "m")
        .replace("giây", "s");
    if low.contains('h') || low.contains('m') || low.contains('s') {
        let mut total = 0.0;
        let mut buf = String::new();
        for c in low.chars() {
            if c.is_ascii_digit() || c == '.' || c == ',' {
                buf.push(if c == ',' { '.' } else { c });
            } else if matches!(c, 'h' | 'm' | 's') && !buf.is_empty() {
                let v: f64 = buf.parse().ok()?;
                buf.clear();
                total += match c {
                    'h' => v * 3600.0,
                    'm' => v * 60.0,
                    _ => v,
                };
            }
        }
        return Some(sign * total);
    }
    // Plain number treated as minutes
    let mins: f64 = s.replace(',', ".").parse().ok()?;
    Some(sign * mins * 60.0)
}

fn fmt_hms_signed(total_secs: i64) -> String {
    let sign = if total_secs < 0 { "-" } else { "" };
    let abs = total_secs.unsigned_abs();
    let h = abs / 3600;
    let m = (abs % 3600) / 60;
    let s = abs % 60;
    format!("{sign}{h:02}:{m:02}:{s:02}")
}

fn parse_any_timestamp(input: &Value, opts: &ExecuteOptions) -> Result<DateTime<Utc>> {
    if let Some(ts) = input
        .get("timestamp")
        .or_else(|| input.get("unix"))
        .and_then(Value::as_i64)
    {
        let secs = if ts.abs() > 100_000_000_000 {
            ts / 1000
        } else {
            ts
        };
        return DateTime::from_timestamp(secs, 0)
            .ok_or_else(|| ToolError::field("timestamp", "invalid timestamp"));
    }
    if let Some(raw) = str_field(input, &["datetime", "date", "text", "input"]) {
        let t = raw.trim();
        if let Ok(ts) = t.parse::<i64>() {
            let secs = if ts.abs() > 100_000_000_000 {
                ts / 1000
            } else {
                ts
            };
            return DateTime::from_timestamp(secs, 0)
                .ok_or_else(|| ToolError::field("date", "invalid timestamp"));
        }
        if let Ok(dt) = DateTime::parse_from_rfc3339(t) {
            return Ok(dt.with_timezone(&Utc));
        }
        let ndt = parse_flexible_dt(t, effective_now_utc(opts).date_naive())?;
        let vn = FixedOffset::east_opt(7 * 3600).unwrap();
        return Ok(vn.from_local_datetime(&ndt).unwrap().with_timezone(&Utc));
    }
    Ok(effective_now_utc(opts))
}

pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let now = effective_now_utc(opts);
    let out = match slug {
        "age-calculator" => {
            let birth = parse_date(input, &["birth", "date", "start"])?;
            let target = str_field(input, &["on", "target_date"])
                .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
                .unwrap_or_else(|| now.date_naive());
            let mut age = target.year() - birth.year();
            if (target.month(), target.day()) < (birth.month(), birth.day()) {
                age -= 1;
            }
            let (yy, mm, dd) = ymd_diff(birth, target);
            let total_days = (target - birth).num_days();
            let next_bday_y = if (target.month(), target.day()) <= (birth.month(), birth.day()) {
                target.year()
            } else {
                target.year() + 1
            };
            let next_bday = NaiveDate::from_ymd_opt(
                next_bday_y,
                birth.month(),
                birth.day().min(days_in_month(next_bday_y, birth.month())),
            )
            .unwrap();
            let days_until_bday = (next_bday - target).num_days();
            json!({
                "age": age,
                "years": yy,
                "months": mm,
                "days": total_days,
                "remainder_days": dd,
                "total_weeks": total_days / 7,
                "total_months": yy * 12 + mm,
                "days_until_birthday": days_until_bday,
                "birth_weekday": vn_weekday(birth.weekday()),
                "lunar_age": target.year() - birth.year() + 1,
                "sexagenary_cycle": sexagenary_cycle(birth.year())
            })
        }
        "date-difference-calculator" => {
            let a = parse_date(input, &["start", "from", "date1"])?;
            let b = parse_date(input, &["end", "to", "date2"])?;
            let inclusive = bool_or(input, "inclusive", false);
            let raw_days = (b - a).num_days();
            let days = if inclusive {
                if raw_days >= 0 {
                    raw_days + 1
                } else {
                    raw_days - 1
                }
            } else {
                raw_days
            };
            let (yy, mm, dd) = ymd_diff(a, b);
            json!({
                "days": days,
                "weeks": days / 7,
                "remainder_days": days % 7,
                "years": yy,
                "months": mm,
                "ymd_days": dd,
                "approx_months": round2(days as f64 / 30.4375),
                "hours": days * 24,
                "weekdays": weekdays_between(a, b),
                "inclusive": inclusive
            })
        }
        "date-add-subtract" => {
            let a = parse_date(input, &["date", "start"])?;
            let sign = if str_field(input, &["op", "mode"]) == Some("sub") {
                -1
            } else {
                1
            };
            let years = int(input, &["years"], 0).clamp(-10_000, 10_000) * sign;
            let months = int(input, &["months"], 0).clamp(-120_000, 120_000) * sign;
            let weeks = int(input, &["weeks"], 0).clamp(-500_000, 500_000) * sign;
            let days = int(input, &["days"], 0) * sign;
            let biz_days = int(input, &["business_days"], 0).clamp(-100_000, 100_000) * sign;
            if !(-3_650_000..=3_650_000).contains(&days) {
                return Err(ToolError::field(
                    "days",
                    "number of days exceeds the allowed limit",
                ));
            }
            let mut cur = add_months_clamped(a, (years * 12 + months) as i32)
                .ok_or_else(|| ToolError::field("years", "date out of range"))?;
            cur = cur
                .checked_add_signed(Duration::days(days + weeks * 7))
                .ok_or_else(|| ToolError::field("days", "date out of range"))?;
            if biz_days != 0 {
                let step = if biz_days > 0 { 1 } else { -1 };
                let mut left = biz_days.abs();
                while left > 0 {
                    cur = cur
                        .checked_add_signed(Duration::days(step))
                        .ok_or_else(|| ToolError::field("business_days", "date out of range"))?;
                    if cur.weekday().num_days_from_monday() < 5 && !is_vn_fixed_holiday(cur) {
                        left -= 1;
                    }
                }
            }
            json!({
                "date": cur.format("%Y-%m-%d").to_string(),
                "weekday": vn_weekday(cur.weekday()),
                "iso_week": cur.iso_week().week(),
                "day_of_year": cur.ordinal()
            })
        }
        "workday-counter" => {
            let a = parse_date(input, &["start", "from"])?;
            let b = parse_date(input, &["end", "to"])?;
            let include_sat = bool_or(input, "include_saturday", false);
            let excl_vn = bool_or(input, "exclude_vn_holidays", true);
            let inclusive = bool_or(input, "inclusive", false);
            let custom_hols: Vec<NaiveDate> = input
                .get("holidays")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .filter_map(|s| {
                            NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d")
                                .or_else(|_| NaiveDate::parse_from_str(s.trim(), "%d/%m/%Y"))
                                .ok()
                        })
                        .collect()
                })
                .unwrap_or_default();

            let weekdays = weekdays_between(a, b);
            let total_days = (b - a).num_days();
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            let span = (hi - lo).num_days();

            // O(1) calculation for very large ranges (>20_000 days), exact scan otherwise
            let (working_days, weekends, holidays_cnt) = if span > 20_000
                && custom_hols.is_empty()
                && !include_sat
            {
                let wd = weekdays.abs();
                let wk = span - wd;
                let approx_hol = if excl_vn { (span / 365) * 5 } else { 0 };
                ((wd - approx_hol).max(0), wk, approx_hol)
            } else {
                let mut cur = if inclusive {
                    lo
                } else {
                    lo + Duration::days(1)
                };
                let mut work = 0i64;
                let mut wk = 0i64;
                let mut hol = 0i64;
                while cur <= hi {
                    let dow = cur.weekday().num_days_from_monday();
                    let is_work_dow = dow < 5 || (include_sat && dow == 5);
                    if !is_work_dow {
                        wk += 1;
                    } else if (excl_vn && is_vn_fixed_holiday(cur)) || custom_hols.contains(&cur) {
                        hol += 1;
                    } else {
                        work += 1;
                    }
                    cur += Duration::days(1);
                }
                let sign = if a <= b { 1 } else { -1 };
                (work * sign, wk, hol)
            };

            json!({
                "weekdays": weekdays,
                "working_days": working_days,
                "working_hours": working_days * 8,
                "days": total_days,
                "weekend_days": weekends,
                "holiday_days": holidays_cnt,
                "include_saturday": include_sat
            })
        }
        "duration-calculator" => {
            if let (Some(s_raw), Some(e_raw)) =
                (str_field(input, &["start"]), str_field(input, &["end"]))
            {
                let def_d = now.date_naive();
                let dt1 = parse_flexible_dt(s_raw, def_d)?;
                let mut dt2 = parse_flexible_dt(e_raw, def_d)?;
                if dt2 < dt1 && !e_raw.contains('-') && !e_raw.contains('/') {
                    // Overnight clock shift e.g. 22:00 -> 06:00
                    dt2 += Duration::days(1);
                }
                let break_mins = num(input, &["break_minutes", "break"], 0.0).max(0.0);
                let total_secs = ((dt2 - dt1).num_seconds() as f64 - break_mins * 60.0).max(0.0);
                let s_i = total_secs.round() as i64;
                let dist = num(input, &["distance"], 0.0);
                let pace = if dist > 0.0 {
                    let p_sec = (total_secs / dist).round() as i64;
                    Some(fmt_hms_signed(p_sec))
                } else {
                    None
                };
                json!({
                    "seconds": total_secs,
                    "minutes": round2(total_secs / 60.0),
                    "hours": round4(total_secs / 3600.0),
                    "formatted": fmt_hms_signed(s_i),
                    "break_minutes": break_mins,
                    "pace": pace
                })
            } else {
                let h = num(input, &["hours"], 0.0).max(0.0);
                let m = num(input, &["minutes"], 0.0).max(0.0);
                let s = num(input, &["seconds"], 0.0).max(0.0);
                let break_mins = num(input, &["break_minutes", "break"], 0.0).max(0.0);
                let total_secs = (h * 3600.0 + m * 60.0 + s - break_mins * 60.0).max(0.0);
                let s_i = total_secs.round() as i64;
                json!({
                    "seconds": total_secs,
                    "minutes": round2(total_secs / 60.0),
                    "hours": round4(total_secs / 3600.0),
                    "formatted": fmt_hms_signed(s_i)
                })
            }
        }
        "time-add-subtract" => {
            if let Some(lines_txt) = str_field(input, &["durations", "lines", "text"]) {
                let mut total_secs = 0.0_f64;
                let mut steps = Vec::new();
                for line in lines_txt.lines() {
                    if let Some(sec) = parse_duration_line(line) {
                        total_secs += sec;
                        steps.push(json!({
                            "entry": line.trim(),
                            "seconds": sec,
                            "running_total": fmt_hms_signed(total_secs.round() as i64)
                        }));
                    }
                }
                let s_i = total_secs.round() as i64;
                json!({
                    "mode": "durations",
                    "seconds": s_i,
                    "minutes": round2(total_secs / 60.0),
                    "hours": round4(total_secs / 3600.0),
                    "formatted": fmt_hms_signed(s_i),
                    "steps": steps
                })
            } else {
                let base = str_field(input, &["time", "start"]).unwrap_or("00:00");
                let mut it = base.split(':');
                let h = it
                    .next()
                    .and_then(|x| x.parse::<i64>().ok())
                    .ok_or_else(|| ToolError::field("time", "invalid time"))?;
                let m = it.next().and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
                let s = it.next().and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
                let add_h = int(input, &["hours"], 0);
                let add_m = int(input, &["minutes"], 0);
                let add_s = int(input, &["seconds"], 0);
                let sign = if str_field(input, &["op"]) == Some("sub") {
                    -1
                } else {
                    1
                };
                let base_secs = h.rem_euclid(24) * 3600 + m.rem_euclid(60) * 60 + s.rem_euclid(60);
                let delta_secs = (add_h * 3600 + add_m * 60 + add_s) * sign;
                let total =
                    (i128::from(base_secs) + i128::from(delta_secs)).rem_euclid(86_400) as i64;
                let out_h = total / 3600;
                let out_m = (total % 3600) / 60;
                let out_s = total % 60;
                json!({
                    "mode": "clock",
                    "time": format!("{out_h:02}:{out_m:02}"),
                    "hms": format!("{out_h:02}:{out_m:02}:{out_s:02}"),
                    "total_seconds": base_secs + delta_secs
                })
            }
        }
        "week-number-calculator" => {
            let d = parse_date(input, &["date"])?;
            let iso = d.iso_week();
            let dow = i64::from(d.weekday().num_days_from_monday());
            let mon = d - Duration::days(dow);
            let sun = mon + Duration::days(6);
            let dec28 = NaiveDate::from_ymd_opt(iso.year(), 12, 28).unwrap();
            let weeks_in_year = dec28.iso_week().week();
            let days: Vec<Value> = (0..7)
                .map(|k| {
                    let cd = mon + Duration::days(k);
                    json!({"date": cd.format("%Y-%m-%d").to_string(), "weekday": vn_weekday(cd.weekday())})
                })
                .collect();
            json!({
                "week": iso.week(),
                "year": iso.year(),
                "weeks_in_year": weeks_in_year,
                "weekday": vn_weekday(d.weekday()),
                "day_of_year": d.ordinal(),
                "quarter": (d.month() - 1) / 3 + 1,
                "week_start": mon.format("%Y-%m-%d").to_string(),
                "week_end": sun.format("%Y-%m-%d").to_string(),
                "days": days
            })
        }
        "iso-8601-formatter" => {
            let dt_utc = parse_any_timestamp(input, opts)?;
            let vn = FixedOffset::east_opt(7 * 3600).unwrap();
            let dt_vn = dt_utc.with_timezone(&vn);
            let iso = dt_vn.iso_week();
            json!({
                "date": dt_vn.format("%Y-%m-%d").to_string(),
                "datetime": dt_vn.to_rfc3339(),
                "iso8601_utc": dt_utc.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                "iso8601_vn": dt_vn.to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
                "unix": dt_utc.timestamp(),
                "unix_ms": dt_utc.timestamp_millis(),
                "rfc2822": dt_utc.to_rfc2822(),
                "iso_week": format!("{:04}-W{:02}-{}", iso.year(), iso.week(), dt_vn.weekday().number_from_monday()),
                "ordinal": format!("{:04}-{:03}", dt_vn.year(), dt_vn.ordinal())
            })
        }
        "relative-time-formatter" => {
            let target = parse_any_timestamp(input, opts)?;
            let diff_secs = (now - target).num_seconds();
            let abs = diff_secs.abs();
            let future = diff_secs < 0;
            let text = if abs < 10 {
                "just now".to_owned()
            } else if abs < 60 {
                let unit = if abs == 1 { "second" } else { "seconds" };
                if future {
                    format!("in {abs} {unit}")
                } else {
                    format!("{abs} {unit} ago")
                }
            } else if abs < 3600 {
                let m = abs / 60;
                let unit = if m == 1 { "minute" } else { "minutes" };
                if future {
                    format!("in {m} {unit}")
                } else {
                    format!("{m} {unit} ago")
                }
            } else if abs < 86_400 {
                let h = abs / 3600;
                let unit = if h == 1 { "hour" } else { "hours" };
                if future {
                    format!("in {h} {unit}")
                } else {
                    format!("{h} {unit} ago")
                }
            } else {
                let days = (now.date_naive() - target.date_naive()).num_days();
                match days {
                    0 => "today".to_owned(),
                    1 => "yesterday".to_owned(),
                    -1 => "tomorrow".to_owned(),
                    d if (2..30).contains(&d) => format!("{d} days ago"),
                    d if (-29..=-2).contains(&d) => format!("in {} days", -d),
                    d if (30..365).contains(&d) => {
                        let mo = d / 30;
                        format!("{mo} {} ago", if mo == 1 { "month" } else { "months" })
                    }
                    d if (-364..=-30).contains(&d) => {
                        let mo = (-d) / 30;
                        format!("in {mo} {}", if mo == 1 { "month" } else { "months" })
                    }
                    d if d >= 365 => {
                        let y = d / 365;
                        format!("{y} {} ago", if y == 1 { "year" } else { "years" })
                    }
                    d => {
                        let y = (-d) / 365;
                        format!("in {y} {}", if y == 1 { "year" } else { "years" })
                    }
                }
            };
            json!({
                "seconds": diff_secs,
                "days": (now.date_naive() - target.date_naive()).num_days(),
                "text": text
            })
        }
        "stopwatch" => {
            if let Some(laps_arr) = input.get("laps").and_then(Value::as_array) {
                let mut laps_out = Vec::new();
                let mut total_ms = 0i64;
                for (i, l) in laps_arr.iter().enumerate() {
                    let ms = l
                        .as_f64()
                        .map(|v| (v * 1000.0).round() as i64)
                        .or_else(|| l.get("ms").and_then(Value::as_i64))
                        .unwrap_or(0)
                        .max(0);
                    total_ms += ms;
                    laps_out.push(json!({"lap": i + 1, "lap_ms": ms, "total_ms": total_ms, "formatted": fmt_hms_signed(ms / 1000)}));
                }
                let best = laps_out
                    .iter()
                    .filter_map(|x| x["lap_ms"].as_i64())
                    .min()
                    .unwrap_or(0);
                let worst = laps_out
                    .iter()
                    .filter_map(|x| x["lap_ms"].as_i64())
                    .max()
                    .unwrap_or(0);
                let avg = if laps_out.is_empty() {
                    0
                } else {
                    total_ms / laps_out.len() as i64
                };
                let csv = std::iter::once("lap,lap_ms,total_ms".to_owned())
                    .chain(
                        laps_out
                            .iter()
                            .map(|x| format!("{},{},{}", x["lap"], x["lap_ms"], x["total_ms"])),
                    )
                    .collect::<Vec<_>>()
                    .join("\n");
                json!({
                    "mode": "stopwatch",
                    "total_ms": total_ms,
                    "formatted": fmt_hms_signed(total_ms / 1000),
                    "best_lap_ms": best,
                    "worst_lap_ms": worst,
                    "avg_lap_ms": avg,
                    "laps": laps_out,
                    "csv": csv
                })
            } else {
                let start = str_field(input, &["start"])
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or(now);
                let end = str_field(input, &["end"])
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|| {
                        let secs = num(input, &["seconds", "duration"], 0.0) as i64;
                        start + Duration::seconds(secs)
                    });
                let ms = (end - start).num_milliseconds();
                json!({
                    "mode": "stopwatch",
                    "start": start.to_rfc3339(),
                    "end": end.to_rfc3339(),
                    "elapsed_ms": ms,
                    "formatted": fmt_hms_signed(ms / 1000)
                })
            }
        }
        "countdown-timer" => {
            let h = num(input, &["hours"], 0.0).max(0.0);
            let m = num(input, &["minutes"], 0.0).max(0.0);
            let s = num(input, &["seconds", "duration"], 0.0).max(0.0);
            let total = (h * 3600.0 + m * 60.0 + s).clamp(0.0, 3_153_600_000.0) as i64;
            let end = now + Duration::seconds(total);
            json!({
                "end": end.to_rfc3339(),
                "seconds": total,
                "total_seconds": total,
                "formatted": fmt_hms_signed(total)
            })
        }
        "event-countdown" => {
            let vn = FixedOffset::east_opt(7 * 3600).unwrap();
            let now_vn = now.with_timezone(&vn);
            let today_vn = now_vn.date_naive();

            let event_key = str_field(input, &["event"])
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let (event_name, target_dt_vn) =
                if let Some(raw_target) = str_field(input, &["target", "date", "target_date"]) {
                    let ndt = parse_flexible_dt(raw_target, today_vn)?;
                    (
                        str_field(input, &["name", "title"])
                            .unwrap_or("Event")
                            .to_owned(),
                        vn.from_local_datetime(&ndt).unwrap(),
                    )
                } else if event_key == "founders_day" {
                    let found = KINGS_COMMEMORATION_DATES
                        .iter()
                        .find_map(|&(y, ds)| {
                            let d = NaiveDate::parse_from_str(ds, "%Y-%m-%d").ok()?;
                            if d >= today_vn {
                                Some((y, d))
                            } else {
                                None
                            }
                        })
                        .unwrap_or((2035, NaiveDate::from_ymd_opt(2035, 4, 17).unwrap()));
                    (
                        format!("Hung Kings' Commemoration Day {}", found.0),
                        vn.from_local_datetime(&found.1.and_hms_opt(0, 0, 0).unwrap())
                            .unwrap(),
                    )
                } else {
                    // Default to next Tet Nguyen Dan (2025..2036 lunar table)
                    let (yr, d, label) = LUNAR_NEW_YEAR_DATES
                        .iter()
                        .find_map(|&(y, ds, lbl)| {
                            let d = NaiveDate::parse_from_str(ds, "%Y-%m-%d").ok()?;
                            if d >= today_vn {
                                Some((y, d, lbl))
                            } else {
                                None
                            }
                        })
                        .unwrap_or((
                            2036,
                            NaiveDate::from_ymd_opt(2036, 1, 28).unwrap(),
                            "Tết Bính Thìn 2036",
                        ));
                    let _ = yr;
                    (
                        label.to_owned(),
                        vn.from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap())
                            .unwrap(),
                    )
                };

            let diff = target_dt_vn.signed_duration_since(now_vn);
            let total_secs = diff.num_seconds();
            let past = total_secs < 0;
            let abs = total_secs.abs();
            let days = abs / 86_400;
            let hours = (abs % 86_400) / 3600;
            let minutes = (abs % 3600) / 60;
            let seconds = abs % 60;
            let upcoming_lunar_new_years: Vec<Value> = LUNAR_NEW_YEAR_DATES
                .iter()
                .filter(|&&(y, _, _)| y >= today_vn.year())
                .take(5)
                .map(|&(y, ds, lbl)| json!({"year": y, "date": ds, "name": lbl}))
                .collect();
            json!({
                "event": event_name,
                "target": target_dt_vn.to_rfc3339(),
                "target_date": target_dt_vn.format("%Y-%m-%d").to_string(),
                "days": days,
                "hours": hours,
                "minutes": minutes,
                "seconds": seconds,
                "total_seconds": total_secs,
                "past": past,
                "formatted": format!("{days} days {hours:02}:{minutes:02}:{seconds:02}"),
                "upcoming_lunar_new_years": upcoming_lunar_new_years
            })
        }
        "pomodoro-timer" => {
            let work = num(input, &["work"], 25.0).max(0.0) * 60.0;
            let brk = num(input, &["break"], 5.0).max(0.0) * 60.0;
            let long_brk = num(input, &["long_break"], 15.0).max(0.0) * 60.0;
            let interval = int(input, &["long_break_interval", "interval"], 4).max(1);
            let cycles = int(input, &["cycles"], 4).clamp(1, 32);

            let mut total = 0.0;
            let mut timeline = Vec::new();
            for c in 1..=cycles {
                let start_s = total as i64;
                total += work;
                timeline.push(json!({"session": c, "kind": "work", "duration_seconds": work, "at": fmt_hms_signed(start_s)}));
                if c < cycles {
                    let b_dur = if c % interval == 0 { long_brk } else { brk };
                    let b_kind = if c % interval == 0 {
                        "long_break"
                    } else {
                        "short_break"
                    };
                    timeline.push(json!({"session": c, "kind": b_kind, "duration_seconds": b_dur, "at": fmt_hms_signed(total as i64)}));
                    total += b_dur;
                }
            }
            json!({
                "work_seconds": work,
                "break_seconds": brk,
                "long_break_seconds": long_brk,
                "cycles": cycles,
                "total_seconds": total,
                "formatted": fmt_hms_signed(total as i64),
                "timeline": timeline
            })
        }
        "world-clock" => {
            let zones = input
                .get("zones")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_else(|| {
                    vec![
                        json!("Asia/Ho_Chi_Minh"),
                        json!("UTC"),
                        json!("America/New_York"),
                        json!("Europe/London"),
                        json!("Asia/Tokyo"),
                    ]
                });
            let vn_tz: Tz = "Asia/Ho_Chi_Minh".parse().unwrap();
            let vn_now = now.with_timezone(&vn_tz);
            let vn_date = vn_now.date_naive();
            let mut out = Vec::new();
            for z in zones {
                if let Some(name) = z.as_str() {
                    let tz: Tz = name.parse().map_err(|_| {
                        ToolError::field("zones", format!("invalid timezone: {name}"))
                    })?;
                    let dt = now.with_timezone(&tz);
                    use chrono::Offset as _;
                    let offset_sec = dt.offset().fix().local_minus_utc();
                    let vn_off_sec = vn_now.offset().fix().local_minus_utc();
                    let diff_vn_hrs = (offset_sec - vn_off_sec) as f64 / 3600.0;
                    let hr = dt.hour();
                    let day_rel = match dt.date_naive().cmp(&vn_date) {
                        std::cmp::Ordering::Less => "yesterday",
                        std::cmp::Ordering::Equal => "today",
                        std::cmp::Ordering::Greater => "tomorrow",
                    };
                    out.push(json!({
                        "zone": name,
                        "time": dt.format("%Y-%m-%d %H:%M:%S").to_string(),
                        "time_12h": dt.format("%I:%M %p").to_string(),
                        "utc_offset": format!("UTC{:+03}:{:02}", offset_sec / 3600, (offset_sec.abs() % 3600) / 60),
                        "diff_vn_hours": diff_vn_hrs,
                        "is_business_hours": (8..17).contains(&hr),
                        "is_daylight": (6..18).contains(&hr),
                        "day_relation": day_rel
                    }));
                }
            }
            json!({"zones": out})
        }
        "timezone-converter" => {
            let raw = str_field(input, &["datetime", "time"])
                .ok_or_else(|| ToolError::field("datetime", "missing datetime"))?;
            let from = str_field(input, &["from"]).unwrap_or("Asia/Ho_Chi_Minh");
            let to = str_field(input, &["to"]).unwrap_or("UTC");
            let ftz: Tz = from
                .parse()
                .map_err(|_| ToolError::field("from", "invalid timezone"))?;
            let ttz: Tz = to
                .parse()
                .map_err(|_| ToolError::field("to", "invalid timezone"))?;

            let dt_from = if let Ok(rfc) = DateTime::parse_from_rfc3339(raw.trim()) {
                rfc.with_timezone(&ftz)
            } else {
                let naive = parse_flexible_dt(raw, now.date_naive())?;
                ftz.from_local_datetime(&naive).earliest().ok_or_else(|| {
                    ToolError::field("datetime", "datetime does not exist (DST gap)")
                })?
            };
            let dt_to = dt_from.with_timezone(&ttz);

            let targets: Vec<String> = input
                .get("targets")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect()
                })
                .unwrap_or_else(|| vec![to.to_owned()]);
            let mut converted = Vec::new();
            let mut target_tzs = Vec::new();
            for tname in &targets {
                let tz: Tz = tname.parse().map_err(|_| {
                    ToolError::field("targets", format!("invalid timezone: {tname}"))
                })?;
                let cdt = dt_from.with_timezone(&tz);
                converted.push(json!({
                    "zone": tname,
                    "time": cdt.format("%Y-%m-%d %H:%M:%S").to_string(),
                    "is_business_hours": (8..17).contains(&cdt.hour())
                }));
                target_tzs.push((tname.clone(), tz));
            }
            let meeting_grid: Vec<Value> = (0..24)
                .map(|h| {
                    let slot = dt_from.date_naive().and_hms_opt(h, 0, 0).unwrap();
                    let slot_from = ftz.from_local_datetime(&slot).earliest().unwrap_or(dt_from);
                    let mut all_biz = (8..18).contains(&h);
                    let mut cols = serde_json::Map::new();
                    cols.insert(from.to_owned(), json!(format!("{h:02}:00")));
                    for (tname, tz) in &target_tzs {
                        let tdt = slot_from.with_timezone(tz);
                        if !(8..18).contains(&tdt.hour()) {
                            all_biz = false;
                        }
                        cols.insert(tname.clone(), json!(tdt.format("%H:%M").to_string()));
                    }
                    cols.insert("overlap".to_owned(), json!(all_biz));
                    Value::Object(cols)
                })
                .collect();

            json!({
                "time": dt_to.format("%Y-%m-%d %H:%M:%S").to_string(),
                "from": from,
                "to": to,
                "conversions": converted,
                "meeting_grid": meeting_grid
            })
        }
        _ => return Err(ToolError::field("slug", "unsupported time handler")),
    };
    Ok(ToolOutput::json(out))
}
