//! JSON, CSV, YAML, Chart, Schema, JSONPath, Statistics, and Mock-Data tools.

mod chart_mock_stats;
mod csv_tools;
mod json_tools;
mod jsonpath;

use crate::common::*;
use omni_utility_core::{ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::{json, Map, Value};

pub const SLUGS: &[&str] = &[
    "format-json",
    "csv-viewer",
    "csv-to-json",
    "csv-to-tsv",
    "tsv-to-csv",
    "csv-delimiter-converter",
    "format-csv",
    "csv-to-sql",
    "clean-csv",
    "deduplicate-csv-rows",
    "merge-csv-columns",
    "split-csv-column",
    "handle-empty-csv-cells",
    "analyze-csv",
    "validate-csv",
    "csv-chart-generator",
    "csv-editor",
    "validate-json",
    "minify-json",
    "escape-json-string",
    "unescape-json-string",
    "sort-json-keys",
    "flatten-json",
    "unflatten-json",
    "yaml-json-converter",
    "json-to-csv",
    "json-to-sql",
    "json-to-typescript",
    "json-schema-validator",
    "compare-json",
    "jsonpath-query",
    "json-tree-viewer",
    "json-studio",
    "descriptive-statistics",
    "percentile-calculator",
    "standard-deviation-calculator",
    "mock-data-generator",
    "mock-csv-generator",
    "mock-json-generator",
];

/// Run a data tool.
pub fn run(slug: &str, input: &Value, _opts: &ExecuteOptions) -> Result<ToolOutput> {
    let out: Value = match slug {
        "format-json" => {
            let v = json_tools::parse_json(input)?;
            let indent = (u64_or(input, "indent", 2) as usize).min(16);
            let sorted = bool_or(input, "sort_keys", false);
            let v = if sorted {
                json_tools::sort_keys(&v, false, true, false)
            } else {
                v
            };
            let mut s = if indent == 0 {
                serde_json::to_string(&v)
            } else {
                let mut buf = Vec::new();
                let pad = vec![b' '; indent];
                let fmt = serde_json::ser::PrettyFormatter::with_indent(pad.as_slice());
                let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
                serde::Serialize::serialize(&v, &mut ser)
                    .map(|()| String::from_utf8(buf).unwrap_or_default())
            }
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            if !s.ends_with('\n') {
                s.push('\n');
            }
            json!({"text": s})
        }
        "minify-json" => {
            let raw = json_tools::json_text(input)?;
            if bool_or(input, "validate", false) {
                let _ = json_tools::parse_json_str(&raw)?;
            }
            let mut out = String::with_capacity(raw.len());
            let mut in_string = false;
            let mut escaped = false;
            for c in raw.chars() {
                if in_string {
                    out.push(c);
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == '"' {
                        in_string = false;
                    }
                } else if c == '"' {
                    in_string = true;
                    out.push(c);
                } else if !c.is_whitespace() {
                    out.push(c);
                }
            }
            json!({
                "text": out,
                "bytes_before": raw.len(),
                "bytes_after": out.len(),
                "saved_bytes": raw.len().saturating_sub(out.len())
            })
        }
        "escape-json-string" => {
            let raw = json_tools::json_text(input)?;
            let escape_unicode = bool_or(input, "escape_unicode", false);
            let wrap_quotes = bool_or(input, "wrap_quotes", false);
            let mut out = String::with_capacity(raw.len());
            for c in raw.chars() {
                match c {
                    '\\' => out.push_str("\\\\"),
                    '"' => out.push_str("\\\""),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
                    c if escape_unicode && (c as u32) > 0x7E => {
                        let n = c as u32;
                        if n <= 0xFFFF {
                            out.push_str(&format!("\\u{n:04X}"));
                        } else {
                            let v = n - 0x10000;
                            out.push_str(&format!(
                                "\\u{:04X}\\u{:04X}",
                                0xD800 + (v >> 10),
                                0xDC00 + (v & 0x3FF)
                            ));
                        }
                    }
                    c => out.push(c),
                }
            }
            if wrap_quotes {
                json!({"text": format!("\"{out}\"")})
            } else {
                json!({"text": out})
            }
        }
        "unescape-json-string" => json_tools::unescape_json_str(input)?,
        "sort-json-keys" => {
            let v = json_tools::parse_json(input)?;
            let desc = bool_or(input, "descending", false);
            let recursive = bool_or(input, "recursive", true);
            let sort_arrays = bool_or(input, "sort_arrays", false);
            let sorted = json_tools::sort_keys(&v, desc, recursive, sort_arrays);
            json!({"text": serde_json::to_string_pretty(&sorted).unwrap_or_default()})
        }
        "flatten-json" => {
            let v = json_tools::parse_json(input)?;
            let delim = str_field(input, &["delimiter", "sep"]).unwrap_or(".");
            let bracket_arrays = bool_or(input, "bracket_arrays", false);
            let max_depth = u64_or(input, "max_depth", 64).clamp(1, 128) as usize;
            let mut m = Map::new();
            json_tools::flatten_json(&v, "", delim, bracket_arrays, 0, max_depth, &mut m);
            json!({"json": Value::Object(m)})
        }
        "unflatten-json" => {
            let v = json_tools::parse_json(input)?;
            let m = v
                .as_object()
                .ok_or_else(|| ToolError::field("json", "a flat object is required"))?;
            let delim = str_field(input, &["delimiter", "sep"]).unwrap_or(".");
            let num_arr = bool_or(input, "numeric_keys_as_array", true);
            json!({"json": json_tools::unflatten_json(m, delim, num_arr)?})
        }
        "yaml-json-converter" => json_tools::yaml_json_convert(input)?,
        "validate-json" => match serde_json::from_str::<Value>(&json_tools::json_text(input)?) {
            Ok(v) => json!({
                "text": serde_json::to_string_pretty(&v).unwrap_or_default(),
                "valid": true,
                "type": match v {
                    Value::Object(_) => "object",
                    Value::Array(_) => "array",
                    Value::String(_) => "string",
                    Value::Number(_) => "number",
                    Value::Bool(_) => "boolean",
                    Value::Null => "null",
                }
            }),
            Err(e) => json!({
                "valid": false,
                "error": e.to_string(),
                "line": e.line(),
                "column": e.column()
            }),
        },
        "json-to-csv" => {
            let v = json_tools::parse_json(input)?;
            let delim = csv_tools::csv_delim(input);
            let flatten_nested = bool_or(input, "flatten", true);
            let csv_str = json_tools::json_to_csv_opts(&v, delim, flatten_nested)?;
            let trimmed = csv_str.trim_end_matches('\n');
            let mut out_csv = if trimmed == "\"\"" || trimmed.is_empty() {
                String::new()
            } else {
                trimmed.to_owned()
            };
            if bool_or(input, "bom", false) && !out_csv.is_empty() {
                out_csv = format!("\u{feff}{out_csv}");
            }
            json!({"csv": out_csv})
        }
        "json-to-sql" => json_tools::json_to_sql_opts(input)?,
        "json-to-typescript" => {
            let v = json_tools::parse_json(input)?;
            let root = str_field(input, &["root_name", "rootName"]).unwrap_or("Root");
            let use_type = bool_or(input, "use_type", false);
            let readonly = bool_or(input, "readonly", false);
            json!({"typescript": json_tools::json_to_typescript_opts(&v, root, use_type, readonly)})
        }
        "json-schema-validator" => json_tools::json_schema_tool(input)?,
        "compare-json" => json_tools::compare_json(input)?,
        "jsonpath-query" => {
            let v = json_tools::parse_json(input)?;
            let path = str_field(input, &["path", "query"]).unwrap_or("$");
            let (items, paths) = jsonpath::query_jsonpath(&v, path)?;
            json!({"items": items, "paths": paths, "count": items.len()})
        }
        "json-tree-viewer" | "json-studio" => json_tools::tree_or_studio(slug, input)?,
        "csv-viewer"
        | "csv-editor"
        | "csv-to-json"
        | "csv-to-tsv"
        | "tsv-to-csv"
        | "csv-delimiter-converter"
        | "format-csv"
        | "csv-to-sql"
        | "clean-csv"
        | "deduplicate-csv-rows"
        | "merge-csv-columns"
        | "split-csv-column"
        | "handle-empty-csv-cells"
        | "analyze-csv"
        | "validate-csv" => csv_tools::run_csv_tool(slug, input)?,
        "csv-chart-generator" => return chart_mock_stats::csv_chart(input),
        "descriptive-statistics" | "percentile-calculator" | "standard-deviation-calculator" => {
            chart_mock_stats::stats_tool(slug, input)?
        }
        "mock-data-generator" | "mock-csv-generator" | "mock-json-generator" => {
            chart_mock_stats::mock_data_tool(slug, input)?
        }
        _ => {
            return Err(ToolError::new(
                ErrorCode::NotFound,
                format!("data handler does not support `{slug}`"),
            ))
        }
    };
    Ok(ToolOutput::json(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn extract_out(data: &Value) -> String {
        if let Some(s) = data.get("text").and_then(Value::as_str) {
            return s.to_owned();
        }
        if let Some(s) = data.get("yaml").and_then(Value::as_str) {
            return s.to_owned();
        }
        if let Some(s) = data.get("sql").and_then(Value::as_str) {
            return s.to_owned();
        }
        if let Some(s) = data.get("csv").and_then(Value::as_str) {
            return s.to_owned();
        }
        if let Some(s) = data.get("typescript").and_then(Value::as_str) {
            return s.to_owned();
        }
        if let Some(j) = data.get("json") {
            return serde_json::to_string_pretty(j).unwrap_or_default();
        }
        serde_json::to_string(data).unwrap_or_default()
    }

    #[test]
    fn data_conversion_and_text_roundtrip_contracts() {
        let opts = ExecuteOptions::default();

        let csv_to_json = run(
            "csv-to-json",
            &json!({ "text": "id,name\n1,Alpha\n2,Beta" }),
            &opts,
        )
        .expect("csv-to-json");
        let json_str = extract_out(&csv_to_json.result);
        assert!(json_str.contains("Alpha") && json_str.contains("Beta"));

        let json_to_csv =
            run("json-to-csv", &json!({ "text": json_str }), &opts).expect("json-to-csv");
        let csv_out = extract_out(&json_to_csv.result);
        assert!(csv_out.contains("id") && csv_out.contains("Alpha"));

        let fmt_json = run(
            "format-json",
            &json!({ "text": r#"{"app":"omni-utility","count":2}"# }),
            &opts,
        )
        .expect("format-json");
        let fmt_out = extract_out(&fmt_json.result);
        assert!(fmt_out.contains('\n') && fmt_out.contains("omni-utility"));

        let min_json = run(
            "minify-json",
            &json!({ "text": "{\n  \"app\": \"omni-utility\",\n  \"count\": 2\n}" }),
            &opts,
        )
        .expect("minify-json");
        assert_eq!(
            extract_out(&min_json.result),
            r#"{"app":"omni-utility","count":2}"#
        );

        let json_to_yaml = run(
            "yaml-json-converter",
            &json!({ "text": r#"{"app":"omni-utility","count":2}"#, "to": "yaml" }),
            &opts,
        )
        .expect("yaml-json-converter to yaml");
        let yaml_out = json_to_yaml.result["yaml"].as_str().unwrap();
        assert!(yaml_out.contains("omni-utility"));

        let yaml_to_json = run(
            "yaml-json-converter",
            &json!({ "text": yaml_out, "to": "json" }),
            &opts,
        )
        .expect("yaml-json-converter to json");
        assert_eq!(yaml_to_json.result["json"]["app"], "omni-utility");
        assert_eq!(yaml_to_json.result["json"]["count"], 2);
    }

    #[test]
    fn data_upgrades_schema_jsonpath_studio_csv_chart_mock_stats() {
        let opts = ExecuteOptions::default();

        // JSON Schema validate + generate
        let schema_gen = run(
            "json-schema-validator",
            &json!({"mode": "generate", "json": [{"id": 1, "email": "a@b.com", "tags": ["x"]}]}),
            &opts,
        )
        .unwrap();
        assert_eq!(schema_gen.result["schema"]["type"], "array");
        let schema_bad = run(
            "json-schema-validator",
            &json!({"json": {"age": "nope"}, "schema": {"type": "object", "properties": {"age": {"type": "integer"}}, "required": ["age"]}}),
            &opts,
        )
        .unwrap();
        assert_eq!(schema_bad.result["valid"], false);
        assert!(!schema_bad.result["errors"].as_array().unwrap().is_empty());

        // JSONPath recursive descent, slice, filter, negative index
        let jp = run(
            "jsonpath-query",
            &json!({"json": {"users": [{"name": "An", "age": 20}, {"name": "Bình", "age": 15}]}, "path": "$.users[?(@.age >= 18)].name"}),
            &opts,
        )
        .unwrap();
        assert_eq!(jp.result["items"], json!(["An"]));

        // CSV editor + cleaner + stats
        let ed = run(
            "csv-editor",
            &json!({"csv": "name,age\nAn,30\nAn,30\nBình,\n", "op": "dedup"}),
            &opts,
        )
        .unwrap();
        assert_eq!(ed.result["rows"].as_array().unwrap().len(), 2);

        // Percentiles + std dev
        let pct = run(
            "percentile-calculator",
            &json!({"numbers": [10, 20, 30, 40, 50], "p": 90}),
            &opts,
        )
        .unwrap();
        assert!(pct.result["custom_percentile"].as_f64().is_some());
        let sd = run(
            "standard-deviation-calculator",
            &json!({"numbers": [2, 4, 4, 4, 5, 5, 7, 9]}),
            &opts,
        )
        .unwrap();
        assert!((sd.result["sd_population"].as_f64().unwrap() - 2.0).abs() < 1e-6);

        // Chart SVG + PNG (with negative values!)
        let ch = run(
            "csv-chart-generator",
            &json!({"csv": "label,val\nA,-10\nB,20", "type": "bar"}),
            &opts,
        )
        .unwrap();
        assert_eq!(ch.artifacts.len(), 2);
        let svg = std::str::from_utf8(&ch.artifacts[0].bytes).unwrap();
        assert!(!svg.contains("width=\"-"));
        assert!(ch.artifacts[1].bytes.starts_with(b"\x89PNG"));

        // Mock data
        let mk = run(
            "mock-data-generator",
            &json!({"rows": 5, "fields": ["vn_name", "vn_phone", "email", "uuid"]}),
            &opts,
        )
        .unwrap();
        assert_eq!(mk.result["json"].as_array().unwrap().len(), 5);

        // Unflatten sparse huge index guard
        let huge = run(
            "unflatten-json",
            &json!({"json": {"a.999999999": 1}}),
            &opts,
        )
        .unwrap();
        assert_eq!(huge.result["json"]["a"]["999999999"], 1);
    }
}
