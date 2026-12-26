//! Regex (`fancy_regex` + pattern library), SemVer (parse/compare/ranges/sort),
//! Unix timestamps (s/ms/us/ns), and Unix Cron parser/explainer/next-N fire times.

use crate::common::*;
use chrono::{DateTime, Datelike as _, Duration as ChronoDuration, TimeZone as _, Timelike as _};
use omni_utility_core::{effective_now_utc, ExecuteOptions, Result, ToolError};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

// ---------------------------------------------------------------------------
// Regex tools (`fancy_regex`) + 32-pattern curated regex library
// ---------------------------------------------------------------------------

fn compile_fancy_regex(pattern: &str, flags: &str) -> Result<fancy_regex::Regex> {
    let mut prefix = String::new();
    for f in flags.chars() {
        match f {
            'i' | 'm' | 's' | 'x' => {
                if !prefix.contains(f) {
                    prefix.push(f);
                }
            }
            'g' | 'u' | ' ' => {}
            other => {
                return Err(ToolError::field(
                    "flags",
                    format!("unsupported regex flag `{other}` (supported: i, m, s, x, g)"),
                ))
            }
        }
    }
    let full = if prefix.is_empty() {
        pattern.to_owned()
    } else {
        format!("(?{prefix}){pattern}")
    };
    fancy_regex::Regex::new(&full)
        .map_err(|e| ToolError::field("pattern", format!("invalid regex: {e}")))
}

fn byte_to_char_offset(s: &str, byte_idx: usize) -> usize {
    s[..byte_idx.min(s.len())].chars().count()
}

pub(super) fn regex_tools(slug: &str, input: &Value) -> Result<Value> {
    let pattern = str_field(input, &["pattern", "regex"])
        .ok_or_else(|| ToolError::field("pattern", "missing regex"))?;
    let flags = str_field(input, &["flags"]).unwrap_or("");
    let re = compile_fancy_regex(pattern, flags)?;
    let hay = str_field(input, &["text", "input"]).unwrap_or("");

    match slug {
        "regex-tester" => {
            let group_names: Vec<Option<&str>> = re.capture_names().collect();
            let mut matches = Vec::new();
            let mut global_count = 0usize;
            for cap_res in re.captures_iter(hay) {
                let cap = cap_res.map_err(|e| ToolError::field("pattern", e.to_string()))?;
                if let Some(m) = cap.get(0) {
                    let mut groups = Vec::new();
                    let mut named = Map::new();
                    for idx in 1..cap.len() {
                        let val = cap.get(idx).map(|g| g.as_str().to_owned());
                        groups.push(json!(val));
                        if let Some(Some(name)) = group_names.get(idx) {
                            named.insert((*name).to_owned(), json!(val));
                        }
                    }
                    matches.push(json!({
                        "start": byte_to_char_offset(hay, m.start()),
                        "end": byte_to_char_offset(hay, m.end()),
                        "byte_start": m.start(),
                        "byte_end": m.end(),
                        "text": m.as_str(),
                        "groups": groups,
                        "named_groups": named
                    }));
                    global_count += 1;
                    if global_count >= 10_000 {
                        break;
                    }
                }
            }
            let mut out = json!({
                "valid": true,
                "matched": !matches.is_empty(),
                "count": matches.len(),
                "matches": matches,
                "flags": flags
            });
            if let Some(rep) = str_field(input, &["replace", "replacement"]) {
                out["replaced"] = json!(re.replace_all(hay, rep).into_owned());
            }
            Ok(out)
        }
        "regex-extractor" => {
            let group_idx = u64_or(input, "group", 0) as usize;
            let group_name = str_field(input, &["group_name"]);
            let dedupe = bool_or(input, "dedupe", false);
            let sort = bool_or(input, "sort", false);
            let mut items = Vec::new();
            let mut seen = BTreeSet::new();
            for cap_res in re.captures_iter(hay) {
                let cap = cap_res.map_err(|e| ToolError::field("pattern", e.to_string()))?;
                let matched = if let Some(gn) = group_name {
                    cap.name(gn)
                } else {
                    cap.get(group_idx)
                };
                if let Some(m) = matched {
                    let s = m.as_str().to_owned();
                    if !dedupe || seen.insert(s.clone()) {
                        items.push(s);
                    }
                }
            }
            if sort {
                items.sort();
            }
            Ok(json!({"items": items, "count": items.len()}))
        }
        _ => {
            let trim = bool_or(input, "trim", false);
            let drop_empty = bool_or(input, "drop_empty", false);
            let mut items: Vec<String> = Vec::new();
            for part_res in re.split(hay) {
                let part = part_res.map_err(|e| ToolError::field("pattern", e.to_string()))?;
                let s = if trim { part.trim() } else { part };
                if !drop_empty || !s.is_empty() {
                    items.push(s.to_owned());
                }
            }
            Ok(json!({"items": items, "count": items.len()}))
        }
    }
}

