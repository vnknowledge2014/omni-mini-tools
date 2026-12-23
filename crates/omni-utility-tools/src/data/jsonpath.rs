//! Full-featured JSONPath evaluator (`$..x`, `['a.b']`, slices, negative indices, unions, `[?(...)]` filters).

use omni_utility_core::{Result, ToolError};
use serde_json::Value;

#[derive(Debug, Clone)]
enum Segment {
    Child(String),
    Wildcard,
    RecursiveChild(String),
    RecursiveWildcard,
    RecursiveFilter(String),
    Indices(Vec<isize>),
    Slice(Option<isize>, Option<isize>, Option<isize>),
    Names(Vec<String>),
    Filter(String),
}

fn parse_quoted(chars: &[char], idx: &mut usize) -> Result<String> {
    let q = chars[*idx];
    *idx += 1;
    let mut s = String::new();
    while *idx < chars.len() {
        let c = chars[*idx];
        if c == '\\' && *idx + 1 < chars.len() {
            s.push(chars[*idx + 1]);
            *idx += 2;
            continue;
        }
        if c == q {
            *idx += 1;
            return Ok(s);
        }
        s.push(c);
        *idx += 1;
    }
    Err(ToolError::field(
        "path",
        "chuỗi trong JSONPath chưa đóng ngoặc nháy",
    ))
}

fn read_bracket_expr(chars: &[char], idx: &mut usize) -> Result<String> {
    // Expects chars[*idx] == '['
    *idx += 1;
    let mut depth = 1usize;
    let mut in_str: Option<char> = None;
    let mut out = String::new();
    while *idx < chars.len() {
        let c = chars[*idx];
        if let Some(q) = in_str {
            out.push(c);
            if c == '\\' && *idx + 1 < chars.len() {
                out.push(chars[*idx + 1]);
                *idx += 2;
                continue;
            }
            if c == q {
                in_str = None;
            }
            *idx += 1;
            continue;
        }
        if c == '\'' || c == '"' {
            in_str = Some(c);
            out.push(c);
            *idx += 1;
            continue;
        }
        if c == '[' {
            depth += 1;
        } else if c == ']' {
            depth -= 1;
            if depth == 0 {
                *idx += 1;
                return Ok(out);
            }
        }
        out.push(c);
        *idx += 1;
    }
    Err(ToolError::field(
        "path",
        "ngoặc vuông JSONPath chưa đóng `]`",
    ))
}

fn parse_bracket_segment(inner: &str, recursive: bool) -> Result<Segment> {
    let t = inner.trim();
    if t == "*" {
        return Ok(if recursive {
            Segment::RecursiveWildcard
        } else {
            Segment::Wildcard
        });
    }
    if let Some(expr) = t.strip_prefix('?') {
        let e = expr.trim();
        let inner_e = e
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(e)
            .trim()
            .to_owned();
        return Ok(if recursive {
            Segment::RecursiveFilter(inner_e)
        } else {
            Segment::Filter(inner_e)
        });
    }
    // Check quoted keys (single or union `['a','b']`)
    if t.starts_with('\'') || t.starts_with('"') {
        let chars: Vec<char> = t.chars().collect();
        let mut i = 0;
        let mut names = Vec::new();
        while i < chars.len() {
            while i < chars.len() && (chars[i].is_whitespace() || chars[i] == ',') {
                i += 1;
            }
            if i >= chars.len() {
                break;
            }
            if chars[i] == '\'' || chars[i] == '"' {
                names.push(parse_quoted(&chars, &mut i)?);
            } else {
                return Err(ToolError::field(
                    "path",
                    format!("cú pháp bracket không hợp lệ: `{t}`"),
                ));
            }
        }
        return Ok(if names.len() == 1 {
            if recursive {
                Segment::RecursiveChild(names.remove(0))
            } else {
                Segment::Child(names.remove(0))
            }
        } else {
            Segment::Names(names)
        });
    }
    // Slice `[start:end:step]`
    if t.contains(':') {
        let parts: Vec<&str> = t.split(':').collect();
        if parts.len() > 3 {
            return Err(ToolError::field(
                "path",
                format!("slice không hợp lệ: `{t}`"),
            ));
        }
        let parse_opt = |s: &str| -> Result<Option<isize>> {
            let st = s.trim();
            if st.is_empty() {
                Ok(None)
            } else {
                st.parse::<isize>().map(Some).map_err(|_| {
                    ToolError::field("path", format!("chỉ số slice không hợp lệ: `{st}`"))
                })
            }
        };
        let start = parse_opt(parts[0])?;
        let end = parse_opt(parts.get(1).copied().unwrap_or(""))?;
        let step = parse_opt(parts.get(2).copied().unwrap_or(""))?;
        return Ok(Segment::Slice(start, end, step));
    }
    // Indices union `[0]` or `[0,2,-1]`
    let mut idxs = Vec::new();
    for part in t.split(',') {
        let n = part
            .trim()
            .parse::<isize>()
            .map_err(|_| ToolError::field("path", format!("chỉ số không hợp lệ: `{part}`")))?;
        idxs.push(n);
    }
    Ok(Segment::Indices(idxs))
}

