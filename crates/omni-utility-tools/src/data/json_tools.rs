//! JSON formatting, minification, escaping, sorting, flattening, YAML, Schema, Diff, and Studio.

use crate::common::*;
use omni_utility_core::{ErrorCode, Result, ToolError};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub(super) fn json_text(input: &Value) -> Result<String> {
    str_field(input, &["json", "text", "content", "input", "value"])
        .map(ToOwned::to_owned)
        .ok_or_else(|| ToolError::field("json", "missing JSON input"))
}

pub(super) fn parse_json_str(raw: &str) -> Result<Value> {
    serde_json::from_str(raw).map_err(|e| ToolError::field("json", format!("invalid JSON: {e}")))
}

pub(super) fn parse_json(input: &Value) -> Result<Value> {
    for k in ["json", "data", "text", "content", "input", "value"] {
        if let Some(v) = input.get(k) {
            if v.is_null() {
                continue;
            }
            if let Some(s) = v.as_str() {
                return parse_json_str(s);
            }
            if matches!(k, "json" | "data") {
                return Ok(v.clone());
            }
        }
    }
    Err(ToolError::field("json", "missing JSON input"))
}

pub(super) fn sort_keys(v: &Value, desc: bool, recursive: bool, sort_arrays: bool) -> Value {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<String> = m.keys().cloned().collect();
            keys.sort();
            if desc {
                keys.reverse();
            }
            let mut out = Map::new();
            for k in keys {
                let child = m.get(&k).unwrap_or(&Value::Null);
                out.insert(
                    k,
                    if recursive {
                        sort_keys(child, desc, recursive, sort_arrays)
                    } else {
                        child.clone()
                    },
                );
            }
            Value::Object(out)
        }
        Value::Array(a) => {
            let mut mapped: Vec<Value> = if recursive {
                a.iter()
                    .map(|x| sort_keys(x, desc, recursive, sort_arrays))
                    .collect()
            } else {
                a.clone()
            };
            if sort_arrays {
                mapped.sort_by_key(|x| x.to_string());
                if desc {
                    mapped.reverse();
                }
            }
            Value::Array(mapped)
        }
        other => other.clone(),
    }
}

pub(super) fn flatten_json(
    v: &Value,
    prefix: &str,
    delim: &str,
    bracket_arrays: bool,
    depth: usize,
    max_depth: usize,
    out: &mut Map<String, Value>,
) {
    if depth >= max_depth && !prefix.is_empty() {
        out.insert(prefix.to_owned(), v.clone());
        return;
    }
    match v {
        Value::Object(m) if m.is_empty() && !prefix.is_empty() => {
            out.insert(prefix.to_owned(), Value::Object(Map::new()));
        }
        Value::Array(a) if a.is_empty() && !prefix.is_empty() => {
            out.insert(prefix.to_owned(), Value::Array(Vec::new()));
        }
        Value::Object(m) => {
            for (k, val) in m {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}{delim}{k}")
                };
                flatten_json(val, &key, delim, bracket_arrays, depth + 1, max_depth, out);
            }
        }
        Value::Array(a) => {
            for (i, val) in a.iter().enumerate() {
                let key = if bracket_arrays {
                    if prefix.is_empty() {
                        format!("[{i}]")
                    } else {
                        format!("{prefix}[{i}]")
                    }
                } else if prefix.is_empty() {
                    i.to_string()
                } else {
                    format!("{prefix}{delim}{i}")
                };
                flatten_json(val, &key, delim, bracket_arrays, depth + 1, max_depth, out);
            }
        }
        other => {
            out.insert(prefix.to_owned(), other.clone());
        }
    }
}

#[derive(Debug, Clone)]
enum PathPart {
    Key(String),
    Index(usize),
}

fn parse_unflatten_path(path: &str, delim: &str) -> Vec<PathPart> {
    let mut parts = Vec::new();
    for seg in path.split(delim) {
        if let Some(b_start) = seg.find('[') {
            let head = &seg[..b_start];
            if !head.is_empty() {
                parts.push(PathPart::Key(head.to_owned()));
            }
            let mut rest = &seg[b_start..];
            while let Some(after_open) = rest.strip_prefix('[') {
                if let Some((idx_s, after_close)) = after_open.split_once(']') {
                    if let Ok(idx) = idx_s.parse::<usize>() {
                        if idx <= 10_000 {
                            parts.push(PathPart::Index(idx));
                        } else {
                            parts.push(PathPart::Key(idx_s.to_owned()));
                        }
                    } else {
                        parts.push(PathPart::Key(idx_s.to_owned()));
                    }
                    rest = after_close;
                } else {
                    parts.push(PathPart::Key(rest.to_owned()));
                    break;
                }
            }
        } else {
            parts.push(PathPart::Key(seg.to_owned()));
        }
    }
    parts
}