struct RegexPreset {
    name: &'static str,
    category: &'static str,
    pattern: &'static str,
    description: &'static str,
    example: &'static str,
}

const REGEX_LIBRARY: &[RegexPreset] = &[
    RegexPreset {
        name: "Email",
        category: "contact",
        pattern: r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}",
        description: "Standard email address",
        example: "alex@example.com",
    },
    RegexPreset {
        name: "URL HTTP/HTTPS",
        category: "web",
        pattern: r#"https?://[^\s<>"']+"#,
        description: "HTTP/HTTPS web URL",
        example: "https://example.com/tools",
    },
    RegexPreset {
        name: "Domain name",
        category: "web",
        pattern: r"\b(?:[a-zA-Z0-9-]+\.)+[a-zA-Z]{2,}\b",
        description: "Valid domain name",
        example: "api.example.com",
    },
    RegexPreset {
        name: "VN mobile phone number",
        category: "vietnam",
        pattern: r"(?:\+84|84|0)(?:3|5|7|8|9)\d{8}\b",
        description: "10-digit Vietnamese mobile phone number",
        example: "0912345678",
    },
    RegexPreset {
        name: "VN landline phone number",
        category: "vietnam",
        pattern: r"(?:\+84|0)2\d{8,9}\b",
        description: "Vietnamese 02x area-code landline number",
        example: "02438251234",
    },
    RegexPreset {
        name: "Hotline 1800/1900",
        category: "vietnam",
        pattern: r"\b1[89]00[\s.-]?\d{4,6}\b",
        description: "Vietnamese 1800/1900 hotline number",
        example: "1800 1090",
    },
    RegexPreset {
        name: "VN Citizen ID (12-digit CCCD)",
        category: "vietnam",
        pattern: r"\b0\d{11}\b",
        description: "12-digit Vietnamese chip-based Citizen ID",
        example: "001201012345",
    },
    RegexPreset {
        name: "VN Legacy ID (9-digit CMND)",
        category: "vietnam",
        pattern: r"\b\d{9}\b",
        description: "Legacy 9-digit Vietnamese National ID",
        example: "012345678",
    },
    RegexPreset {
        name: "VN Tax Code",
        category: "vietnam",
        pattern: r"\b\d{10}(?:-\d{3})?\b",
        description: "10- or 13-digit Vietnamese business/personal tax code",
        example: "0101234567-001",
    },
    RegexPreset {
        name: "VN License Plate",
        category: "vietnam",
        pattern: r"\b\d{2}[A-Z]{1,2}\d?[- ]?\d{3}\.?\d{2}\b",
        description: "Vietnamese car / motorbike license plate",
        example: "30A-123.45",
    },
    RegexPreset {
        name: "IPv4",
        category: "network",
        pattern: r"\b(?:(?:25[0-5]|2[0-4]\d|[01]?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|[01]?\d?\d)\b",
        description: "Standard IPv4 address (0..255)",
        example: "192.168.1.1",
    },
    RegexPreset {
        name: "IPv6 (compressed & full)",
        category: "network",
        pattern: r"\b(?:[0-9a-fA-F]{1,4}:){7}[0-9a-fA-F]{1,4}\b|(?:[0-9a-fA-F]{1,4}:)*::(?:[0-9a-fA-F]{1,4}:)*[0-9a-fA-F]{0,4}",
        description: "IPv6 address",
        example: "2001:db8::1",
    },
    RegexPreset {
        name: "MAC Address",
        category: "network",
        pattern: r"\b(?:[0-9A-Fa-f]{2}[:-]){5}[0-9A-Fa-f]{2}\b",
        description: "48-bit physical MAC address",
        example: "00:1A:2B:3C:4D:5E",
    },
    RegexPreset {
        name: "Network Port (1-65535)",
        category: "network",
        pattern: r"\b(?:6553[0-5]|655[0-2]\d|65[0-4]\d{2}|6[0-4]\d{3}|[1-5]\d{4}|[1-9]\d{0,3})\b",
        description: "Valid TCP/UDP port number",
        example: "8443",
    },
    RegexPreset {
        name: "UUID v1-v7",
        category: "dev",
        pattern: r"\b[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[1-7][0-9a-fA-F]{3}-[89abAB][0-9a-fA-F]{3}-[0-9a-fA-F]{12}\b",
        description: "RFC 9562 UUID identifier",
        example: "550e8400-e29b-41d4-a716-446655440000",
    },
    RegexPreset {
        name: "JWT Token",
        category: "security",
        pattern: r"\beyJ[A-Za-z0-9_-]+\.eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]*\b",
        description: "3-part JSON Web Token",
        example: "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.sig",
    },
    RegexPreset {
        name: "SemVer (Version)",
        category: "dev",
        pattern: r"\bv?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?\b",
        description: "Semantic Versioning 2.0.0",
        example: "v1.4.2-beta.1",
    },
    RegexPreset {
        name: "Slug URL",
        category: "web",
        pattern: r"^[a-z0-9]+(?:-[a-z0-9]+)*$",
        description: "SEO URL slug with lowercase letters, digits, and hyphens",
        example: "xin-chao-omni-utility",
    },
    RegexPreset {
        name: "Hex Color",
        category: "design",
        pattern: r"#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})\b",
        description: "RGB/RGBA hex color code",
        example: "#0f766e",
    },
    RegexPreset {
        name: "ISO Date (YYYY-MM-DD)",
        category: "datetime",
        pattern: r"\b\d{4}-(?:0[1-9]|1[0-2])-(?:0[1-9]|[12]\d|3[01])\b",
        description: "ISO 8601 date",
        example: "2026-12-15",
    },
    RegexPreset {
        name: "VN Date (DD/MM/YYYY)",
        category: "datetime",
        pattern: r"\b(?:0?[1-9]|[12]\d|3[01])/(?:0?[1-9]|1[0-2])/\d{4}\b",
        description: "Vietnamese date format DD/MM/YYYY",
        example: "15/12/2026",
    },
    RegexPreset {
        name: "24h Time (HH:MM[:SS])",
        category: "datetime",
        pattern: r"\b(?:[01]\d|2[0-3]):[0-5]\d(?::[0-5]\d)?\b",
        description: "24-hour time",
        example: "14:30:00",
    },
    RegexPreset {
        name: "Strong password",
        category: "security",
        pattern: r"^(?=.*[a-z])(?=.*[A-Z])(?=.*\d)(?=.*[^A-Za-z0-9]).{8,}$",
        description: "At least 8 chars with uppercase, lowercase, digit, and special character",
        example: "OmniUtil@2026!",
    },
    RegexPreset {
        name: "Credit card (13-19 digits)",
        category: "security",
        pattern: r"\b(?:\d[ -]*?){13,19}\b",
        description: "Card number string (verify with Luhn check)",
        example: "4111-1111-1111-1111",
    },
    RegexPreset {
        name: "Hashtag Unicode",
        category: "social",
        pattern: r"(?:^|\s)#[\p{L}\p{N}_]+",
        description: "Hashtag supporting Unicode letters (including Vietnamese diacritics)",
        example: "#LậpTrình",
    },
    RegexPreset {
        name: "Mention (@user)",
        category: "social",
        pattern: r"(?:^|\s)@[A-Za-z0-9_.-]+",
        description: "User mention",
        example: "@infiniteagentlabs",
    },
    RegexPreset {
        name: "HTML Tag",
        category: "web",
        pattern: r"<([a-zA-Z][a-zA-Z0-9]*)\b[^>]*>.*?</\1>|<[a-zA-Z][a-zA-Z0-9]*\b[^>]*/?>",
        description: "Paired or self-closing HTML tag",
        example: "<div class=\"card\">hi</div>",
    },
    RegexPreset {
        name: "Link Markdown",
        category: "web",
        pattern: r"\[([^\]]+)\]\(([^)\s]+)\)",
        description: "Markdown link syntax",
        example: "[Omni Utility](https://example.com)",
    },
    RegexPreset {
        name: "Integer & Decimal Number",
        category: "number",
        pattern: r"-?\d+(?:\.\d+)?",
        description: "Real number with optional sign",
        example: "-42.5",
    },
    RegexPreset {
        name: "VND amount with dot separators",
        category: "vietnam",
        pattern: r"\b\d{1,3}(?:\.\d{3})+(?:,\d+)?\s*(?:đ|VNĐ|VND)?\b",
        description: "Currency format grouping 3 digits with dots",
        example: "1.250.000 đ",
    },
    RegexPreset {
        name: "Base64 String",
        category: "dev",
        pattern: r"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$",
        description: "Standard padded Base64 string",
        example: "SGVsbG8=",
    },
    RegexPreset {
        name: "Environment Variable (.env)",
        category: "dev",
        pattern: r"^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)\s*$",
        description: "KEY=VALUE pair in a config file",
        example: "PORT=8080",
    },
];