fn parse_jsonpath(path: &str) -> Result<Vec<Segment>> {
    let trimmed = path.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    let mut i = 0;
    if chars.first() == Some(&'$') {
        i += 1;
    }
    let mut segs = Vec::new();
    while i < chars.len() {
        if chars[i] == '.' {
            if chars.get(i + 1) == Some(&'.') {
                i += 2;
                if i < chars.len() && chars[i] == '[' {
                    let inner = read_bracket_expr(&chars, &mut i)?;
                    segs.push(parse_bracket_segment(&inner, true)?);
                } else if i < chars.len() && chars[i] == '*' {
                    i += 1;
                    segs.push(Segment::RecursiveWildcard);
                } else {
                    let start = i;
                    while i < chars.len() && chars[i] != '.' && chars[i] != '[' {
                        i += 1;
                    }
                    let name: String = chars[start..i].iter().collect();
                    if !name.is_empty() {
                        segs.push(Segment::RecursiveChild(name));
                    }
                }
            } else {
                i += 1;
                if i < chars.len() && chars[i] == '*' {
                    i += 1;
                    segs.push(Segment::Wildcard);
                } else if i < chars.len() && chars[i] == '[' {
                    let inner = read_bracket_expr(&chars, &mut i)?;
                    segs.push(parse_bracket_segment(&inner, false)?);
                } else {
                    let start = i;
                    while i < chars.len() && chars[i] != '.' && chars[i] != '[' {
                        i += 1;
                    }
                    let name: String = chars[start..i].iter().collect();
                    if !name.is_empty() {
                        segs.push(Segment::Child(name));
                    }
                }
            }
        } else if chars[i] == '[' {
            let inner = read_bracket_expr(&chars, &mut i)?;
            segs.push(parse_bracket_segment(&inner, false)?);
        } else {
            let start = i;
            while i < chars.len() && chars[i] != '.' && chars[i] != '[' {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            if !name.is_empty() {
                segs.push(Segment::Child(name));
            }
        }
    }
    Ok(segs)
}

fn collect_descendants<'a>(v: &'a Value, ptr: String, out: &mut Vec<(String, &'a Value)>) {
    out.push((ptr.clone(), v));
    match v {
        Value::Object(m) => {
            for (k, child) in m {
                let esc = k.replace('~', "~0").replace('/', "~1");
                collect_descendants(child, format!("{ptr}/{esc}"), out);
            }
        }
        Value::Array(a) => {
            for (i, child) in a.iter().enumerate() {
                collect_descendants(child, format!("{ptr}/{i}"), out);
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Filter expression parser & evaluator (`@.age >= 18 && @.active == true`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum FTok {
    Or,
    And,
    Not,
    LParen,
    RParen,
    Op(String),
    Path(String),
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
}

fn tokenize_filter(expr: &str) -> Vec<FTok> {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '&' && chars.get(i + 1) == Some(&'&') {
            out.push(FTok::And);
            i += 2;
            continue;
        }
        if c == '|' && chars.get(i + 1) == Some(&'|') {
            out.push(FTok::Or);
            i += 2;
            continue;
        }
        if c == '(' {
            out.push(FTok::LParen);
            i += 1;
            continue;
        }
        if c == ')' {
            out.push(FTok::RParen);
            i += 1;
            continue;
        }
        if let Some(n) = chars.get(i + 1).copied() {
            let two: String = [c, n].iter().collect();
            if matches!(two.as_str(), "==" | "!=" | "<=" | ">=" | "=~") {
                out.push(FTok::Op(two));
                i += 2;
                continue;
            }
        }
        if c == '!' {
            out.push(FTok::Not);
            i += 1;
            continue;
        }
        if matches!(c, '<' | '>') {
            out.push(FTok::Op(c.to_string()));
            i += 1;
            continue;
        }
        if c == '\'' || c == '"' {
            let mut tmp = i;
            if let Ok(s) = parse_quoted(&chars, &mut tmp) {
                out.push(FTok::Str(s));
                i = tmp;
                continue;
            }
        }
        if c == '@' || c == '$' {
            let start = i;
            i += 1;
            let mut bdepth = 0usize;
            while i < chars.len() {
                let ch = chars[i];
                if ch == '[' {
                    bdepth += 1;
                    i += 1;
                } else if ch == ']' && bdepth > 0 {
                    bdepth -= 1;
                    i += 1;
                } else if bdepth > 0 || ch.is_alphanumeric() || matches!(ch, '_' | '.' | '-' | '*')
                {
                    i += 1;
                } else {
                    break;
                }
            }
            out.push(FTok::Path(chars[start..i].iter().collect()));
            continue;
        }
        if c.is_ascii_digit() || (c == '-' && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit()))
        {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let num_s: String = chars[start..i].iter().collect();
            if let Ok(n) = num_s.parse::<f64>() {
                out.push(FTok::Num(n));
                continue;
            }
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            match word.as_str() {
                "true" => out.push(FTok::Bool(true)),
                "false" => out.push(FTok::Bool(false)),
                "null" => out.push(FTok::Null),
                "in" => out.push(FTok::Op("in".to_owned())),
                "and" | "AND" => out.push(FTok::And),
                "or" | "OR" => out.push(FTok::Or),
                _ => out.push(FTok::Str(word)),
            }
            continue;
        }
        i += 1;
    }
    out
}

fn eval_filter_path(root: &Value, item: &Value, p: &str) -> Option<Value> {
    let (base, rest) = p
        .strip_prefix('@')
        .map(|r| (item, r))
        .or_else(|| p.strip_prefix('$').map(|r| (root, r)))?;
    if rest.is_empty() {
        return Some(base.clone());
    }
    if let Some(stripped) = rest.strip_suffix(".length") {
        let target = if stripped.is_empty() {
            Some(base.clone())
        } else {
            eval_filter_path(root, item, &format!("@{stripped}"))
        }?;
        return match target {
            Value::Array(a) => Some(Value::from(a.len() as u64)),
            Value::Object(m) => Some(Value::from(m.len() as u64)),
            Value::String(s) => Some(Value::from(s.chars().count() as u64)),
            _ => None,
        };
    }
    let segs = parse_jsonpath(rest).ok()?;
    let matched = eval_segments(base, root, &segs);
    matched.into_iter().next().map(|(_, v)| v)
}

fn is_truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(m)) => !m.is_empty(),
    }
}

fn eval_cmp(lhs: Option<Value>, op: &str, rhs: Option<Value>) -> bool {
    let (Some(l), Some(r)) = (lhs, rhs) else {
        return match op {
            "!=" => false,
            _ => false,
        };
    };
    match op {
        "==" => l == r,
        "!=" => l != r,
        "<" | "<=" | ">" | ">=" => {
            if let (Some(a), Some(b)) = (l.as_f64(), r.as_f64()) {
                match op {
                    "<" => a < b,
                    "<=" => a <= b,
                    ">" => a > b,
                    ">=" => a >= b,
                    _ => false,
                }
            } else if let (Some(a), Some(b)) = (l.as_str(), r.as_str()) {
                match op {
                    "<" => a < b,
                    "<=" => a <= b,
                    ">" => a > b,
                    ">=" => a >= b,
                    _ => false,
                }
            } else {
                false
            }
        }
        "=~" => {
            if let (Some(s), Some(pat)) = (l.as_str(), r.as_str()) {
                fancy_regex::Regex::new(pat)
                    .ok()
                    .and_then(|re| re.is_match(s).ok())
                    .unwrap_or(false)
            } else {
                false
            }
        }
        "in" => match r {
            Value::Array(arr) => arr.contains(&l),
            Value::String(s) => l.as_str().is_some_and(|sub| s.contains(sub)),
            _ => false,
        },
        _ => false,
    }
}

struct FilterParser<'a> {
    toks: &'a [FTok],
    pos: usize,
    root: &'a Value,
    item: &'a Value,
}