fn normalize_numeric(v: Value) -> Value {
    match v {
        Value::Object(m) => {
            let all_numeric = !m.is_empty() && m.keys().all(|k| k.parse::<usize>().is_ok());
            if all_numeric {
                let max = m
                    .keys()
                    .filter_map(|k| k.parse::<usize>().ok())
                    .max()
                    .unwrap_or(0);
                if max <= 10_000 {
                    let mut items: Vec<(usize, Value)> = m
                        .into_iter()
                        .filter_map(|(k, v)| {
                            k.parse::<usize>().ok().map(|i| (i, normalize_numeric(v)))
                        })
                        .collect();
                    items.sort_by_key(|(i, _)| *i);
                    let mut arr = vec![Value::Null; max + 1];
                    for (i, v) in items {
                        arr[i] = v;
                    }
                    return Value::Array(arr);
                }
            }
            Value::Object(
                m.into_iter()
                    .map(|(k, v)| (k, normalize_numeric(v)))
                    .collect(),
            )
        }
        Value::Array(a) => Value::Array(a.into_iter().map(normalize_numeric).collect()),
        other => other,
    }
}

fn insert_unflatten_path(cur: &mut Value, parts: &[PathPart], val: &Value) {
    let Some((part, rest)) = parts.split_first() else {
        return;
    };
    let next_is_index = matches!(rest.first(), Some(PathPart::Index(_)));
    match part {
        PathPart::Key(k) => {
            if !cur.is_object() {
                *cur = Value::Object(Map::new());
            }
            if let Value::Object(obj) = cur {
                if rest.is_empty() {
                    obj.insert(k.clone(), val.clone());
                } else {
                    let child = obj.entry(k.clone()).or_insert_with(|| {
                        if next_is_index {
                            Value::Array(Vec::new())
                        } else {
                            Value::Object(Map::new())
                        }
                    });
                    insert_unflatten_path(child, rest, val);
                }
            }
        }
        PathPart::Index(idx) => {
            if !cur.is_array() {
                *cur = Value::Array(Vec::new());
            }
            if let Value::Array(arr) = cur {
                while arr.len() <= *idx {
                    arr.push(Value::Null);
                }
                if rest.is_empty() {
                    arr[*idx] = val.clone();
                } else {
                    if arr[*idx].is_null() {
                        arr[*idx] = if next_is_index {
                            Value::Array(Vec::new())
                        } else {
                            Value::Object(Map::new())
                        };
                    }
                    insert_unflatten_path(&mut arr[*idx], rest, val);
                }
            }
        }
    }
}

pub(super) fn unflatten_json(
    m: &Map<String, Value>,
    delim: &str,
    numeric_as_array: bool,
) -> Result<Value> {
    const MAX_DEPTH: usize = 64;
    let mut root = Value::Object(Map::new());
    for (path, val) in m {
        let parts = parse_unflatten_path(path, delim);
        if parts.len() > MAX_DEPTH {
            return Err(ToolError::field(
                "json",
                format!("key nesting depth exceeds limit {MAX_DEPTH}"),
            ));
        }
        insert_unflatten_path(&mut root, &parts, val);
    }
    Ok(if numeric_as_array {
        normalize_numeric(root)
    } else {
        root
    })
}

fn json_to_yaml_pretty(v: &Value) -> Result<String> {
    let y = serde_yaml::to_string(v)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    let lines: Vec<&str> = y.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut indent_next = false;
    for line in lines {
        if line.starts_with("- ") && out.last().is_some_and(|l| l.ends_with(':')) {
            indent_next = true;
        }
        if indent_next && (line.starts_with("- ") || line.starts_with("  ")) {
            out.push(format!("  {line}"));
        } else {
            if indent_next {
                indent_next = false;
            }
            out.push(line.to_owned());
        }
    }
    Ok(format!("{}\n", out.join("\n").trim_end()))
}

pub(super) fn yaml_json_convert(input: &Value) -> Result<Value> {
    let raw = json_text(input)?;
    let to = str_field(input, &["to", "target", "mode"]).map(str::to_ascii_lowercase);
    let force_json = matches!(to.as_deref(), Some("json"));
    let force_yaml = matches!(to.as_deref(), Some("yaml" | "yml"));

    if force_yaml || (!force_json && serde_json::from_str::<Value>(&raw).is_ok()) {
        let v: Value = parse_json_str(&raw)?;
        return Ok(json!({"yaml": json_to_yaml_pretty(&v)?}));
    }

    // Parse YAML (including multi-document `---` streams!)
    let mut docs = Vec::new();
    for doc in serde_yaml::Deserializer::from_str(&raw) {
        let y = <serde_yaml::Value as serde::Deserialize>::deserialize(doc)
            .map_err(|e| ToolError::field("yaml", e.to_string()))?;
        let v = serde_json::to_value(y).map_err(|e| ToolError::field("json", e.to_string()))?;
        docs.push(v);
    }
    if docs.len() > 1 {
        Ok(json!({"json": Value::Array(docs.clone()), "documents": docs.len()}))
    } else {
        Ok(json!({"json": docs.into_iter().next().unwrap_or(Value::Null), "documents": 1}))
    }
}

// ---------------------------------------------------------------------------
// JSON Schema validate (`jsonschema = "0.66"`) & rich schema generator
// ---------------------------------------------------------------------------