pub(super) fn regex_library(input: &Value) -> Value {
    let q = str_field(input, &["query", "search", "q", "text"])
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let cat = str_field(input, &["category"])
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    let items: Vec<Value> = REGEX_LIBRARY
        .iter()
        .filter(|p| cat.is_empty() || p.category == cat)
        .filter(|p| {
            q.is_empty()
                || p.name.to_ascii_lowercase().contains(&q)
                || p.description.to_ascii_lowercase().contains(&q)
                || p.category.contains(&q)
                || p.pattern.to_ascii_lowercase().contains(&q)
        })
        .map(|p| {
            json!({
                "name": p.name,
                "category": p.category,
                "pattern": p.pattern,
                "description": p.description,
                "example": p.example
            })
        })
        .collect();
    let categories: Vec<&str> = REGEX_LIBRARY
        .iter()
        .map(|p| p.category)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    json!({"items": items, "count": items.len(), "categories": categories})
}

// ---------------------------------------------------------------------------
// SemVer parser, comparator, npm range matcher, and list sorter
// ---------------------------------------------------------------------------

fn normalize_npm_range(raw: &str) -> String {
    // Support npm `||` union and space-separated comparator ranges (`>=1.0 <2.0` -> `>=1.0, <2.0`).
    raw.split("||")
        .map(|branch| {
            let tokens: Vec<&str> = branch.split_whitespace().collect();
            let mut merged = Vec::new();
            let mut i = 0;
            while i < tokens.len() {
                if matches!(tokens[i], ">=" | "<=" | ">" | "<" | "=" | "^" | "~")
                    && i + 1 < tokens.len()
                {
                    merged.push(format!("{}{}", tokens[i], tokens[i + 1]));
                    i += 2;
                } else {
                    merged.push(tokens[i].trim_start_matches('v').to_owned());
                    i += 1;
                }
            }
            merged.join(", ")
        })
        .collect::<Vec<_>>()
        .join(" || ")
}