impl<'a> FilterParser<'a> {
    fn peek(&self) -> Option<&FTok> {
        self.toks.get(self.pos)
    }

    fn eval_or(&mut self) -> bool {
        let mut lhs = self.eval_and();
        while matches!(self.peek(), Some(FTok::Or)) {
            self.pos += 1;
            let rhs = self.eval_and();
            lhs = lhs || rhs;
        }
        lhs
    }

    fn eval_and(&mut self) -> bool {
        let mut lhs = self.eval_unary();
        while matches!(self.peek(), Some(FTok::And)) {
            self.pos += 1;
            let rhs = self.eval_unary();
            lhs = lhs && rhs;
        }
        lhs
    }

    fn eval_unary(&mut self) -> bool {
        if matches!(self.peek(), Some(FTok::Not)) {
            self.pos += 1;
            return !self.eval_unary();
        }
        if matches!(self.peek(), Some(FTok::LParen)) {
            self.pos += 1;
            let res = self.eval_or();
            if matches!(self.peek(), Some(FTok::RParen)) {
                self.pos += 1;
            }
            return res;
        }
        self.eval_primary_pred()
    }

    fn eval_value(&mut self) -> Option<Value> {
        let tok = self.peek()?.clone();
        self.pos += 1;
        match tok {
            FTok::Path(p) => eval_filter_path(self.root, self.item, &p),
            FTok::Str(s) => Some(Value::String(s)),
            FTok::Num(n) => serde_json::Number::from_f64(n).map(Value::Number),
            FTok::Bool(b) => Some(Value::Bool(b)),
            FTok::Null => Some(Value::Null),
            _ => None,
        }
    }