fn detect_string_format(s: &str) -> Option<&'static str> {
    if uuid::Uuid::parse_str(s).is_ok() {
        Some("uuid")
    } else if chrono::DateTime::parse_from_rfc3339(s).is_ok() {
        Some("date-time")
    } else if chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() {
        Some("date")
    } else if s.contains('@')
        && s.split_once('@')
            .is_some_and(|(u, d)| !u.is_empty() && d.contains('.') && !s.contains(' '))
    {
        Some("email")
    } else if (s.starts_with("http://") || s.starts_with("https://")) && url::Url::parse(s).is_ok()
    {
        Some("uri")
    } else if s.parse::<std::net::Ipv4Addr>().is_ok() {
        Some("ipv4")
    } else if s.parse::<std::net::Ipv6Addr>().is_ok() {
        Some("ipv6")
    } else {
        None
    }
}

fn merge_schemas(schemas: Vec<Value>) -> Value {
    if schemas.is_empty() {
        return json!({});
    }
    if schemas.len() == 1 {
        return schemas.into_iter().next().unwrap_or_else(|| json!({}));
    }
    let all_objects = schemas
        .iter()
        .all(|s| s.get("type").and_then(Value::as_str) == Some("object"));
    if all_objects {
        let total = schemas.len();
        let mut prop_lists: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        let mut req_counts: BTreeMap<String, usize> = BTreeMap::new();
        for s in &schemas {
            if let Some(props) = s.get("properties").and_then(Value::as_object) {
                for (k, sub) in props {
                    prop_lists.entry(k.clone()).or_default().push(sub.clone());
                }
            }
            if let Some(reqs) = s.get("required").and_then(Value::as_array) {
                for r in reqs.iter().filter_map(Value::as_str) {
                    *req_counts.entry(r.to_owned()).or_default() += 1;
                }
            }
        }
        let mut merged_props = Map::new();
        for (k, list) in prop_lists {
            merged_props.insert(k, merge_schemas(list));
        }
        let required: Vec<String> = req_counts
            .into_iter()
            .filter_map(|(k, c)| if c == total { Some(k) } else { None })
            .collect();
        return json!({
            "type": "object",
            "properties": merged_props,
            "required": required
        });
    }
    // Deduplicate scalar/mixed schemas
    let mut uniq = Vec::new();
    for s in schemas {
        if !uniq.contains(&s) {
            uniq.push(s);
        }
    }
    if uniq.len() == 1 {
        return uniq.into_iter().next().unwrap_or_else(|| json!({}));
    }
    // Collapse integer + number -> number
    let types: Option<Vec<&str>> = uniq
        .iter()
        .map(|s| s.get("type").and_then(Value::as_str))
        .collect();
    if let Some(ts) = types {
        let mut tset: BTreeSet<&str> = ts.into_iter().collect();
        if tset.contains("integer") && tset.contains("number") {
            tset.remove("integer");
        }
        if tset.len() == 1 {
            return json!({"type": tset.into_iter().next().unwrap_or("string")});
        }
        let t_arr: Vec<&str> = tset.into_iter().collect();
        return json!({"type": t_arr});
    }
    json!({"anyOf": uniq})
}

fn infer_schema_rich(v: &Value, is_root: bool) -> Value {
    let mut obj = match v {
        Value::Object(m) => {
            let mut props = Map::new();
            let mut req = Vec::new();
            for (k, val) in m {
                props.insert(k.clone(), infer_schema_rich(val, false));
                req.push(k.clone());
            }
            json!({
                "type": "object",
                "properties": props,
                "required": req
            })
        }
        Value::Array(a) => {
            let item_schemas: Vec<Value> = a.iter().map(|x| infer_schema_rich(x, false)).collect();
            let items = merge_schemas(item_schemas);
            json!({"type": "array", "items": items})
        }
        Value::String(s) => {
            let mut m = Map::new();
            m.insert("type".to_owned(), json!("string"));
            if let Some(fmt) = detect_string_format(s) {
                m.insert("format".to_owned(), json!(fmt));
            }
            Value::Object(m)
        }
        Value::Null => json!({"type": "null"}),
        Value::Bool(_) => json!({"type": "boolean"}),
        Value::Number(n) if n.is_i64() || n.is_u64() => json!({"type": "integer"}),
        Value::Number(_) => json!({"type": "number"}),
    };
    if is_root {
        if let Some(m) = obj.as_object_mut() {
            m.insert(
                "$schema".to_owned(),
                json!("https://json-schema.org/draft/2020-12/schema"),
            );
        }
    }
    obj
}