pub(super) fn semver_tools(slug: &str, input: &Value) -> Result<Value> {
    if slug == "compare-semver" {
        if let Some(versions_arr) = input.get("versions").and_then(Value::as_array) {
            let mut parsed: Vec<semver::Version> = versions_arr
                .iter()
                .filter_map(Value::as_str)
                .map(|s| {
                    semver::Version::parse(s.trim().trim_start_matches('v'))
                        .map_err(|e| ToolError::field("versions", e.to_string()))
                })
                .collect::<Result<Vec<_>>>()?;
            parsed.sort();
            let sorted: Vec<String> = parsed.iter().map(ToString::to_string).collect();
            let range_str = str_field(input, &["range"]);
            if let Some(r_raw) = range_str {
                let norm_r = normalize_npm_range(r_raw);
                let req = semver::VersionReq::parse(&norm_r)
                    .map_err(|e| ToolError::field("range", format!("invalid range: {e}")))?;
                let matching: Vec<String> = parsed
                    .iter()
                    .filter(|v| req.matches(v))
                    .map(ToString::to_string)
                    .collect();
                let max_sat = matching.last().cloned();
                return Ok(json!({
                    "sorted": sorted,
                    "matching": matching,
                    "max_satisfying": max_sat,
                    "range": r_raw
                }));
            }
            return Ok(json!({
                "sorted": sorted,
                "min": sorted.first(),
                "max": sorted.last()
            }));
        }

        let a = str_field(input, &["a", "version", "v1"])
            .ok_or_else(|| ToolError::field("a", "missing version"))?;
        let va = semver::Version::parse(a.trim().trim_start_matches('v'))
            .map_err(|e| ToolError::field("a", e.to_string()))?;

        if let Some(r_raw) = str_field(input, &["range", "constraint", "req"]) {
            let norm_r = normalize_npm_range(r_raw);
            let req = semver::VersionReq::parse(&norm_r)
                .map_err(|e| ToolError::field("range", format!("invalid range: {e}")))?;
            return Ok(json!({
                "version": va.to_string(),
                "range": r_raw,
                "satisfies": req.matches(&va)
            }));
        }

        let b = str_field(input, &["b", "v2"])
            .ok_or_else(|| ToolError::field("b", "missing second version"))?;
        if let Ok(vb) = semver::Version::parse(b.trim().trim_start_matches('v')) {
            let ka = (va.major, va.minor, va.patch, va.pre.clone());
            let kb = (vb.major, vb.minor, vb.patch, vb.pre.clone());
            return Ok(json!({
                "ordering": if ka < kb { "less" } else if ka > kb { "greater" } else { "equal" },
                "a": va.to_string(),
                "b": vb.to_string()
            }));
        }
        let norm_b = normalize_npm_range(b);
        let req =
            semver::VersionReq::parse(&norm_b).map_err(|e| ToolError::field("b", e.to_string()))?;
        return Ok(json!({
            "version": va.to_string(),
            "range": b,
            "satisfies": req.matches(&va)
        }));
    }

    let a = str_field(input, &["a", "version", "v1"])
        .ok_or_else(|| ToolError::field("a", "missing version"))?;
    let va = semver::Version::parse(a.trim().trim_start_matches('v'))
        .map_err(|e| ToolError::field("a", e.to_string()))?;
    Ok(json!({
        "major": va.major,
        "minor": va.minor,
        "patch": va.patch,
        "prerelease": va.pre.to_string(),
        "build": va.build.to_string(),
        "next_major": format!("{}.0.0", va.major + 1),
        "next_minor": format!("{}.{}.0", va.major, va.minor + 1),
        "next_patch": format!("{}.{}.{}", va.major, va.minor, va.patch + 1)
    }))
}

// ---------------------------------------------------------------------------
// Timestamps (s / ms / us / ns + timezone + relative time)
// ---------------------------------------------------------------------------

