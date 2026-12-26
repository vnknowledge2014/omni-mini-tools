//! CSV viewer, studio editor, cleaners, converters, split/merge/fill, profiler, and validator.

use crate::common::*;
use omni_utility_core::{ErrorCode, Result, ToolError};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub(super) fn parse_delim_str(s: &str) -> u8 {
    match s {
        "\\t" | "tab" => b'\t',
        ";" => b';',
        "|" => b'|',
        "," => b',',
        other => other.as_bytes().first().copied().unwrap_or(b','),
    }
}

pub(super) fn csv_delim(input: &Value) -> u8 {
    str_field(input, &["delimiter", "sep"]).map_or(b',', parse_delim_str)
}

pub(super) fn detect_delim(raw: &str) -> u8 {
    let line = raw
        .trim_start_matches('\u{feff}')
        .lines()
        .next()
        .unwrap_or("");
    let comma = line.matches(',').count();
    let semi = line.matches(';').count();
    let tab = line.matches('\t').count();
    let pipe = line.matches('|').count();
    let best = comma.max(semi).max(tab).max(pipe);
    if best == pipe && pipe > 0 {
        b'|'
    } else if best == semi && semi > 0 {
        b';'
    } else if best == tab && tab > 0 {
        b'\t'
    } else {
        b','
    }
}

fn raw_csv_text(input: &Value) -> Result<String> {
    let raw = str_field(input, &["csv", "text", "content", "input", "value"])
        .ok_or_else(|| ToolError::field("csv", "missing CSV data"))?;
    Ok(raw.strip_prefix('\u{feff}').unwrap_or(raw).to_owned())
}

pub(super) fn parse_csv_with_delim(
    input: &Value,
    delim: u8,
) -> Result<(Vec<String>, Vec<Vec<String>>)> {
    let text = raw_csv_text(input)?;
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delim)
        .has_headers(true)
        .flexible(true)
        .from_reader(text.as_bytes());
    let h: Vec<String> = rdr
        .headers()
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, format!("CSV header error: {e}")))?
        .iter()
        .map(ToOwned::to_owned)
        .collect();
    let mut rows = Vec::new();
    for rec in rdr.records() {
        let rec =
            rec.map_err(|e| ToolError::new(ErrorCode::DecodeError, format!("CSV row error: {e}")))?;
        rows.push(rec.iter().map(ToOwned::to_owned).collect());
    }
    Ok((h, rows))
}

pub(super) fn parse_csv(input: &Value) -> Result<(Vec<String>, Vec<Vec<String>>)> {
    let delim = if bool_or(input, "auto_delimiter", false) {
        let raw = raw_csv_text(input)?;
        detect_delim(&raw)
    } else {
        csv_delim(input)
    };
    parse_csv_with_delim(input, delim)
}

pub(super) fn write_csv(headers: &[String], rows: &[Vec<String>], delim: u8) -> Result<String> {
    let mut wtr = csv::WriterBuilder::new()
        .delimiter(delim)
        .from_writer(Vec::new());
    wtr.write_record(headers)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    for row in rows {
        wtr.write_record(row)
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    }
    let bytes = wtr
        .into_inner()
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    String::from_utf8(bytes)
        .map_err(|_| ToolError::new(ErrorCode::EncodeError, "CSV is not valid UTF-8"))
}

fn is_na_token(s: &str, treat_na: bool) -> bool {
    let t = s.trim();
    if t.is_empty() {
        return true;
    }
    treat_na
        && matches!(
            t.to_ascii_lowercase().as_str(),
            "na" | "n/a" | "null" | "none" | "nan" | "-" | "?"
        )
}

fn infer_cell(s: &str) -> Value {
    if s.eq_ignore_ascii_case("true") {
        Value::Bool(true)
    } else if s.eq_ignore_ascii_case("false") {
        Value::Bool(false)
    } else if s.eq_ignore_ascii_case("null") {
        Value::Null
    } else if let Ok(i) = s.parse::<i64>() {
        json!(i)
    } else if let Ok(f) = s.parse::<f64>() {
        json!(f)
    } else {
        json!(s)
    }
}

fn rows_to_json_typed(h: &[String], r: &[Vec<String>], nested_dots: bool) -> Value {
    Value::Array(
        r.iter()
            .map(|row| {
                if nested_dots {
                    let mut flat = Map::new();
                    for (i, key) in h.iter().enumerate() {
                        flat.insert(
                            key.clone(),
                            infer_cell(row.get(i).map_or("", String::as_str)),
                        );
                    }
                    super::json_tools::unflatten_json(&flat, ".", false)
                        .unwrap_or(Value::Object(flat))
                } else {
                    let mut m = Map::new();
                    for (i, key) in h.iter().enumerate() {
                        m.insert(
                            key.clone(),
                            infer_cell(row.get(i).map_or("", String::as_str)),
                        );
                    }
                    Value::Object(m)
                }
            })
            .collect(),
    )
}