pub(super) fn json_schema_tool(input: &Value) -> Result<Value> {
    let v = parse_json(input)?;
    let mode = str_field(input, &["mode"])
        .unwrap_or("")
        .to_ascii_lowercase();
    if mode != "generate" {
        if let Some(raw_schema) = input.get("schema").filter(|s| !s.is_null()) {
            let schema_val = if let Some(s) = raw_schema.as_str() {
                serde_json::from_str::<Value>(s)
                    .map_err(|e| ToolError::field("schema", format!("invalid JSON schema: {e}")))?
            } else {
                raw_schema.clone()
            };
            let draft = str_field(input, &["draft"])
                .unwrap_or("auto")
                .to_ascii_lowercase();
            let validator = match draft.as_str() {
                "draft7" | "7" => jsonschema::draft7::options()
                    .should_validate_formats(true)
                    .build(&schema_val),
                "draft2020-12" | "2020-12" => jsonschema::draft202012::options()
                    .should_validate_formats(true)
                    .build(&schema_val),
                "draft2019-09" | "2019-09" => jsonschema::draft201909::options()
                    .should_validate_formats(true)
                    .build(&schema_val),
                _ => jsonschema::options()
                    .should_validate_formats(true)
                    .build(&schema_val),
            }
            .map_err(|e| ToolError::field("schema", format!("invalid schema: {e}")))?;

            let mut errors = Vec::new();
            let mut details = Vec::new();
            for err in validator.iter_errors(&v) {
                let ipath = err.instance_path().to_string();
                let spath = err.schema_path().to_string();
                let path_disp = if ipath.is_empty() { "$" } else { &ipath };
                errors.push(format!("{path_disp}: {err}"));
                details.push(json!({
                    "instance_path": if ipath.is_empty() { "/" } else { &ipath },
                    "schema_path": spath,
                    "message": err.to_string()
                }));
            }
            return Ok(json!({
                "valid": errors.is_empty(),
                "errors": errors,
                "error_details": details,
                "error_count": details.len(),
                "draft": format!("{:?}", validator.draft()),
                "schema": schema_val
            }));
        }
    }
    Ok(json!({"schema": infer_schema_rich(&v, true)}))
}

// ---------------------------------------------------------------------------
// JSON -> CSV (nested flatten + auto-array unwrap), SQL (no NULL loss!), TypeScript
// ---------------------------------------------------------------------------

pub(super) fn json_to_csv_opts(value: &Value, delim: u8, flatten_nested: bool) -> Result<String> {
    let target: Value = if let Some(obj) = value.as_object() {
        // Auto-unwrap wrapper objects like `{"data": [...]}` when they hold a single array of objects.
        let arr_val = obj
            .values()
            .find(|v| v.as_array().is_some_and(|a| a.iter().any(Value::is_object)));
        if obj.len() == 1 {
            if let Some(av) = arr_val {
                av.clone()
            } else {
                Value::Array(vec![value.clone()])
            }
        } else {
            Value::Array(vec![value.clone()])
        }
    } else {
        value.clone()
    };

    let arr = target.as_array().ok_or_else(|| {
        ToolError::field("json", "an array of objects is required to convert to CSV")
    })?;
    let mut flat_rows: Vec<Map<String, Value>> = Vec::with_capacity(arr.len());
    let mut headers = Vec::new();
    let mut seen = BTreeSet::new();

    for item in arr {
        let row_map = if flatten_nested {
            let mut m = Map::new();
            flatten_json(item, "", ".", false, 0, 32, &mut m);
            m
        } else if let Some(obj) = item.as_object() {
            obj.clone()
        } else {
            Map::new()
        };
        for k in row_map.keys() {
            if seen.insert(k.clone()) {
                headers.push(k.clone());
            }
        }
        flat_rows.push(row_map);
    }

    let mut rows = Vec::new();
    for item in &flat_rows {
        let mut row = Vec::new();
        for h in &headers {
            let v = item.get(h).map_or_else(String::new, |v| match v {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            });
            row.push(v);
        }
        rows.push(row);
    }
    super::csv_tools::write_csv(&headers, &rows, delim)
}