pub(super) fn convert_timestamp(input: &Value, opts: &ExecuteOptions) -> Result<Value> {
    let raw = input
        .get("timestamp")
        .or_else(|| input.get("time"))
        .and_then(|v| {
            v.as_i64().map_or_else(
                || v.as_str().map(ToOwned::to_owned),
                |n| Some(n.to_string()),
            )
        })
        .or_else(|| str_field(input, &["text"]).map(ToOwned::to_owned))
        .ok_or_else(|| ToolError::field("timestamp", "missing timestamp"))?;
    let trimmed = raw.trim();
    let unit_opt = str_field(input, &["unit"]).map(str::to_ascii_lowercase);

    let (secs, nanos, unit_detected): (i64, u32, &'static str) = if let Ok(n) =
        trimmed.parse::<i128>()
    {
        let abs_digits = n.unsigned_abs().to_string().len();
        let u = unit_opt.as_deref().unwrap_or(if abs_digits >= 18 {
            "ns"
        } else if abs_digits >= 15 {
            "us"
        } else if abs_digits >= 12 {
            "ms"
        } else {
            "s"
        });
        match u {
            "ns" => {
                let s = n.div_euclid(1_000_000_000) as i64;
                let ns = n.rem_euclid(1_000_000_000) as u32;
                (s, ns, "nanoseconds")
            }
            "us" | "µs" => {
                let s = n.div_euclid(1_000_000) as i64;
                let ns = (n.rem_euclid(1_000_000) as u32) * 1_000;
                (s, ns, "microseconds")
            }
            "ms" => {
                let s = n.div_euclid(1_000) as i64;
                let ns = (n.rem_euclid(1_000) as u32) * 1_000_000;
                (s, ns, "milliseconds")
            }
            _ => (n as i64, 0, "seconds"),
        }
    } else if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(trimmed) {
        (dt.timestamp(), dt.timestamp_subsec_nanos(), "iso8601")
    } else if let Ok(dt) = chrono::DateTime::parse_from_rfc2822(trimmed) {
        (dt.timestamp(), dt.timestamp_subsec_nanos(), "rfc2822")
    } else if let Ok(ndt) = chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S") {
        (ndt.and_utc().timestamp(), 0, "datetime")
    } else if let Ok(nd) = chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        let ndt = nd.and_hms_opt(0, 0, 0).unwrap_or_default();
        (ndt.and_utc().timestamp(), 0, "date")
    } else {
        return Err(ToolError::field(
            "timestamp",
            "not a valid timestamp or ISO date",
        ));
    };

    let dt = chrono::Utc
        .timestamp_opt(secs, nanos)
        .single()
        .ok_or_else(|| ToolError::field("timestamp", "out of range"))?;
    let vn = chrono_tz::Asia::Ho_Chi_Minh;
    let tz_name = str_field(input, &["timezone", "tz"]).unwrap_or("Asia/Ho_Chi_Minh");
    let tz: chrono_tz::Tz = tz_name
        .parse()
        .map_err(|_| ToolError::field("timezone", format!("invalid timezone `{tz_name}`")))?;

    let diff_secs = dt.timestamp() - effective_now_utc(opts).timestamp();
    let abs_d = diff_secs.unsigned_abs();
    let rel_unit = if abs_d < 60 {
        format!("{abs_d} {}", if abs_d == 1 { "second" } else { "seconds" })
    } else if abs_d < 3600 {
        let m = abs_d / 60;
        format!("{m} {}", if m == 1 { "minute" } else { "minutes" })
    } else if abs_d < 86_400 {
        let h = abs_d / 3600;
        format!("{h} {}", if h == 1 { "hour" } else { "hours" })
    } else {
        let d = abs_d / 86_400;
        format!("{d} {}", if d == 1 { "day" } else { "days" })
    };
    let relative = if diff_secs == 0 {
        "just now".to_owned()
    } else if diff_secs > 0 {
        format!("in {rel_unit}")
    } else {
        format!("{rel_unit} ago")
    };

    Ok(json!({
        "unix": secs,
        "millis": dt.timestamp_millis(),
        "micros": dt.timestamp_micros(),
        "nanos": dt.timestamp_nanos_opt(),
        "unit_detected": unit_detected,
        "iso": dt.to_rfc3339(),
        "utc": dt.format("%Y-%m-%d %H:%M:%S").to_string(),
        "vietnam": dt.with_timezone(&vn).format("%Y-%m-%d %H:%M:%S").to_string(),
        "timezone": tz_name,
        "local": dt.with_timezone(&tz).format("%Y-%m-%d %H:%M:%S %Z").to_string(),
        "relative": relative
    }))
}

pub(super) fn current_timestamp(opts: &ExecuteOptions) -> Value {
    let now = effective_now_utc(opts);
    json!({
        "unix": now.timestamp(),
        "millis": now.timestamp_millis(),
        "micros": now.timestamp_micros(),
        "nanos": now.timestamp_nanos_opt(),
        "iso": now.to_rfc3339(),
        "y2038_remaining_secs": 2_147_483_647i64 - now.timestamp()
    })
}