fn infer_col_type(values: &[String], treat_na: bool) -> &'static str {
    let non_empty: Vec<&String> = values
        .iter()
        .filter(|v| !is_na_token(v, treat_na))
        .collect();
    if non_empty.is_empty() {
        return "empty";
    }
    if non_empty.iter().all(|v| v.trim().parse::<i64>().is_ok()) {
        return "integer";
    }
    if non_empty
        .iter()
        .all(|v| v.trim().replace(',', ".").parse::<f64>().is_ok())
    {
        return "number";
    }
    if non_empty
        .iter()
        .all(|v| chrono::NaiveDate::parse_from_str(v.trim(), "%Y-%m-%d").is_ok())
    {
        return "date";
    }
    if non_empty.iter().all(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "true" | "false" | "1" | "0"
        )
    }) {
        return "boolean";
    }
    "text"
}

fn format_csv_table(
    headers: &[String],
    rows: &[Vec<String>],
    mode: &str,
    delim: u8,
) -> Result<String> {
    match mode {
        "aligned" | "fixed" => {
            let mut widths: Vec<usize> = headers.iter().map(|h| h.chars().count()).collect();
            for row in rows {
                for (i, cell) in row.iter().enumerate() {
                    if i < widths.len() {
                        widths[i] = widths[i].max(cell.chars().count());
                    }
                }
            }
            let fmt_row = |cells: &[String]| -> String {
                (0..headers.len())
                    .map(|i| {
                        let c = cells.get(i).map_or("", String::as_str);
                        format!("{c:<width$}", width = widths[i])
                    })
                    .collect::<Vec<_>>()
                    .join("  ")
                    .trim_end()
                    .to_owned()
            };
            let mut lines = vec![fmt_row(headers)];
            let sep: String = widths
                .iter()
                .map(|w| "-".repeat(*w))
                .collect::<Vec<_>>()
                .join("  ");
            lines.push(sep);
            for r in rows {
                lines.push(fmt_row(r));
            }
            Ok(lines.join("\n"))
        }
        "markdown" | "md" => {
            let esc_md = |s: &str| s.replace('|', "\\|");
            let hdr = format!(
                "| {} |",
                headers
                    .iter()
                    .map(|h| esc_md(h))
                    .collect::<Vec<_>>()
                    .join(" | ")
            );
            let sep = format!("| {} |", vec!["---"; headers.len()].join(" | "));
            let mut lines = vec![hdr, sep];
            for r in rows {
                let line = (0..headers.len())
                    .map(|i| esc_md(r.get(i).map_or("", String::as_str)))
                    .collect::<Vec<_>>()
                    .join(" | ");
                lines.push(format!("| {line} |"));
            }
            Ok(lines.join("\n"))
        }
        "html" => {
            let mut out = String::from("<table>\n  <thead>\n    <tr>");
            for h in headers {
                out.push_str(&format!("<th>{}</th>", html_escape(h)));
            }
            out.push_str("</tr>\n  </thead>\n  <tbody>\n");
            for r in rows {
                out.push_str("    <tr>");
                for i in 0..headers.len() {
                    out.push_str(&format!(
                        "<td>{}</td>",
                        html_escape(r.get(i).map_or("", String::as_str))
                    ));
                }
                out.push_str("</tr>\n");
            }
            out.push_str("  </tbody>\n</table>");
            Ok(out)
        }
        _ => Ok(write_csv(headers, rows, delim)?
            .trim_end_matches('\n')
            .to_owned()),
    }
}