pub(super) fn json_to_sql_opts(input: &Value) -> Result<Value> {
    let v = parse_json(input)?;
    let v = if v.is_object() {
        Value::Array(vec![v])
    } else {
        v
    };
    let rows = v
        .as_array()
        .ok_or_else(|| ToolError::field("json", "an array of objects is required"))?;
    let dialect = str_field(input, &["dialect"])
        .unwrap_or("ansi")
        .to_ascii_lowercase();
    let quote_id = |s: &str| match dialect.as_str() {
        "mysql" => format!("`{}`", s.replace('`', "``")),
        "sqlserver" | "tsql" => format!("[{}]", s.replace(']', "]]")),
        _ => format!("\"{}\"", s.replace('"', "\"\"")),
    };
    let esc_str = |s: &str| {
        let e = s.replace('\'', "''");
        if matches!(dialect.as_str(), "sqlserver" | "tsql") && !s.is_ascii() {
            format!("N'{e}'")
        } else {
            format!("'{e}'")
        }
    };
    let table_raw = str_field(input, &["table"]).unwrap_or("du_lieu");
    let table_id = quote_id(table_raw);
    if rows.is_empty() {
        return Ok(json!({"sql": format!("CREATE TABLE {table_id} (\n\n);\n")}));
    }
    let mut headers = Vec::new();
    let mut seen = HashSet::new();
    for row in rows {
        if let Some(obj) = row.as_object() {
            for k in obj.keys() {
                if seen.insert(k.clone()) {
                    headers.push(k.clone());
                }
            }
        }
    }
    if headers.is_empty() {
        return Err(ToolError::field("json", "an array of objects is required"));
    }
    let mut types = Vec::new();
    for h in &headers {
        let vals: Vec<&Value> = rows
            .iter()
            .filter_map(|r| r.get(h))
            .filter(|val| !val.is_null())
            .collect();
        let t = if vals.is_empty() {
            "TEXT"
        } else if vals.iter().all(|v| v.is_i64() || v.is_u64()) {
            "BIGINT"
        } else if vals.iter().all(|v| v.is_f64() || v.is_i64() || v.is_u64()) {
            "DOUBLE"
        } else if vals.iter().all(|v| v.is_boolean()) {
            if matches!(dialect.as_str(), "sqlserver" | "tsql") {
                "BIT"
            } else {
                "BOOLEAN"
            }
        } else if matches!(dialect.as_str(), "postgresql" | "postgres")
            && vals.iter().all(|v| v.is_object() || v.is_array())
        {
            "JSONB"
        } else {
            "TEXT"
        };
        types.push(t);
    }
    let defs = headers
        .iter()
        .zip(types.iter())
        .map(|(h, t)| format!("  {} {t}", quote_id(h)))
        .collect::<Vec<_>>()
        .join(",\n");
    let cols = headers
        .iter()
        .map(|h| quote_id(h))
        .collect::<Vec<_>>()
        .join(", ");
    let mut sql = format!("CREATE TABLE {table_id} (\n{defs}\n);\n\n");
    let batch_size = u64_or(input, "batch_size", rows.len().max(1) as u64).max(1) as usize;
    for chunk in rows.chunks(batch_size) {
        sql.push_str(&format!("INSERT INTO {table_id} ({cols}) VALUES\n"));
        for (ri, row) in chunk.iter().enumerate() {
            let vals = headers
                .iter()
                .map(|h| match row.get(h).unwrap_or(&Value::Null) {
                    Value::Bool(b) => match dialect.as_str() {
                        "sqlserver" | "tsql" | "sqlite" => if *b { "1" } else { "0" }.to_owned(),
                        _ => if *b { "TRUE" } else { "FALSE" }.to_owned(),
                    },
                    Value::Number(n) => n.to_string(),
                    Value::String(s) => esc_str(s),
                    Value::Null => "NULL".to_owned(),
                    // Preserve nested objects/arrays as JSON string literals instead of silent NULL loss!
                    nested => esc_str(&nested.to_string()),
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

fn to_pascal_ident(s: &str) -> String {
    let mut out = String::new();
    for word in s.split(|c: char| !c.is_alphanumeric()) {
        if word.is_empty() {
            continue;
        }
        let mut ch = word.chars();
        if let Some(first) = ch.next() {
            out.extend(first.to_uppercase());
            out.push_str(ch.as_str());
        }
    }
    if out.is_empty() || out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("T{out}")
    } else {
        out
    }
}

fn ts_prop_name(k: &str) -> String {
    let valid = !k.is_empty()
        && k.chars().enumerate().all(|(i, c)| {
            (i > 0 && c.is_ascii_digit()) || c.is_ascii_alphabetic() || c == '_' || c == '$'
        });
    if valid {
        k.to_owned()
    } else {
        format!("{k:?}")
    }
}

pub(super) fn json_to_typescript_opts(
    value: &Value,
    root_name: &str,
    use_type: bool,
    readonly: bool,
) -> String {
    let mut extra_interfaces: Vec<String> = Vec::new();
    let mut seen_names: BTreeSet<String> =
        BTreeSet::from([root_name.to_owned(), format!("{root_name}Item")]);

    fn infer_ts(
        vals: &[&Value],
        hint_name: &str,
        readonly: bool,
        use_type: bool,
        extra: &mut Vec<String>,
        seen_names: &mut BTreeSet<String>,
    ) -> String {
        if vals.is_empty() {
            return "unknown".to_owned();
        }
        let mut variants = BTreeSet::new();
        let mut arr_elems: Vec<&Value> = Vec::new();
        let mut objs: Vec<&Map<String, Value>> = Vec::new();

        for v in vals {
            match v {
                Value::Null => {
                    variants.insert("null".to_owned());
                }
                Value::Bool(_) => {
                    variants.insert("boolean".to_owned());
                }
                Value::Number(_) => {
                    variants.insert("number".to_owned());
                }
                Value::String(_) => {
                    variants.insert("string".to_owned());
                }
                Value::Array(a) => {
                    arr_elems.extend(a.iter());
                    variants.insert("__ARRAY__".to_owned());
                }
                Value::Object(m) => {
                    objs.push(m);
                    variants.insert("__OBJECT__".to_owned());
                }
            }
        }

        if variants.remove("__ARRAY__") {
            let elem_ts = if arr_elems.is_empty() {
                "unknown".to_owned()
            } else {
                infer_ts(
                    &arr_elems,
                    &format!("{hint_name}Item"),
                    readonly,
                    use_type,
                    extra,
                    seen_names,
                )
            };
            let wrapped = if elem_ts.contains('|') {
                format!("({elem_ts})[]")
            } else {
                format!("{elem_ts}[]")
            };
            variants.insert(wrapped);
        }

        if variants.remove("__OBJECT__") {
            let mut iface_name = to_pascal_ident(hint_name);
            let base = iface_name.clone();
            let mut suffix = 2;
            while !seen_names.insert(iface_name.clone()) {
                iface_name = format!("{base}{suffix}");
                suffix += 1;
            }
            let body = build_obj_body(&objs, readonly, use_type, extra, seen_names);
            let decl = if use_type {
                format!("export type {iface_name} = {{\n{body}\n}};\n")
            } else {
                format!("export interface {iface_name} {{\n{body}\n}}\n")
            };
            extra.push(decl);
            variants.insert(iface_name);
        }

        if variants.is_empty() {
            "unknown".to_owned()
        } else {
            variants.into_iter().collect::<Vec<_>>().join(" | ")
        }
    }

    fn build_obj_body(
        objs: &[&Map<String, Value>],
        readonly: bool,
        use_type: bool,
        extra: &mut Vec<String>,
        seen_names: &mut BTreeSet<String>,
    ) -> String {
        let mut keys = Vec::new();
        let mut seen_keys = HashSet::new();
        for o in objs {
            for k in o.keys() {
                if seen_keys.insert(k.clone()) {
                    keys.push(k.clone());
                }
            }
        }
        let ro = if readonly { "readonly " } else { "" };
        keys.iter()
            .map(|k| {
                let present_vals: Vec<&Value> = objs.iter().filter_map(|o| o.get(k)).collect();
                let optional = present_vals.len() < objs.len();
                let opt_mark = if optional { "?" } else { "" };
                let ty_str = infer_ts(&present_vals, k, readonly, use_type, extra, seen_names);
                format!("  {ro}{}{opt_mark}: {ty_str};", ts_prop_name(k))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    let main_block = if let Some(items) = value.as_array() {
        if items.is_empty() {
            return format!("export type {root_name} = unknown[];\n");
        }
        let objs: Vec<&Map<String, Value>> = items.iter().filter_map(Value::as_object).collect();
        if objs.len() == items.len() {
            let item_name = format!("{root_name}Item");
            let fields = build_obj_body(
                &objs,
                readonly,
                use_type,
                &mut extra_interfaces,
                &mut seen_names,
            );
            let item_decl = if use_type {
                format!("export type {item_name} = {{\n{fields}\n}};\n")
            } else {
                format!("export interface {item_name} {{\n{fields}\n}}\n")
            };
            format!("export type {root_name} = {item_name}[];\n\n{item_decl}")
        } else {
            let refs: Vec<&Value> = items.iter().collect();
            let elem_ty = infer_ts(
                &refs,
                &format!("{root_name}Item"),
                readonly,
                use_type,
                &mut extra_interfaces,
                &mut seen_names,
            );
            let wrapped = if elem_ty.contains('|') {
                format!("({elem_ty})[]")
            } else {
                format!("{elem_ty}[]")
            };
            format!("export type {root_name} = {wrapped};\n")
        }
    } else if let Some(obj) = value.as_object() {
        let fields = build_obj_body(
            &[obj],
            readonly,
            use_type,
            &mut extra_interfaces,
            &mut seen_names,
        );
        if use_type {
            format!("export type {root_name} = {{\n{fields}\n}};\n")
        } else {
            format!("export interface {root_name} {{\n{fields}\n}}\n")
        }
    } else {
        let single = infer_ts(
            &[value],
            root_name,
            readonly,
            use_type,
            &mut extra_interfaces,
            &mut seen_names,
        );
        format!("export type {root_name} = {single};\n")
    };

    if extra_interfaces.is_empty() {
        main_block
    } else {
        format!("{main_block}\n{}", extra_interfaces.join("\n"))
    }
}

// ---------------------------------------------------------------------------
// JSON Diff + RFC 6902 JSON Patch + JSON Studio auto-repair/search/export
// ---------------------------------------------------------------------------

fn json_ptr_join(base: &str, seg: &str) -> String {
    let esc = seg.replace('~', "~0").replace('/', "~1");
    format!("{base}/{esc}")
}

fn diff_recursive(
    a: &Value,
    b: &Value,
    dot_path: &str,
    ptr_path: &str,
    ignore_order: bool,
    diffs: &mut Vec<Value>,
    patch: &mut Vec<Value>,
) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys: BTreeSet<_> = x.keys().chain(y.keys()).collect();
            for k in keys {
                let dp = if dot_path.is_empty() {
                    k.clone()
                } else {
                    format!("{dot_path}.{k}")
                };
                let jp = json_ptr_join(ptr_path, k);
                match (x.get(k), y.get(k)) {
                    (Some(xv), Some(yv)) => {
                        diff_recursive(xv, yv, &dp, &jp, ignore_order, diffs, patch);
                    }
                    (Some(xv), None) => {
                        diffs.push(json!({"path": dp, "kind": "removed", "left": xv}));
                        patch.push(json!({"op": "remove", "path": jp}));
                    }
                    (None, Some(yv)) => {
                        diffs.push(json!({"path": dp, "kind": "added", "right": yv}));
                        patch.push(json!({"op": "add", "path": jp, "value": yv}));
                    }
                    (None, None) => {}
                }
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            let mut xa = x.clone();
            let mut ya = y.clone();
            if ignore_order {
                xa.sort_by_key(|v| v.to_string());
                ya.sort_by_key(|v| v.to_string());
            }
            let min_len = xa.len().min(ya.len());
            for i in 0..min_len {
                diff_recursive(
                    &xa[i],
                    &ya[i],
                    &format!("{dot_path}[{i}]"),
                    &format!("{ptr_path}/{i}"),
                    ignore_order,
                    diffs,
                    patch,
                );
            }
            for (i, item) in xa.iter().enumerate().skip(min_len) {
                diffs.push(
                    json!({"path": format!("{dot_path}[{i}]"), "kind": "removed", "left": item}),
                );
                patch.push(json!({"op": "remove", "path": format!("{ptr_path}/{i}")}));
            }
            for (i, item) in ya.iter().enumerate().skip(min_len) {
                diffs.push(
                    json!({"path": format!("{dot_path}[{i}]"), "kind": "added", "right": item}),
                );
                patch.push(json!({"op": "add", "path": format!("{ptr_path}/{i}"), "value": item}));
            }
        }
        (xv, yv) if xv != yv => {
            diffs.push(json!({"path": dot_path, "kind": "changed", "left": xv, "right": yv}));
            let p = if ptr_path.is_empty() { "/" } else { ptr_path };
            patch.push(json!({"op": "replace", "path": p, "value": yv}));
        }
        _ => {}
    }
}

pub(super) fn compare_json(input: &Value) -> Result<Value> {
    let parse_side = |v: &Value, field: &str| -> Result<Value> {
        if let Some(s) = v.as_str() {
            serde_json::from_str(s)
                .map_err(|e| ToolError::field(field, format!("invalid JSON: {e}")))
        } else {
            Ok(v.clone())
        }
    };
    let left_raw = input
        .get("left")
        .or_else(|| input.get("a"))
        .ok_or_else(|| ToolError::field("left", "missing left JSON"))?;
    let right_raw = input
        .get("right")
        .or_else(|| input.get("b"))
        .ok_or_else(|| ToolError::field("right", "missing right JSON"))?;

    let a = parse_side(left_raw, "left")?;
    let b = parse_side(right_raw, "right")?;
    let ignore_order = bool_or(input, "ignore_array_order", false);

    let mut diffs = Vec::new();
    let mut patch = Vec::new();
    diff_recursive(&a, &b, "", "", ignore_order, &mut diffs, &mut patch);
    Ok(json!({
        "equal": diffs.is_empty(),
        "differences": diffs,
        "patch": patch,
        "count": patch.len()
    }))
}

/// Auto-repair relaxed JSON: comments, trailing commas, single quotes, unquoted keys, Python True/False/None.
pub(super) fn repair_json(raw: &str) -> Result<Value> {
    if let Ok(v) = serde_json::from_str::<Value>(raw) {
        return Ok(v);
    }
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        // Strip // line comments
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // Strip /* ... */ block comments
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            continue;
        }
        // Double-quoted strings verbatim
        if c == '"' {
            out.push('"');
            i += 1;
            while i < chars.len() {
                let sc = chars[i];
                out.push(sc);
                if sc == '\\' && i + 1 < chars.len() {
                    out.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                if sc == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        // Single-quoted strings -> double-quoted strings
        if c == '\'' {
            out.push('"');
            i += 1;
            while i < chars.len() {
                let sc = chars[i];
                if sc == '\\' && i + 1 < chars.len() {
                    let next = chars[i + 1];
                    if next == '\'' {
                        out.push('\'');
                    } else {
                        out.push('\\');
                        out.push(next);
                    }
                    i += 2;
                    continue;
                }
                if sc == '\'' {
                    i += 1;
                    break;
                }
                if sc == '"' {
                    out.push_str("\\\"");
                } else {
                    out.push(sc);
                }
                i += 1;
            }
            out.push('"');
            continue;
        }
        // Strip trailing commas before `}` or `]`
        if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if matches!(chars.get(j), Some('}' | ']')) {
                i += 1;
                continue;
            }
            out.push(',');
            i += 1;
            continue;
        }
        // Bare words: unquoted object keys or Python True/False/None
        if c.is_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if chars.get(j) == Some(&':') {
                out.push('"');
                out.push_str(&word);
                out.push('"');
            } else {
                match word.as_str() {
                    "True" => out.push_str("true"),
                    "False" => out.push_str("false"),
                    "None" | "undefined" => out.push_str("null"),
                    _ => out.push_str(&word),
                }
            }
            continue;
        }
        out.push(c);
        i += 1;
    }

    serde_json::from_str::<Value>(&out)
        .map_err(|e| ToolError::field("json", format!("cannot repair JSON: {e}")))
}

fn json_stats(v: &Value) -> (usize, usize, usize, usize) {
    fn walk(
        v: &Value,
        depth: usize,
        objects: &mut usize,
        arrays: &mut usize,
        keys: &mut usize,
        max: &mut usize,
    ) {
        *max = (*max).max(depth);
        match v {
            Value::Object(m) => {
                *objects += 1;
                *keys += m.len();
                for value in m.values() {
                    walk(value, depth + 1, objects, arrays, keys, max);
                }
            }
            Value::Array(a) => {
                *arrays += 1;
                for value in a {
                    walk(value, depth + 1, objects, arrays, keys, max);
                }
            }
            _ => {}
        }
    }
    let (mut o, mut a, mut k, mut d) = (0, 0, 0, 0);
    walk(v, 0, &mut o, &mut a, &mut k, &mut d);
    (o, a, k, d)
}

fn search_json_nodes(v: &Value, ptr: &str, needle: &str, hits: &mut Vec<Value>) {
    if hits.len() >= 500 {
        return;
    }
    let nl = needle.to_ascii_lowercase();
    match v {
        Value::Object(m) => {
            for (k, child) in m {
                let jp = json_ptr_join(ptr, k);
                if k.to_ascii_lowercase().contains(&nl) {
                    hits.push(
                        json!({"pointer": jp, "matched_in": "key", "key": k, "value": child}),
                    );
                }
                search_json_nodes(child, &jp, needle, hits);
            }
        }
        Value::Array(a) => {
            for (i, child) in a.iter().enumerate() {
                search_json_nodes(child, &format!("{ptr}/{i}"), needle, hits);
            }
        }
        scalar => {
            let s = match scalar {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            if s.to_ascii_lowercase().contains(&nl) {
                hits.push(json!({
                    "pointer": if ptr.is_empty() { "/" } else { ptr },
                    "matched_in": "value",
                    "value": scalar
                }));
            }
        }
    }
}

pub(super) fn tree_or_studio(slug: &str, input: &Value) -> Result<Value> {
    let raw = json_text(input)?;
    let op = str_field(input, &["op", "action", "mode"])
        .unwrap_or("")
        .to_ascii_lowercase();

    let v = if op == "repair" || (slug == "json-studio" && bool_or(input, "auto_repair", false)) {
        repair_json(&raw)?
    } else {
        parse_json_str(&raw)?
    };

    let (objects, arrays, keys, depth) = json_stats(&v);
    let mut base = json!({
        "json": v,
        "pretty": serde_json::to_string_pretty(&v).unwrap_or_default(),
        "objects": objects,
        "arrays": arrays,
        "keys": keys,
        "depth": depth,
        "bytes": raw.len()
    });

    if let Some(needle) = str_field(input, &["search"]).filter(|s| !s.is_empty()) {
        let mut hits = Vec::new();
        search_json_nodes(&v, "", needle, &mut hits);
        base["search_hits"] = json!(hits);
        base["hit_count"] = json!(hits.len());
    }

    if slug == "json-studio" {
        match op.as_str() {
            "minify" => {
                base["text"] = json!(serde_json::to_string(&v).unwrap_or_default());
            }
            "format" | "repair" => {
                base["text"] = json!(serde_json::to_string_pretty(&v).unwrap_or_default());
            }
            "sort_keys" => {
                let s = sort_keys(
                    &v,
                    bool_or(input, "descending", false),
                    true,
                    bool_or(input, "sort_arrays", false),
                );
                base["json"] = s.clone();
                base["text"] = json!(serde_json::to_string_pretty(&s).unwrap_or_default());
            }
            "flatten" => {
                let mut m = Map::new();
                flatten_json(&v, "", ".", false, 0, 64, &mut m);
                base["json"] = Value::Object(m);
            }
            "unflatten" => {
                if let Some(m) = v.as_object() {
                    base["json"] = unflatten_json(m, ".", true)?;
                }
            }
            "query" | "path" => {
                let p = str_field(input, &["path", "query"]).unwrap_or("$");
                let (items, paths) = super::jsonpath::query_jsonpath(&v, p)?;
                base["items"] = json!(items);
                base["paths"] = json!(paths);
            }
            "diff" => {
                if let Some(right) = input.get("right").or_else(|| input.get("b")) {
                    let cmp = compare_json(&json!({"left": v, "right": right}))?;
                    base["diff"] = cmp;
                }
            }
            "schema" => {
                base["schema"] = infer_schema_rich(&v, true);
            }
            "export" => {
                let to = str_field(input, &["to", "format"])
                    .unwrap_or("yaml")
                    .to_ascii_lowercase();
                match to.as_str() {
                    "yaml" | "yml" => base["yaml"] = json!(json_to_yaml_pretty(&v)?),
                    "csv" => base["csv"] = json!(json_to_csv_opts(&v, b',', true)?),
                    "typescript" | "ts" => {
                        base["typescript"] =
                            json!(json_to_typescript_opts(&v, "Root", false, false))
                    }
                    "sql" => {
                        let sql_res = json_to_sql_opts(
                            &json!({"json": v.to_string(), "table": str_field(input, &["table"]).unwrap_or("du_lieu")}),
                        )?;
                        base["sql"] = sql_res["sql"].clone();
                    }
                    _ => {}
                }
            }
            _ => {
                if let Some(p) = str_field(input, &["path", "query"]).filter(|s| !s.is_empty()) {
                    let (items, paths) = super::jsonpath::query_jsonpath(&v, p)?;
                    base["items"] = json!(items);
                    base["paths"] = json!(paths);
                }
            }
        }
    }

    Ok(base)
}

pub(super) fn unescape_json_str(input: &Value) -> Result<Value> {
    let mut cur = str_field(input, &["text", "json", "content", "input", "value"])
        .unwrap_or("")
        .to_owned();
    let layers = u64_or(input, "layers", 1).clamp(1, 5) as usize;
    for _ in 0..layers {
        let trimmed = cur.trim();
        let candidate = if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2
        {
            trimmed.to_owned()
        } else {
            format!("\"{cur}\"")
        };
        cur = serde_json::from_str::<String>(&candidate)
            .map_err(|e| ToolError::field("json", format!("invalid escape sequence: {e}")))?;
    }
    match serde_json::from_str::<Value>(&cur) {
        Ok(v) if !v.is_string() => {
            Ok(json!({"text": serde_json::to_string_pretty(&v).unwrap_or_default()}))
        }
        _ => Ok(json!({"text": cur})),
    }
}