// ---------------------------------------------------------------------------
// Unix Cron parser (0-6 & 7=Sun, MON-FRI, JAN-DEC, @aliases) + VI/EN explain
// ---------------------------------------------------------------------------

fn expand_cron_alias(expr: &str) -> &str {
    match expr.trim().to_ascii_lowercase().as_str() {
        "@yearly" | "@annually" => "0 0 1 1 *",
        "@monthly" => "0 0 1 * *",
        "@weekly" => "0 0 * * 0",
        "@daily" | "@midnight" => "0 0 * * *",
        "@hourly" => "0 * * * *",
        _ => expr.trim(),
    }
}

fn parse_cron_atom(
    s: &str,
    min: u32,
    max: u32,
    names: Option<&[(&str, u32)]>,
    wrap_sunday: bool,
) -> Result<u32> {
    let up = s.trim().to_ascii_uppercase();
    if let Some(table) = names {
        for (name, val) in table {
            if up == *name {
                return Ok(*val);
            }
        }
    }
    let mut n: u32 = up
        .parse()
        .map_err(|_| ToolError::field("cron", format!("invalid cron value: `{s}`")))?;
    if wrap_sunday && n == 7 {
        n = 0;
    }
    if n < min || n > max {
        return Err(ToolError::field(
            "cron",
            format!("value `{s}` is out of range {min}..={max}"),
        ));
    }
    Ok(n)
}

fn parse_cron_field(
    field: &str,
    min: u32,
    max: u32,
    names: Option<&[(&str, u32)]>,
    wrap_sunday: bool,
) -> Result<(BTreeSet<u32>, bool)> {
    let trimmed = field.trim();
    if trimmed == "*" {
        return Ok(((min..=max).collect(), true));
    }
    let mut set = BTreeSet::new();
    for part in trimmed.split(',') {
        let (base, step) = if let Some((b, s)) = part.split_once('/') {
            let st: u32 = s
                .parse()
                .map_err(|_| ToolError::field("cron", format!("invalid step value: `{s}`")))?;
            if st == 0 {
                return Err(ToolError::field("cron", "cron step must be > 0"));
            }
            (b, st)
        } else {
            (part, 1)
        };
        if base == "*" {
            let mut cur = min;
            while cur <= max {
                set.insert(cur);
                cur += step;
            }
        } else if let Some((a, b)) = base.split_once('-') {
            let start = parse_cron_atom(a, min, max, names, wrap_sunday)?;
            let mut end = parse_cron_atom(b, min, max, names, wrap_sunday)?;
            if wrap_sunday && end == 0 && start > 0 {
                end = 7;
            }
            if start > end {
                return Err(ToolError::field(
                    "cron",
                    format!("reversed cron range `{base}`"),
                ));
            }
            let mut cur = start;
            while cur <= end {
                set.insert(if wrap_sunday && cur == 7 { 0 } else { cur });
                cur += step;
            }
        } else {
            let v = parse_cron_atom(base, min, max, names, wrap_sunday)?;
            if part.contains('/') {
                let mut cur = v;
                while cur <= max {
                    set.insert(cur);
                    cur += step;
                }
            } else {
                set.insert(v);
            }
        }
    }
    Ok((set, false))
}

const MONTH_NAMES: &[(&str, u32)] = &[
    ("JAN", 1),
    ("FEB", 2),
    ("MAR", 3),
    ("APR", 4),
    ("MAY", 5),
    ("JUN", 6),
    ("JUL", 7),
    ("AUG", 8),
    ("SEP", 9),
    ("OCT", 10),
    ("NOV", 11),
    ("DEC", 12),
];

const DOW_NAMES: &[(&str, u32)] = &[
    ("SUN", 0),
    ("MON", 1),
    ("TUE", 2),
    ("WED", 3),
    ("THU", 4),
    ("FRI", 5),
    ("SAT", 6),
];

fn dow_name_vi(d: u32) -> &'static str {
    match d {
        0 | 7 => "Chủ Nhật",
        1 => "Thứ Hai",
        2 => "Thứ Ba",
        3 => "Thứ Tư",
        4 => "Thứ Năm",
        5 => "Thứ Sáu",
        6 => "Thứ Bảy",
        _ => "?",
    }
}

fn dow_name_en(d: u32) -> &'static str {
    match d {
        0 | 7 => "Sunday",
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        6 => "Saturday",
        _ => "?",
    }
}

struct CronDescInput<'a> {
    min_raw: &'a str,
    hour_raw: &'a str,
    dom_raw: &'a str,
    mon_raw: &'a str,
    dow_raw: &'a str,
    mins: &'a BTreeSet<u32>,
    hours: &'a BTreeSet<u32>,
    doms: &'a BTreeSet<u32>,
    months: &'a BTreeSet<u32>,
    dows: &'a BTreeSet<u32>,
    dom_any: bool,
    dow_any: bool,
}