    fn eval_primary_pred(&mut self) -> bool {
        let lhs = self.eval_value();
        if let Some(FTok::Op(op)) = self.peek().cloned() {
            self.pos += 1;
            let rhs = self.eval_value();
            eval_cmp(lhs, &op, rhs)
        } else {
            is_truthy(lhs.as_ref())
        }
    }
}

fn eval_filter(expr: &str, root: &Value, item: &Value) -> bool {
    let toks = tokenize_filter(expr);
    if toks.is_empty() {
        return false;
    }
    let mut parser = FilterParser {
        toks: &toks,
        pos: 0,
        root,
        item,
    };
    parser.eval_or()
}

fn eval_segments(start: &Value, root: &Value, segs: &[Segment]) -> Vec<(String, Value)> {
    let mut cur: Vec<(String, Value)> = vec![(String::new(), start.clone())];

    for seg in segs {
        let mut next: Vec<(String, Value)> = Vec::new();
        for (ptr, val) in &cur {
            match seg {
                Segment::Child(key) => {
                    if key == "length" && val.is_array() {
                        if let Some(a) = val.as_array() {
                            next.push((format!("{ptr}/length"), Value::from(a.len() as u64)));
                        }
                        continue;
                    }
                    if let Value::Object(m) = val {
                        if let Some(child) = m.get(key) {
                            let esc = key.replace('~', "~0").replace('/', "~1");
                            next.push((format!("{ptr}/{esc}"), child.clone()));
                        }
                    }
                }
                Segment::Names(keys) => {
                    if let Value::Object(m) = val {
                        for key in keys {
                            if let Some(child) = m.get(key) {
                                let esc = key.replace('~', "~0").replace('/', "~1");
                                next.push((format!("{ptr}/{esc}"), child.clone()));
                            }
                        }
                    }
                }
                Segment::Wildcard => match val {
                    Value::Object(m) => {
                        for (k, child) in m {
                            let esc = k.replace('~', "~0").replace('/', "~1");
                            next.push((format!("{ptr}/{esc}"), child.clone()));
                        }
                    }
                    Value::Array(a) => {
                        for (i, child) in a.iter().enumerate() {
                            next.push((format!("{ptr}/{i}"), child.clone()));
                        }
                    }
                    _ => {}
                },
                Segment::Indices(idxs) => {
                    if let Value::Array(a) = val {
                        let len = a.len() as isize;
                        for &raw_i in idxs {
                            let norm = if raw_i < 0 { len + raw_i } else { raw_i };
                            if norm >= 0 && (norm as usize) < a.len() {
                                let u = norm as usize;
                                next.push((format!("{ptr}/{u}"), a[u].clone()));
                            }
                        }
                    }
                }
                Segment::Slice(start_o, end_o, step_o) => {
                    if let Value::Array(a) = val {
                        let len = a.len() as isize;
                        let step = step_o.unwrap_or(1);
                        if step == 0 || len == 0 {
                            continue;
                        }
                        let clamp_idx = |v: isize, lo: isize, hi: isize| v.max(lo).min(hi);
                        if step > 0 {
                            let mut s = start_o.unwrap_or(0);
                            let mut e = end_o.unwrap_or(len);
                            if s < 0 {
                                s += len;
                            }
                            if e < 0 {
                                e += len;
                            }
                            let s = clamp_idx(s, 0, len);
                            let e = clamp_idx(e, 0, len);
                            let mut idx = s;
                            while idx < e {
                                let u = idx as usize;
                                next.push((format!("{ptr}/{u}"), a[u].clone()));
                                idx += step;
                            }
                        } else {
                            let mut s = start_o.unwrap_or(len - 1);
                            let mut e = end_o.unwrap_or(-len - 1);
                            if s < 0 {
                                s += len;
                            }
                            if e < 0 {
                                e += len;
                            }
                            let s = clamp_idx(s, -1, len - 1);
                            let e = clamp_idx(e, -1, len - 1);
                            let mut idx = s;
                            while idx > e {
                                if idx >= 0 && idx < len {
                                    let u = idx as usize;
                                    next.push((format!("{ptr}/{u}"), a[u].clone()));
                                }
                                idx += step;
                            }
                        }
                    }
                }
                Segment::Filter(expr) => match val {
                    Value::Array(a) => {
                        for (i, item) in a.iter().enumerate() {
                            if eval_filter(expr, root, item) {
                                next.push((format!("{ptr}/{i}"), item.clone()));
                            }
                        }
                    }
                    Value::Object(m) => {
                        for (k, item) in m {
                            if eval_filter(expr, root, item) {
                                let esc = k.replace('~', "~0").replace('/', "~1");
                                next.push((format!("{ptr}/{esc}"), item.clone()));
                            }
                        }
                    }
                    _ => {}
                },
                Segment::RecursiveChild(key) => {
                    let mut desc = Vec::new();
                    collect_descendants(val, ptr.clone(), &mut desc);
                    for (d_ptr, d_val) in desc {
                        if let Value::Object(m) = d_val {
                            if let Some(child) = m.get(key) {
                                let esc = key.replace('~', "~0").replace('/', "~1");
                                next.push((format!("{d_ptr}/{esc}"), child.clone()));
                            }
                        }
                    }
                }
                Segment::RecursiveWildcard => {
                    let mut desc = Vec::new();
                    collect_descendants(val, ptr.clone(), &mut desc);
                    for (d_ptr, d_val) in desc {
                        match d_val {
                            Value::Object(m) => {
                                for (k, child) in m {
                                    let esc = k.replace('~', "~0").replace('/', "~1");
                                    next.push((format!("{d_ptr}/{esc}"), child.clone()));
                                }
                            }
                            Value::Array(a) => {
                                for (i, child) in a.iter().enumerate() {
                                    next.push((format!("{d_ptr}/{i}"), child.clone()));
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Segment::RecursiveFilter(expr) => {
                    let mut desc = Vec::new();
                    collect_descendants(val, ptr.clone(), &mut desc);
                    for (d_ptr, d_val) in desc {
                        if let Value::Array(a) = d_val {
                            for (i, item) in a.iter().enumerate() {
                                if eval_filter(expr, root, item) {
                                    next.push((format!("{d_ptr}/{i}"), item.clone()));
                                }
                            }
                        }
                    }
                }
            }
        }
        cur = next;
    }
    cur
}

pub(super) fn query_jsonpath(root: &Value, path: &str) -> Result<(Vec<Value>, Vec<String>)> {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed == "$" {
        return Ok((vec![root.clone()], vec!["/".to_owned()]));
    }
    if trimmed == "$.keys()" || trimmed == "keys" {
        if let Some(obj) = root.as_object() {
            let keys: Vec<Value> = obj.keys().map(|k| Value::String(k.clone())).collect();
            let ptrs: Vec<String> = obj
                .keys()
                .map(|k| format!("/{}", k.replace('~', "~0").replace('/', "~1")))
                .collect();
            return Ok((keys, ptrs));
        }
    }
    let segs = parse_jsonpath(trimmed)?;
    let hits = eval_segments(root, root, &segs);
    let mut items = Vec::with_capacity(hits.len());
    let mut paths = Vec::with_capacity(hits.len());
    for (p, v) in hits {
        paths.push(if p.is_empty() { "/".to_owned() } else { p });
        items.push(v);
    }
    Ok((items, paths))
}