fn apply_csv_edit_op(
    headers: &mut Vec<String>,
    rows: &mut Vec<Vec<String>>,
    op_obj: &Value,
) -> Result<()> {
    let op = str_field(op_obj, &["op", "action"])
        .unwrap_or("")
        .to_ascii_lowercase();
    match op.as_str() {
        "trim" => {
            *headers = headers.iter().map(|h| h.trim().to_owned()).collect();
            for row in rows.iter_mut() {
                for c in row.iter_mut() {
                    *c = c.trim().to_owned();
                }
            }
        }
        "rename_col" | "rename" => {
            let from = str_field(op_obj, &["from", "column"])
                .ok_or_else(|| ToolError::field("from", "missing source column"))?;
            let to = str_field(op_obj, &["to", "name"])
                .ok_or_else(|| ToolError::field("to", "missing new column name"))?;
            if let Some(pos) = headers.iter().position(|h| h == from) {
                headers[pos] = to.to_owned();
            }
        }
        "add_col" => {
            let name = str_field(op_obj, &["name", "column"])
                .ok_or_else(|| ToolError::field("name", "missing column name"))?;
            let val = str_field(op_obj, &["value", "default"]).unwrap_or("");
            headers.push(name.to_owned());
            for row in rows.iter_mut() {
                while row.len() + 1 < headers.len() {
                    row.push(String::new());
                }
                row.push(val.to_owned());
            }
        }
        "drop_col" => {
            let target = str_field(op_obj, &["column", "name"]).unwrap_or("");
            let mut drop_set: HashSet<String> = HashSet::new();
            if !target.is_empty() {
                drop_set.insert(target.to_owned());
            }
            if let Some(arr) = op_obj.get("columns").and_then(Value::as_array) {
                for c in arr.iter().filter_map(Value::as_str) {
                    drop_set.insert(c.to_owned());
                }
            }
            let keep_idx: Vec<usize> = headers
                .iter()
                .enumerate()
                .filter_map(|(i, h)| if drop_set.contains(h) { None } else { Some(i) })
                .collect();
            *headers = keep_idx.iter().map(|&i| headers[i].clone()).collect();
            for row in rows.iter_mut() {
                *row = keep_idx
                    .iter()
                    .map(|&i| row.get(i).cloned().unwrap_or_default())
                    .collect();
            }
        }
        "set_cell" => {
            let r_idx = u64_or(op_obj, "row", 0) as usize;
            let col = str_field(op_obj, &["column", "col"])
                .ok_or_else(|| ToolError::field("column", "missing column"))?;
            let val = str_field(op_obj, &["value"]).unwrap_or("");
            if let Some(ci) = headers.iter().position(|h| h == col) {
                if let Some(row) = rows.get_mut(r_idx) {
                    while row.len() <= ci {
                        row.push(String::new());
                    }
                    row[ci] = val.to_owned();
                }
            }
        }
        "add_row" => {
            if let Some(arr) = op_obj.get("values").and_then(Value::as_array) {
                let r: Vec<String> = arr
                    .iter()
                    .map(|v| v.as_str().map_or_else(|| v.to_string(), ToOwned::to_owned))
                    .collect();
                rows.push(r);
            } else if let Some(obj) = op_obj.get("row").and_then(Value::as_object) {
                let r: Vec<String> = headers
                    .iter()
                    .map(|h| {
                        obj.get(h).map_or_else(String::new, |v| {
                            v.as_str().map_or_else(|| v.to_string(), ToOwned::to_owned)
                        })
                    })
                    .collect();
                rows.push(r);
            }
        }
        "drop_row" => {
            let r_idx = u64_or(op_obj, "row", usize::MAX as u64) as usize;
            if r_idx < rows.len() {
                rows.remove(r_idx);
            }
        }
        "filter" => {
            let col = str_field(op_obj, &["column"])
                .ok_or_else(|| ToolError::field("column", "missing filter column"))?;
            let cmp = str_field(op_obj, &["cmp", "operator", "op_type"])
                .unwrap_or("eq")
                .to_ascii_lowercase();
            let target = str_field(op_obj, &["value"]).unwrap_or("");
            let Some(ci) = headers.iter().position(|h| h == col) else {
                return Err(ToolError::field("column", "column not found"));
            };
            rows.retain(|row| {
                let cell = row.get(ci).map_or("", String::as_str);
                match cmp.as_str() {
                    "eq" | "=" | "==" => cell == target,
                    "neq" | "!=" => cell != target,
                    "contains" => cell
                        .to_ascii_lowercase()
                        .contains(&target.to_ascii_lowercase()),
                    "empty" => cell.trim().is_empty(),
                    "not_empty" => !cell.trim().is_empty(),
                    "gt" | ">" | "lt" | "<" | "gte" | ">=" | "lte" | "<=" => {
                        if let (Ok(a), Ok(b)) =
                            (cell.trim().parse::<f64>(), target.trim().parse::<f64>())
                        {
                            match cmp.as_str() {
                                "gt" | ">" => a > b,
                                "lt" | "<" => a < b,
                                "gte" | ">=" => a >= b,
                                "lte" | "<=" => a <= b,
                                _ => false,
                            }
                        } else {
                            false
                        }
                    }
                    _ => true,
                }
            });
        }
        "sort" => {
            let col = str_field(op_obj, &["column"])
                .ok_or_else(|| ToolError::field("column", "missing sort column"))?;
            let desc = bool_or(op_obj, "descending", false);
            let Some(ci) = headers.iter().position(|h| h == col) else {
                return Err(ToolError::field("column", "column not found"));
            };
            rows.sort_by(|a, b| {
                let sa = a.get(ci).map_or("", String::as_str).trim();
                let sb = b.get(ci).map_or("", String::as_str).trim();
                let ord = match (sa.parse::<f64>(), sb.parse::<f64>()) {
                    (Ok(na), Ok(nb)) => na.partial_cmp(&nb).unwrap_or(std::cmp::Ordering::Equal),
                    _ => sa.cmp(sb),
                };
                if desc {
                    ord.reverse()
                } else {
                    ord
                }
            });
        }
        "dedup" => {
            let cols: Vec<usize> = op_obj
                .get("columns")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .filter_map(|c| headers.iter().position(|h| h == c))
                        .collect()
                })
                .unwrap_or_default();
            let mut seen = HashSet::new();
            rows.retain(|row| {
                let key = if cols.is_empty() {
                    row.join("\u{1f}")
                } else {
                    cols.iter()
                        .map(|&i| row.get(i).map_or("", String::as_str))
                        .collect::<Vec<_>>()
                        .join("\u{1f}")
                };
                seen.insert(key)
            });
        }
        "fill_null" => {
            let fill = str_field(op_obj, &["fill", "value"]).unwrap_or("");
            for row in rows.iter_mut() {
                for c in row.iter_mut() {
                    if c.trim().is_empty() {
                        *c = fill.to_owned();
                    }
                }
            }
        }
        "pivot" => {
            let idx_col = str_field(op_obj, &["index", "row_col"])
                .ok_or_else(|| ToolError::field("index", "missing index column"))?;
            let piv_col = str_field(op_obj, &["column", "col"])
                .ok_or_else(|| ToolError::field("column", "missing pivot column"))?;
            let val_col = str_field(op_obj, &["value", "val_col"]);
            let agg = str_field(op_obj, &["agg", "func"])
                .unwrap_or("sum")
                .to_ascii_lowercase();
            let ii = headers
                .iter()
                .position(|h| h == idx_col)
                .ok_or_else(|| ToolError::field("index", "index column not found"))?;
            let pi = headers
                .iter()
                .position(|h| h == piv_col)
                .ok_or_else(|| ToolError::field("column", "pivot column not found"))?;
            let vi = val_col.and_then(|vc| headers.iter().position(|h| h == vc));

            let mut col_keys = BTreeSet::new();
            let mut groups: BTreeMap<String, BTreeMap<String, Vec<f64>>> = BTreeMap::new();
            for row in rows.iter() {
                let rk = row.get(ii).cloned().unwrap_or_default();
                let pk = row.get(pi).cloned().unwrap_or_default();
                let v = vi
                    .and_then(|idx| row.get(idx))
                    .and_then(|s| s.trim().parse::<f64>().ok())
                    .unwrap_or(1.0);
                col_keys.insert(pk.clone());
                groups.entry(rk).or_default().entry(pk).or_default().push(v);
            }
            let mut new_h = vec![idx_col.to_owned()];
            new_h.extend(col_keys.iter().cloned());
            let mut new_rows = Vec::new();
            for (rk, map) in groups {
                let mut row = vec![rk];
                for ck in &col_keys {
                    let cell = match map.get(ck) {
                        None => "0".to_owned(),
                        Some(vals) => {
                            let res = match agg.as_str() {
                                "count" => vals.len() as f64,
                                "avg" | "mean" => vals.iter().sum::<f64>() / vals.len() as f64,
                                "min" => vals.iter().copied().fold(f64::INFINITY, f64::min),
                                "max" => vals.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                                _ => vals.iter().sum::<f64>(),
                            };
                            if (res.fract()).abs() < 1e-9 {
                                format!("{}", res.round() as i64)
                            } else {
                                format!("{res:.4}")
                            }
                        }
                    };
                    row.push(cell);
                }
                new_rows.push(row);
            }
            *headers = new_h;
            *rows = new_rows;
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn run_csv_tool(slug: &str, input: &Value) -> Result<Value> {
    match slug {
        "csv-viewer" => {
            let (mut h, mut r) = parse_csv(input)?;
            if let Some(q) = str_field(input, &["search", "query"]).filter(|s| !s.is_empty()) {
                let ql = q.to_ascii_lowercase();
                r.retain(|row| row.iter().any(|c| c.to_ascii_lowercase().contains(&ql)));
            }
            if let Some(sort_col) = str_field(input, &["sort_by"]) {
                let desc = bool_or(input, "descending", false);
                apply_csv_edit_op(
                    &mut h,
                    &mut r,
                    &json!({"op": "sort", "column": sort_col, "descending": desc}),
                )?;
            }
            Ok(json!({"headers": h, "rows": r, "count": r.len()}))
        }
        "csv-editor" => {
            let (mut h, mut r) = parse_csv(input)?;
            if let Some(ops) = input.get("ops").and_then(Value::as_array) {
                for op_obj in ops {
                    apply_csv_edit_op(&mut h, &mut r, op_obj)?;
                }
            } else if input.get("op").is_some() || input.get("action").is_some() {
                apply_csv_edit_op(&mut h, &mut r, input)?;
            }
            let delim = csv_delim(input);
            let csv_text = write_csv(&h, &r, delim)?;
            Ok(json!({
                "headers": h,
                "rows": r,
                "count": r.len(),
                "text": csv_text,
                "json": rows_to_json_typed(&h, &r, false)
            }))
        }
        "csv-to-json" => {
            let (h, r) = parse_csv(input)?;
            let nested = bool_or(input, "nested", false);
            Ok(json!({"json": rows_to_json_typed(&h, &r, nested)}))
        }
        "csv-to-tsv" | "tsv-to-csv" | "csv-delimiter-converter" | "format-csv" => {
            let raw = raw_csv_text(input)?;
            let in_delim = if slug == "tsv-to-csv" {
                b'\t'
            } else if slug == "csv-delimiter-converter" {
                str_field(
                    input,
                    &["from_delimiter", "in_delimiter", "input_delimiter"],
                )
                .map_or_else(|| detect_delim(&raw), parse_delim_str)
            } else {
                str_field(input, &["from_delimiter"]).map_or(b',', parse_delim_str)
            };
            let (h, r) = parse_csv_with_delim(input, in_delim)?;
            let out_delim = if slug == "csv-to-tsv" {
                b'\t'
            } else if slug == "csv-delimiter-converter" {
                str_field(
                    input,
                    &[
                        "to_delimiter",
                        "out_delimiter",
                        "output_delimiter",
                        "target_delimiter",
                        "delimiter",
                        "sep",
                    ],
                )
                .map_or(b';', parse_delim_str)
            } else {
                str_field(input, &["delimiter", "sep"]).map_or(b',', parse_delim_str)
            };
            let mode = if slug == "format-csv" {
                str_field(input, &["mode", "format"])
                    .unwrap_or("csv")
                    .to_ascii_lowercase()
            } else {
                "csv".to_owned()
            };
            let mut out = format_csv_table(&h, &r, &mode, out_delim)?;
            if bool_or(input, "bom", false) {
                out = format!("\u{feff}{out}");
            }
            Ok(json!({"text": out}))
        }
        "csv-to-sql" => {
            let (h, r) = parse_csv(input)?;
            let dialect = str_field(input, &["dialect"])
                .unwrap_or("mysql")
                .to_ascii_lowercase();
            let quote_id = |s: &str| match dialect.as_str() {
                "postgresql" | "postgres" | "ansi" | "sqlite" => {
                    format!("\"{}\"", s.replace('"', "\"\""))
                }
                "sqlserver" | "tsql" => format!("[{}]", s.replace(']', "]]")),
                _ => format!("`{}`", s.replace('`', "``")),
            };
            let table_id = quote_id(str_field(input, &["table"]).unwrap_or("du_lieu"));
            let mut types = Vec::new();
            for i in 0..h.len() {
                let vals: Vec<&str> = r
                    .iter()
                    .map(|row| row.get(i).map_or("", String::as_str).trim())
                    .filter(|v| !v.is_empty())
                    .collect();
                let all_bool = !vals.is_empty()
                    && vals
                        .iter()
                        .all(|v| v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("false"));
                let all_int = !vals.is_empty() && vals.iter().all(|v| v.parse::<i64>().is_ok());
                let all_num = !vals.is_empty() && vals.iter().all(|v| v.parse::<f64>().is_ok());
                let all_date = !vals.is_empty()
                    && vals
                        .iter()
                        .all(|v| chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").is_ok());
                types.push(if all_bool {
                    if matches!(dialect.as_str(), "sqlserver" | "tsql") {
                        "BIT"
                    } else {
                        "BOOLEAN"
                    }
                } else if all_int {
                    "BIGINT"
                } else if all_num {
                    "DOUBLE"
                } else if all_date {
                    "DATE"
                } else if matches!(dialect.as_str(), "postgresql" | "postgres" | "sqlite") {
                    "TEXT"
                } else {
                    "VARCHAR(50)"
                });
            }
            let cols = h.iter().map(|c| quote_id(c)).collect::<Vec<_>>().join(", ");
            let defs = h
                .iter()
                .zip(types.iter())
                .map(|(c, t)| format!("  {} {t}", quote_id(c)))
                .collect::<Vec<_>>()
                .join(",\n");
            let mut sql = format!("CREATE TABLE {table_id} (\n{defs}\n);\n\n");
            let batch_size = u64_or(input, "batch_size", r.len().max(1) as u64).max(1) as usize;
            for chunk in r.chunks(batch_size) {
                sql.push_str(&format!("INSERT INTO {table_id} ({cols}) VALUES\n"));
                for (ri, row) in chunk.iter().enumerate() {
                    let vals = (0..h.len())
                        .map(|i| {
                            let v = row.get(i).map_or("", String::as_str);
                            let t = types[i];
                            if t == "BOOLEAN" || t == "BIT" {
                                if v.trim().is_empty() {
                                    "NULL".to_owned()
                                } else if v.eq_ignore_ascii_case("true") {
                                    if t == "BIT" { "1" } else { "TRUE" }.to_owned()
                                } else {
                                    if t == "BIT" { "0" } else { "FALSE" }.to_owned()
                                }
                            } else if t == "BIGINT" || t == "DOUBLE" {
                                if v.trim().is_empty() {
                                    "NULL".to_owned()
                                } else {
                                    v.trim().to_owned()
                                }
                            } else {
                                format!("'{}'", v.replace('\'', "''"))
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    sql.push_str(&format!("  ({vals})"));
                    if ri + 1 < chunk.len() {
                        sql.push(',');
                    } else {
                        sql.push(';');
                    }
                    sql.push('\n');
                }
            }
            Ok(json!({"sql": sql}))
        }
        "clean-csv" => {
            let (mut h, r) = parse_csv(input)?;
            let collapse_spaces = bool_or(input, "collapse_spaces", false);
            let drop_empty_rows = bool_or(input, "drop_empty_rows", false);
            let drop_empty_cols = bool_or(input, "drop_empty_cols", false);
            let normalize_headers = bool_or(input, "normalize_headers", false);

            let clean_cell = |s: &str| -> String {
                let stripped: String = s
                    .replace(
                        ['\u{feff}', '\u{200b}', '\u{200c}', '\u{200d}', '\u{00ad}'],
                        "",
                    )
                    .replace('\u{00a0}', " ")
                    .chars()
                    .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
                    .collect();
                let t = stripped.trim();
                if collapse_spaces {
                    t.split_whitespace().collect::<Vec<_>>().join(" ")
                } else {
                    t.to_owned()
                }
            };

            if normalize_headers {
                h = h
                    .into_iter()
                    .map(|col| {
                        fold(&clean_cell(&col))
                            .to_lowercase()
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join("_")
                    })
                    .collect();
            } else {
                h = h.into_iter().map(|col| clean_cell(&col)).collect();
            }

            let mut rows: Vec<Vec<String>> = r
                .into_iter()
                .map(|row| row.into_iter().map(|c| clean_cell(&c)).collect::<Vec<_>>())
                .filter(|row| !drop_empty_rows || row.iter().any(|c| !c.is_empty()))
                .collect();

            if drop_empty_cols && !rows.is_empty() {
                let keep: Vec<usize> = (0..h.len())
                    .filter(|&i| {
                        rows.iter()
                            .any(|row| row.get(i).is_some_and(|c| !c.is_empty()))
                    })
                    .collect();
                h = keep.iter().map(|&i| h[i].clone()).collect();
                rows = rows
                    .into_iter()
                    .map(|row| {
                        keep.iter()
                            .map(|&i| row.get(i).cloned().unwrap_or_default())
                            .collect()
                    })
                    .collect();
            }

            Ok(
                json!({"text": write_csv(&h, &rows, csv_delim(input))?, "rows": rows.len(), "columns": h.len()}),
            )
        }
        "deduplicate-csv-rows" => {
            let (h, r) = parse_csv(input)?;
            let orig_len = r.len();
            let case_sensitive = bool_or(input, "case_sensitive", true);
            let trim_cells = bool_or(input, "trim", false);
            let only_duplicates = bool_or(input, "only_duplicates", false);
            let cols: Vec<usize> = input
                .get("columns")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .filter_map(|c| h.iter().position(|x| x == c))
                        .collect()
                })
                .unwrap_or_default();

            let row_key = |row: &[String]| -> String {
                let vals: Vec<String> = if cols.is_empty() {
                    row.to_vec()
                } else {
                    cols.iter()
                        .map(|&i| row.get(i).cloned().unwrap_or_default())
                        .collect()
                };
                vals.into_iter()
                    .map(|v| {
                        let s = if trim_cells { v.trim().to_owned() } else { v };
                        if case_sensitive {
                            s
                        } else {
                            s.to_lowercase()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\u{1f}")
            };

            let mut counts: HashSet<String> = HashSet::new();
            let mut rows = Vec::new();
            let mut dups = Vec::new();
            for row in r {
                let k = row_key(&row);
                if counts.insert(k) {
                    rows.push(row);
                } else {
                    dups.push(row);
                }
            }
            let out_rows = if only_duplicates { dups } else { rows };
            Ok(json!({
                "text": write_csv(&h, &out_rows, csv_delim(input))?,
                "removed": orig_len.saturating_sub(out_rows.len()),
                "remaining": out_rows.len()
            }))
        }
        "merge-csv-columns" => {
            let (h, mut r) = parse_csv(input)?;
            let cols: Vec<String> = input
                .get("columns")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let target = str_field(input, &["target", "name"]).unwrap_or("merged");
            let sep = str_field(input, &["separator"]).unwrap_or(" ");
            let skip_empty = bool_or(input, "skip_empty", false);
            let drop_originals = bool_or(input, "drop_originals", false);

            let idx: Vec<usize> = cols
                .iter()
                .filter_map(|c| h.iter().position(|x| x == c))
                .collect();
            if idx.is_empty() {
                return Ok(json!({"text": write_csv(&h, &r, csv_delim(input))?}));
            }
            for row in &mut r {
                let parts: Vec<String> = idx
                    .iter()
                    .map(|i| row.get(*i).cloned().unwrap_or_default())
                    .filter(|s| !skip_empty || !s.trim().is_empty())
                    .collect();
                row.push(parts.join(sep));
            }
            let mut nh = h.clone();
            nh.push(target.to_owned());
            if drop_originals {
                let drop_set: HashSet<usize> = idx.into_iter().collect();
                let keep_idx: Vec<usize> =
                    (0..nh.len()).filter(|i| !drop_set.contains(i)).collect();
                nh = keep_idx.iter().map(|&i| nh[i].clone()).collect();
                for row in &mut r {
                    *row = keep_idx
                        .iter()
                        .map(|&i| row.get(i).cloned().unwrap_or_default())
                        .collect();
                }
            }
            Ok(json!({"text": write_csv(&nh, &r, csv_delim(input))?}))
        }
        "split-csv-column" => {
            let (h, r) = parse_csv(input)?;
            let col = str_field(input, &["column"])
                .ok_or_else(|| ToolError::field("column", "missing column"))?;
            let sep = str_field(input, &["separator"]).unwrap_or(",");
            let use_regex = bool_or(input, "regex", false);
            let max_parts = u64_or(input, "max_parts", 0) as usize;
            let keep = bool_or(input, "keep_original", false);
            let custom_names: Vec<String> = input
                .get("names")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let Some(ci) = h.iter().position(|x| x == col) else {
                return Err(ToolError::field("column", "column not found"));
            };
            let re_sep =
                if use_regex {
                    Some(regex::Regex::new(sep).map_err(|e| {
                        ToolError::field("separator", format!("invalid regex: {e}"))
                    })?)
                } else {
                    None
                };
            let split_cell = |val: &str| -> Vec<String> {
                let mut parts: Vec<String> = if let Some(re) = &re_sep {
                    if max_parts > 0 {
                        re.splitn(val, max_parts).map(ToOwned::to_owned).collect()
                    } else {
                        re.split(val).map(ToOwned::to_owned).collect()
                    }
                } else if max_parts > 0 {
                    val.splitn(max_parts, sep).map(ToOwned::to_owned).collect()
                } else {
                    val.split(sep).map(ToOwned::to_owned).collect()
                };
                if max_parts > 0 && parts.len() > max_parts {
                    parts.truncate(max_parts);
                }
                parts
            };
            let max = r
                .iter()
                .map(|row| row.get(ci).map_or(1, |v| split_cell(v).len()))
                .max()
                .unwrap_or(1)
                .max(custom_names.len());
            let names: Vec<String> = (0..max)
                .map(|part| {
                    custom_names
                        .get(part)
                        .cloned()
                        .unwrap_or_else(|| format!("{col}_{}", part + 1))
                })
                .collect();
            let mut out_h = Vec::new();
            for (i, c) in h.iter().enumerate() {
                if i == ci && !keep {
                    out_h.extend(names.clone());
                } else {
                    out_h.push(c.clone());
                }
            }
            if keep {
                out_h.extend(names.clone());
            }
            let mut new_rows = Vec::new();
            for row in r {
                let val = row.get(ci).cloned().unwrap_or_default();
                let mut parts = split_cell(&val);
                while parts.len() < max {
                    parts.push(String::new());
                }
                let mut out = Vec::new();
                for (i, c) in row.into_iter().enumerate() {
                    if i == ci && !keep {
                        out.extend(parts.clone());
                    } else {
                        out.push(c);
                    }
                }
                if keep {
                    out.extend(parts);
                }
                new_rows.push(out);
            }
            Ok(json!({"text": write_csv(&out_h, &new_rows, csv_delim(input))?}))
        }
        "handle-empty-csv-cells" => {
            let (h, mut r) = parse_csv(input)?;
            let fill = str_field(input, &["fill", "value"]).unwrap_or("");
            let drop_rows = bool_or(input, "drop_rows", false);
            let treat_na = bool_or(input, "treat_na_tokens", false);
            let method = str_field(input, &["method", "strategy"])
                .unwrap_or(if drop_rows { "drop" } else { "fill" })
                .to_ascii_lowercase();
            let target_cols: HashSet<usize> = input
                .get("columns")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .filter_map(|c| h.iter().position(|x| x == c))
                        .collect()
                })
                .unwrap_or_default();
            let col_selected = |i: usize| target_cols.is_empty() || target_cols.contains(&i);

            if method == "drop" || drop_rows {
                r.retain(|row| {
                    !row.iter()
                        .enumerate()
                        .any(|(i, c)| col_selected(i) && is_na_token(c, treat_na))
                });
            } else {
                // Compute per-column fill value for mean / median / mode
                let mut col_fill: Vec<String> = vec![fill.to_owned(); h.len()];
                for (i, fill_slot) in col_fill.iter_mut().enumerate() {
                    if !col_selected(i) {
                        continue;
                    }
                    let non_empty: Vec<&str> = r
                        .iter()
                        .filter_map(|row| row.get(i).map(String::as_str))
                        .filter(|c| !is_na_token(c, treat_na))
                        .collect();
                    match method.as_str() {
                        "mean" => {
                            let nums: Vec<f64> = non_empty
                                .iter()
                                .filter_map(|s| s.trim().parse().ok())
                                .collect();
                            if !nums.is_empty() {
                                let m = nums.iter().sum::<f64>() / nums.len() as f64;
                                *fill_slot = format!("{m:.4}")
                                    .trim_end_matches('0')
                                    .trim_end_matches('.')
                                    .to_owned();
                            }
                        }
                        "median" => {
                            let mut nums: Vec<f64> = non_empty
                                .iter()
                                .filter_map(|s| s.trim().parse().ok())
                                .collect();
                            if !nums.is_empty() {
                                nums.sort_by(|a, b| {
                                    a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
                                });
                                let m = if nums.len() % 2 == 1 {
                                    nums[nums.len() / 2]
                                } else {
                                    (nums[nums.len() / 2 - 1] + nums[nums.len() / 2]) / 2.0
                                };
                                *fill_slot = format!("{m}");
                            }
                        }
                        "mode" => {
                            let mut freq: BTreeMap<&str, usize> = BTreeMap::new();
                            for s in non_empty {
                                *freq.entry(s.trim()).or_default() += 1;
                            }
                            if let Some((best, _)) = freq.into_iter().max_by_key(|(_, c)| *c) {
                                *fill_slot = best.to_owned();
                            }
                        }
                        _ => {}
                    }
                }
                if method == "ffill" {
                    let mut last = vec![String::new(); h.len()];
                    for row in &mut r {
                        for (i, c) in row.iter_mut().enumerate() {
                            if is_na_token(c, treat_na) && col_selected(i) {
                                if let Some(prev) = last.get(i) {
                                    *c = prev.clone();
                                }
                            } else if let Some(slot) = last.get_mut(i) {
                                *slot = c.clone();
                            }
                        }
                    }
                } else {
                    for row in &mut r {
                        for (i, c) in row.iter_mut().enumerate() {
                            if col_selected(i) && is_na_token(c, treat_na) {
                                *c = col_fill.get(i).cloned().unwrap_or_else(|| fill.to_owned());
                            }
                        }
                    }
                }
            }
            Ok(json!({"text": write_csv(&h, &r, csv_delim(input))?, "rows": r.len()}))
        }
        "analyze-csv" => {
            let (h, r) = parse_csv(input)?;
            let treat_na = bool_or(input, "treat_na_tokens", true);
            let mut cols = Vec::new();
            for (i, name) in h.iter().enumerate() {
                let vals: Vec<String> = r
                    .iter()
                    .map(|row| row.get(i).cloned().unwrap_or_default())
                    .collect();
                let empty = vals.iter().filter(|v| v.trim().is_empty()).count();
                let unique = vals.iter().collect::<BTreeSet<_>>().len();
                let col_type = infer_col_type(&vals, treat_na);
                let mut nums: Vec<f64> = vals
                    .iter()
                    .filter(|v| !is_na_token(v, treat_na))
                    .filter_map(|v| v.trim().replace(',', ".").parse::<f64>().ok())
                    .filter(|v| v.is_finite())
                    .collect();
                let numeric_stats = if !nums.is_empty() && matches!(col_type, "integer" | "number")
                {
                    nums.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let mean = nums.iter().sum::<f64>() / nums.len() as f64;
                    let median = if nums.len() % 2 == 1 {
                        nums[nums.len() / 2]
                    } else {
                        (nums[nums.len() / 2 - 1] + nums[nums.len() / 2]) / 2.0
                    };
                    Some(json!({
                        "min": nums[0],
                        "max": nums[nums.len() - 1],
                        "mean": mean,
                        "median": median
                    }))
                } else {
                    None
                };
                let mut freq: BTreeMap<&str, usize> = BTreeMap::new();
                for v in &vals {
                    if !v.trim().is_empty() {
                        *freq.entry(v.trim()).or_default() += 1;
                    }
                }
                let mut top: Vec<_> = freq.into_iter().collect();
                top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
                let top_values: Vec<Value> = top
                    .into_iter()
                    .take(5)
                    .map(|(v, c)| json!({"value": v, "count": c}))
                    .collect();

                cols.push(json!({
                    "name": name,
                    "type": col_type,
                    "empty": empty,
                    "unique": unique,
                    "sample": vals.iter().take(3).cloned().collect::<Vec<_>>(),
                    "stats": numeric_stats,
                    "top_values": top_values
                }));
            }
            let empty_cells: usize = cols
                .iter()
                .filter_map(|c| c.get("empty").and_then(Value::as_u64))
                .map(|n| n as usize)
                .sum();
            let mut seen = HashSet::new();
            let duplicate_rows = r
                .iter()
                .filter(|row| !seen.insert(row.join("\u{1f}")))
                .count();
            Ok(json!({
                "rows": r.len(),
                "columns": cols,
                "empty_cells": empty_cells,
                "duplicate_rows": duplicate_rows
            }))
        }
        _ => {
            // validate-csv: return valid:false cleanly even on malformed quotes/records!
            let raw_orig = str_field(input, &["csv", "text", "content", "input", "value"])
                .ok_or_else(|| ToolError::field("csv", "missing CSV data"))?;
            let has_bom = raw_orig.starts_with('\u{feff}');
            let parsed = parse_csv(input);
            let (h, r) = match parsed {
                Ok(pair) => pair,
                Err(e) => {
                    return Ok(json!({
                        "valid": false,
                        "rows": 0,
                        "columns": 0,
                        "errors": [e.message],
                        "error_count": 1,
                        "warnings": Vec::<String>::new(),
                        "warning_count": 0
                    }));
                }
            };
            let mut errors = Vec::new();
            let mut warnings = Vec::new();
            if has_bom {
                warnings.push("File starts with a UTF-8 BOM".to_owned());
            }
            let mut seen = HashSet::new();
            for (idx, name) in h.iter().enumerate() {
                if name.trim().is_empty() {
                    warnings.push(format!("Column {} has an empty header name", idx + 1));
                } else if name != name.trim() {
                    warnings.push(format!("Header `{name}` has leading/trailing whitespace"));
                }
                if !seen.insert(name.clone()) {
                    errors.push(format!("duplicate header: {name}"));
                }
            }
            let mut total_error_count = errors.len();
            for (i, row) in r.iter().enumerate() {
                if row.len() != h.len() {
                    total_error_count += 1;
                    if errors.len() < 100 {
                        errors.push(format!(
                            "row {} has {} columns, expected {}",
                            i + 2,
                            row.len(),
                            h.len()
                        ));
                    }
                }
            }
            Ok(json!({
                "valid": total_error_count == 0,
                "rows": r.len(),
                "columns": h.len(),
                "errors": errors,
                "error_count": total_error_count,
                "warnings": warnings,
                "warning_count": warnings.len()
            }))
        }
    }
}