fn describe_cron_fields(c: &CronDescInput<'_>) -> (String, String) {
    let CronDescInput {
        min_raw,
        hour_raw,
        dom_raw,
        mon_raw,
        dow_raw,
        mins,
        hours,
        doms,
        months,
        dows,
        dom_any,
        dow_any,
    } = *c;
    let time_vi = if min_raw == "*" && hour_raw == "*" {
        "Mỗi phút".to_owned()
    } else if let Some(step) = min_raw.strip_prefix("*/") {
        if hour_raw == "*" {
            format!("Mỗi {step} phút")
        } else {
            format!("Mỗi {step} phút vào giờ {hour_raw}")
        }
    } else if mins.len() == 1 && hours.len() == 1 {
        let m = *mins.iter().next().unwrap_or(&0);
        let h = *hours.iter().next().unwrap_or(&0);
        format!("Vào lúc {h:02}:{m:02}")
    } else if mins.len() == 1 && hour_raw == "*" {
        let m = *mins.iter().next().unwrap_or(&0);
        format!("Vào phút thứ {m:02} mỗi giờ")
    } else {
        format!("Vào phút [{min_raw}], giờ [{hour_raw}]")
    };

    let time_en = if min_raw == "*" && hour_raw == "*" {
        "Every minute".to_owned()
    } else if let Some(step) = min_raw.strip_prefix("*/") {
        if hour_raw == "*" {
            format!("Every {step} minutes")
        } else {
            format!("Every {step} minutes past hour {hour_raw}")
        }
    } else if mins.len() == 1 && hours.len() == 1 {
        let m = *mins.iter().next().unwrap_or(&0);
        let h = *hours.iter().next().unwrap_or(&0);
        format!("At {h:02}:{m:02}")
    } else if mins.len() == 1 && hour_raw == "*" {
        let m = *mins.iter().next().unwrap_or(&0);
        format!("At minute {m:02} past every hour")
    } else {
        format!("At minute [{min_raw}], hour [{hour_raw}]")
    };

    let mut vi_parts = vec![time_vi];
    let mut en_parts = vec![time_en];

    if !dom_any {
        let ds: Vec<String> = doms.iter().map(ToString::to_string).collect();
        vi_parts.push(format!("vào ngày {} trong tháng", ds.join(", ")));
        en_parts.push(format!("on day {} of month", ds.join(", ")));
    }
    if !dow_any {
        let vi_d: Vec<&str> = dows.iter().map(|d| dow_name_vi(*d)).collect();
        let en_d: Vec<&str> = dows.iter().map(|d| dow_name_en(*d)).collect();
        vi_parts.push(format!("vào {}", vi_d.join(", ")));
        en_parts.push(format!("on {}", en_d.join(", ")));
    }
    if mon_raw != "*" {
        let ms: Vec<String> = months.iter().map(|m| format!("tháng {m}")).collect();
        let ems: Vec<String> = months.iter().map(|m| format!("month {m}")).collect();
        vi_parts.push(format!("trong {}", ms.join(", ")));
        en_parts.push(format!("in {}", ems.join(", ")));
    }
    let _ = dow_raw;
    let _ = dom_raw;
    (vi_parts.join(", "), en_parts.join(", "))
}

pub(super) fn explain_cron(input: &Value, opts: &ExecuteOptions) -> Result<Value> {
    let raw = str_field(input, &["cron", "expr", "expression", "text"])
        .ok_or_else(|| ToolError::field("cron", "missing cron expression"))?;
    let expanded = expand_cron_alias(raw);
    let parts: Vec<&str> = expanded.split_whitespace().collect();
    if parts.len() == 7 {
        if let Ok(sched) = expanded.parse::<cron::Schedule>() {
            let now_utc = effective_now_utc(opts);
            let next: Vec<String> = sched
                .after(&now_utc)
                .take(u64_or(input, "next", 10).clamp(1, 50) as usize)
                .map(|d| d.to_rfc3339())
                .collect();
            return Ok(json!({
                "valid": true,
                "expression": raw.trim(),
                "normalized": expanded,
                "timezone": "UTC",
                "description": format!("7-field Quartz cron expression: {expanded}"),
                "description_vi": format!("Biểu thức cron Quartz 7 trường: {expanded}"),
                "description_en": format!("7-field Quartz cron expression: {expanded}"),
                "next": next
            }));
        }
    }
    let (sec_set, min_raw, hour_raw, dom_raw, mon_raw, dow_raw) = match parts.as_slice() {
        [m, h, dom, mon, dow] => (None, *m, *h, *dom, *mon, *dow),
        [s, m, h, dom, mon, dow] => {
            let (secs, _) = parse_cron_field(s, 0, 59, None, false)?;
            (Some(secs), *m, *h, *dom, *mon, *dow)
        }
        _ => {
            return Err(ToolError::field(
                "cron",
                "cron expression must have 5 fields (minute hour day month weekday) or an alias (@daily, @hourly...)",
            ))
        }
    };

    let (mins, _) = parse_cron_field(min_raw, 0, 59, None, false)?;
    let (hours, _) = parse_cron_field(hour_raw, 0, 23, None, false)?;
    let (doms, dom_any) = parse_cron_field(dom_raw, 1, 31, None, false)?;
    let (months, _) = parse_cron_field(mon_raw, 1, 12, Some(MONTH_NAMES), false)?;
    let (dows, dow_any) = parse_cron_field(dow_raw, 0, 7, Some(DOW_NAMES), true)?;

    let count = u64_or(input, "next", 10).clamp(1, 50) as usize;
    let tz_name = str_field(input, &["timezone", "tz"]).unwrap_or("UTC");
    let tz: chrono_tz::Tz = tz_name
        .parse()
        .map_err(|_| ToolError::field("timezone", format!("invalid timezone `{tz_name}`")))?;

    let now_utc = effective_now_utc(opts);
    let mut cur: DateTime<chrono_tz::Tz> = if let Some(secs) = &sec_set {
        let _ = secs;
        now_utc.with_timezone(&tz) + ChronoDuration::seconds(1)
    } else {
        let local = now_utc.with_timezone(&tz);
        let base = local
            .with_second(0)
            .and_then(|d| d.with_nanosecond(0))
            .unwrap_or(local);
        base + ChronoDuration::minutes(1)
    };

    let mut next_times = Vec::with_capacity(count);
    // Bound iteration up to ~8 years of minutes (~4.2M steps) using fast calendar skipping.
    let max_limit = now_utc + ChronoDuration::days(366 * 8);
    let mut guard = 0usize;
    while next_times.len() < count
        && cur.with_timezone(&chrono::Utc) <= max_limit
        && guard < 600_000
    {
        guard += 1;
        let month = cur.month();
        if !months.contains(&month) {
            let next_m = if month == 12 {
                tz.with_ymd_and_hms(cur.year() + 1, 1, 1, 0, 0, 0)
                    .earliest()
            } else {
                tz.with_ymd_and_hms(cur.year(), month + 1, 1, 0, 0, 0)
                    .earliest()
            };
            cur = next_m.unwrap_or_else(|| cur + ChronoDuration::days(1));
            continue;
        }
        let dom = cur.day();
        let dow = cur.weekday().num_days_from_sunday();
        let day_match = match (dom_any, dow_any) {
            (true, true) => true,
            (false, true) => doms.contains(&dom),
            (true, false) => dows.contains(&dow),
            // POSIX standard: when both DOM and DOW are restricted, either matches!
            (false, false) => doms.contains(&dom) || dows.contains(&dow),
        };
        if !day_match {
            let next_d = (cur + ChronoDuration::days(1))
                .date_naive()
                .and_hms_opt(0, 0, 0)
                .and_then(|ndt| ndt.and_local_timezone(tz).earliest());
            cur = next_d.unwrap_or_else(|| cur + ChronoDuration::days(1));
            continue;
        }
        let hour = cur.hour();
        if !hours.contains(&hour) {
            cur += ChronoDuration::hours(1);
            if let Some(aligned) = cur.with_minute(0).and_then(|d| d.with_second(0)) {
                cur = aligned;
            }
            continue;
        }
        let minute = cur.minute();
        if !mins.contains(&minute) {
            cur += ChronoDuration::minutes(1);
            if let Some(aligned) = cur.with_second(0) {
                cur = aligned;
            }
            continue;
        }
        if let Some(secs) = &sec_set {
            let sec = cur.second();
            if !secs.contains(&sec) {
                cur += ChronoDuration::seconds(1);
                continue;
            }
            next_times.push(cur.to_rfc3339());
            cur += ChronoDuration::seconds(1);
        } else {
            next_times.push(cur.to_rfc3339());
            cur += ChronoDuration::minutes(1);
        }
    }

    let (desc_vi, desc_en) = describe_cron_fields(&CronDescInput {
        min_raw,
        hour_raw,
        dom_raw,
        mon_raw,
        dow_raw,
        mins: &mins,
        hours: &hours,
        doms: &doms,
        months: &months,
        dows: &dows,
        dom_any,
        dow_any,
    });

    Ok(json!({
        "valid": true,
        "expression": raw.trim(),
        "normalized": format!("{min_raw} {hour_raw} {dom_raw} {mon_raw} {dow_raw}"),
        "timezone": tz_name,
        "description": desc_en,
        "description_vi": desc_vi,
        "description_en": desc_en,
        "fields": {
            "minute": min_raw,
            "hour": hour_raw,
            "day_of_month": dom_raw,
            "month": mon_raw,
            "day_of_week": dow_raw
        },
        "next": next_times
    }))
}
