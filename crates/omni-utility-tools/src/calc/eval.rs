//! Scientific calculator supporting implicit multiplication (`2pi`, `3(4)`, `2(3+4)^2`),
//! `deg`/`rad` trigonometric mode, postfix `!` (factorial & Gamma), postfix `%` vs modulo,
//! `ncr(n,r)`, `npr(n,r)`, `root(x,n)`, `phi`, `**`, and Unicode operators.

use crate::common::*;
use omni_utility_core::{Result, ToolError, ToolOutput};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
enum MathTok {
    Num(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Mod,
    Caret,
    Bang,
    LParen,
    RParen,
    Comma,
}

fn preprocess_unicode(src: &str) -> String {
    src.replace('×', "*")
        .replace('÷', "/")
        .replace(['−', '–'], "-")
        .replace('π', " pi ")
        .replace('√', " sqrt")
        .replace("**", "^")
}

fn tokenize_math(src: &str) -> std::result::Result<Vec<MathTok>, String> {
    let clean = preprocess_unicode(src);
    let mut raw_toks = Vec::new();
    let bytes = clean.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        match b {
            b'+' => {
                raw_toks.push(MathTok::Plus);
                i += 1;
            }
            b'-' => {
                raw_toks.push(MathTok::Minus);
                i += 1;
            }
            b'*' => {
                raw_toks.push(MathTok::Star);
                i += 1;
            }
            b'/' => {
                raw_toks.push(MathTok::Slash);
                i += 1;
            }
            b'%' => {
                raw_toks.push(MathTok::Percent);
                i += 1;
            }
            b'^' => {
                raw_toks.push(MathTok::Caret);
                i += 1;
            }
            b'!' => {
                raw_toks.push(MathTok::Bang);
                i += 1;
            }
            b'(' => {
                raw_toks.push(MathTok::LParen);
                i += 1;
            }
            b')' => {
                raw_toks.push(MathTok::RParen);
                i += 1;
            }
            b',' => {
                raw_toks.push(MathTok::Comma);
                i += 1;
            }
            b'0'..=b'9' | b'.' => {
                let start = i;
                let mut seen_dot = b == b'.';
                i += 1;
                while i < bytes.len() {
                    if bytes[i].is_ascii_digit() {
                        i += 1;
                    } else if bytes[i] == b'.' && !seen_dot {
                        seen_dot = true;
                        i += 1;
                    } else {
                        break;
                    }
                }
                if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
                    let exp_start = i;
                    i += 1;
                    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                        i += 1;
                    }
                    let d_start = i;
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                    if i == d_start {
                        i = exp_start;
                    }
                }
                let val: f64 = clean[start..i]
                    .parse()
                    .map_err(|_| format!("invalid number: {}", &clean[start..i]))?;
                raw_toks.push(MathTok::Num(val));
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let start = i;
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = clean[start..i].to_ascii_lowercase();
                if word == "mod" && !matches!(bytes.get(i), Some(b'(')) {
                    raw_toks.push(MathTok::Mod);
                } else {
                    raw_toks.push(MathTok::Ident(word));
                }
            }
            _ => {
                return Err(format!(
                    "invalid character: {}",
                    clean[i..].chars().next().unwrap_or('?')
                ))
            }
        }
    }

    // Insert implicit multiplication tokens where mathematically unambiguous:
    // Num -> Ident | LParen
    // RParen | Bang -> Num | Ident | LParen
    // Constant Ident -> Num | LParen | Ident
    let mut toks = Vec::with_capacity(raw_toks.len() * 2);
    for (idx, tok) in raw_toks.iter().enumerate() {
        if idx > 0 {
            let prev = &raw_toks[idx - 1];
            let prev_ends_val = matches!(prev, MathTok::Num(_) | MathTok::RParen | MathTok::Bang)
                || matches!(prev, MathTok::Ident(id) if matches!(id.as_str(), "pi" | "e" | "tau" | "phi" | "ans"));
            let cur_starts_val =
                matches!(tok, MathTok::Num(_) | MathTok::Ident(_) | MathTok::LParen);
            if prev_ends_val && cur_starts_val {
                toks.push(MathTok::Star);
            }
        }
        toks.push(tok.clone());
    }
    Ok(toks)
}

fn gamma_lanczos(z: f64) -> f64 {
    if z < 0.5 {
        return std::f64::consts::PI / ((std::f64::consts::PI * z).sin() * gamma_lanczos(1.0 - z));
    }
    let z = z - 1.0;
    const P: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let mut x = P[0];
    for (i, &c) in P.iter().enumerate().skip(1) {
        x += c / (z + i as f64);
    }
    let t = z + 7.5;
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(z + 0.5) * (-t).exp() * x
}

fn factorial_f64(x: f64) -> std::result::Result<f64, String> {
    if x < 0.0 && (x - x.round()).abs() < 1e-12 {
        return Err("factorial is undefined for negative integers".to_owned());
    }
    if x > 170.0 {
        return Err("factorial overflows f64 (> 170!)".to_owned());
    }
    if (x - x.round()).abs() < 1e-12 && x >= 0.0 {
        let n = x.round() as u64;
        let mut acc = 1.0_f64;
        for k in 2..=n {
            acc *= k as f64;
        }
        return Ok(acc);
    }
    Ok(gamma_lanczos(x + 1.0))
}

fn comb_npr(n: f64, r: f64, is_comb: bool) -> std::result::Result<f64, String> {
    if n < 0.0 || r < 0.0 || (n - n.round()).abs() > 1e-9 || (r - r.round()).abs() > 1e-9 {
        return Err("ncr/npr requires non-negative integers".to_owned());
    }
    let ni = n.round() as u64;
    let ri = r.round() as u64;
    if ri > ni {
        return Ok(0.0);
    }
    if is_comb {
        let k = ri.min(ni - ri);
        let mut res = 1.0_f64;
        for i in 1..=k {
            res = res * (ni - k + i) as f64 / i as f64;
        }
        Ok(res.round())
    } else {
        let mut res = 1.0_f64;
        for i in 0..ri {
            res *= (ni - i) as f64;
        }
        Ok(res)
    }
}

struct MathParser {
    toks: Vec<MathTok>,
    pos: usize,
    deg: bool,
    ans: f64,
}

impl MathParser {
    fn peek(&self) -> Option<&MathTok> {
        self.toks.get(self.pos)
    }

    fn parse_expr(&mut self, depth: usize) -> std::result::Result<f64, String> {
        if depth > 64 {
            return Err("expression nesting is too deep".to_owned());
        }
        let mut lhs = self.parse_term(depth + 1)?;
        while let Some(op) = self.peek().cloned() {
            match op {
                MathTok::Plus => {
                    self.pos += 1;
                    lhs += self.parse_term(depth + 1)?;
                }
                MathTok::Minus => {
                    self.pos += 1;
                    lhs -= self.parse_term(depth + 1)?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_term(&mut self, depth: usize) -> std::result::Result<f64, String> {
        let mut lhs = self.parse_unary(depth + 1)?;
        while let Some(op) = self.peek().cloned() {
            match op {
                MathTok::Star => {
                    self.pos += 1;
                    lhs *= self.parse_unary(depth + 1)?;
                }
                MathTok::Slash => {
                    self.pos += 1;
                    let rhs = self.parse_unary(depth + 1)?;
                    if rhs == 0.0 {
                        return Err("chia cho 0".to_owned());
                    }
                    lhs /= rhs;
                }
                MathTok::Mod => {
                    self.pos += 1;
                    let rhs = self.parse_unary(depth + 1)?;
                    if rhs == 0.0 {
                        return Err("modulo by zero".to_owned());
                    }
                    lhs = lhs.rem_euclid(rhs);
                }
                MathTok::Percent
                    if matches!(
                        self.toks.get(self.pos + 1),
                        Some(
                            MathTok::Num(_)
                                | MathTok::Ident(_)
                                | MathTok::LParen
                                | MathTok::Plus
                                | MathTok::Minus
                        )
                    ) =>
                {
                    self.pos += 1;
                    let rhs = self.parse_unary(depth + 1)?;
                    if rhs == 0.0 {
                        return Err("modulo by zero".to_owned());
                    }
                    lhs %= rhs;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self, depth: usize) -> std::result::Result<f64, String> {
        match self.peek().cloned() {
            Some(MathTok::Plus) => {
                self.pos += 1;
                self.parse_unary(depth + 1)
            }
            Some(MathTok::Minus) => {
                self.pos += 1;
                Ok(-self.parse_unary(depth + 1)?)
            }
            _ => self.parse_power(depth + 1),
        }
    }

    fn parse_power(&mut self, depth: usize) -> std::result::Result<f64, String> {
        let base = self.parse_postfix(depth + 1)?;
        if matches!(self.peek(), Some(MathTok::Caret)) {
            self.pos += 1;
            let exp = self.parse_unary(depth + 1)?;
            Ok(base.powf(exp))
        } else {
            Ok(base)
        }
    }

    fn parse_postfix(&mut self, depth: usize) -> std::result::Result<f64, String> {
        let mut val = self.parse_primary(depth + 1)?;
        loop {
            match self.peek() {
                Some(MathTok::Bang) => {
                    self.pos += 1;
                    val = factorial_f64(val)?;
                }
                Some(MathTok::Percent)
                    if !matches!(
                        self.toks.get(self.pos + 1),
                        Some(
                            MathTok::Num(_)
                                | MathTok::Ident(_)
                                | MathTok::LParen
                                | MathTok::Plus
                                | MathTok::Minus
                        )
                    ) =>
                {
                    self.pos += 1;
                    val /= 100.0;
                }
                _ => break,
            }
        }
        Ok(val)
    }

    fn parse_primary(&mut self, depth: usize) -> std::result::Result<f64, String> {
        if depth > 64 {
            return Err("expression nesting is too deep".to_owned());
        }
        match self.peek().cloned() {
            Some(MathTok::Num(v)) => {
                self.pos += 1;
                Ok(v)
            }
            Some(MathTok::LParen) => {
                self.pos += 1;
                let v = self.parse_expr(depth + 1)?;
                if !matches!(self.peek(), Some(MathTok::RParen)) {
                    return Err("missing closing parenthesis `)`".to_owned());
                }
                self.pos += 1;
                Ok(v)
            }
            Some(MathTok::Ident(name)) => {
                self.pos += 1;
                if matches!(self.peek(), Some(MathTok::LParen)) {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(MathTok::RParen)) {
                        loop {
                            args.push(self.parse_expr(depth + 1)?);
                            if matches!(self.peek(), Some(MathTok::Comma)) {
                                self.pos += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    if !matches!(self.peek(), Some(MathTok::RParen)) {
                        return Err("missing closing parenthesis `)` for function".to_owned());
                    }
                    self.pos += 1;
                    eval_math_fn(&name, &args, self.deg)
                } else {
                    match name.as_str() {
                        "pi" => Ok(std::f64::consts::PI),
                        "e" => Ok(std::f64::consts::E),
                        "tau" => Ok(std::f64::consts::TAU),
                        "phi" => Ok((1.0 + 5.0_f64.sqrt()) / 2.0),
                        "ans" => Ok(self.ans),
                        _ => Err(format!("unsupported constant: {name}")),
                    }
                }
            }
            _ => Err("missing operand".to_owned()),
        }
    }
}

fn eval_math_fn(name: &str, args: &[f64], deg: bool) -> std::result::Result<f64, String> {
    let one = || -> std::result::Result<f64, String> {
        if args.len() != 1 {
            return Err(format!("function `{name}` requires exactly 1 argument"));
        }
        Ok(args[0])
    };
    let two = || -> std::result::Result<(f64, f64), String> {
        if args.len() != 2 {
            return Err(format!("function `{name}` requires exactly 2 arguments"));
        }
        Ok((args[0], args[1]))
    };
    let to_rad = |a: f64| if deg { a.to_radians() } else { a };
    let from_rad = |a: f64| if deg { a.to_degrees() } else { a };

    match name {
        "sin" => Ok(to_rad(one()?).sin()),
        "cos" => Ok(to_rad(one()?).cos()),
        "tan" => Ok(to_rad(one()?).tan()),
        "asin" => Ok(from_rad(one()?.asin())),
        "acos" => Ok(from_rad(one()?.acos())),
        "atan" => Ok(from_rad(one()?.atan())),
        "sinh" => Ok(one()?.sinh()),
        "cosh" => Ok(one()?.cosh()),
        "tanh" => Ok(one()?.tanh()),
        "sqrt" => Ok(one()?.sqrt()),
        "cbrt" => Ok(one()?.cbrt()),
        "root" => {
            let (x, n) = two()?;
            if n == 0.0 {
                return Err("0th root is undefined".to_owned());
            }
            Ok(x.powf(1.0 / n))
        }
        "abs" => Ok(one()?.abs()),
        "ln" => Ok(one()?.ln()),
        "log" => match args.len() {
            1 => Ok(args[0].log10()),
            2 => Ok(args[0].log(args[1])),
            _ => Err("function `log` requires 1 or 2 arguments".to_owned()),
        },
        "log10" => Ok(one()?.log10()),
        "log2" => Ok(one()?.log2()),
        "exp" => Ok(one()?.exp()),
        "floor" => Ok(one()?.floor()),
        "ceil" => Ok(one()?.ceil()),
        "round" => Ok(one()?.round()),
        "fact" | "factorial" => factorial_f64(one()?),
        "ncr" => {
            let (n, r) = two()?;
            comb_npr(n, r, true)
        }
        "npr" => {
            let (n, r) = two()?;
            comb_npr(n, r, false)
        }
        "mod" => {
            let (a, b) = two()?;
            if b == 0.0 {
                return Err("modulo by zero".to_owned());
            }
            Ok(a.rem_euclid(b))
        }
        "pow" => {
            let (a, b) = two()?;
            Ok(a.powf(b))
        }
        "atan2" => {
            let (a, b) = two()?;
            Ok(from_rad(a.atan2(b)))
        }
        "hypot" => {
            let (a, b) = two()?;
            Ok(a.hypot(b))
        }
        "min" => {
            if args.is_empty() {
                return Err("function `min` requires at least 1 argument".to_owned());
            }
            Ok(args.iter().copied().fold(f64::INFINITY, f64::min))
        }
        "max" => {
            if args.is_empty() {
                return Err("function `max` requires at least 1 argument".to_owned());
            }
            Ok(args.iter().copied().fold(f64::NEG_INFINITY, f64::max))
        }
        _ => Err(format!("unsupported function: {name}")),
    }
}

pub fn run(input: &Value) -> Result<ToolOutput> {
    let expr = str_field(input, &["expression", "expr", "text"])
        .ok_or_else(|| ToolError::field("expression", "missing expression"))?;
    let angle = str_field(input, &["angle", "mode", "unit"])
        .unwrap_or("deg")
        .trim()
        .to_ascii_lowercase();
    let deg = input
        .get("deg")
        .or_else(|| input.get("degrees"))
        .and_then(Value::as_bool)
        .unwrap_or(angle != "rad" && angle != "radian" && angle != "radians");
    let ans = input.get("ans").and_then(Value::as_f64).unwrap_or(0.0);

    let toks = tokenize_math(expr)
        .map_err(|e| ToolError::field("expression", format!("invalid expression: {e}")))?;
    let mut parser = MathParser {
        toks,
        pos: 0,
        deg,
        ans,
    };
    let val = parser
        .parse_expr(0)
        .map_err(|e| ToolError::field("expression", format!("invalid expression: {e}")))?;
    if parser.pos != parser.toks.len() {
        return Err(ToolError::field(
            "expression",
            "unexpected trailing tokens at end of expression",
        ));
    }
    if !val.is_finite() {
        return Err(ToolError::field(
            "expression",
            "result is not a finite number",
        ));
    }
    // Snap near-zero floating noise like sin(180 deg) or cos(90 deg)
    let clean_val = if val.abs() < 1e-14 { 0.0 } else { val };
    Ok(ToolOutput::json(json!({
        "value": clean_val,
        "expression": expr,
        "angle": if deg { "deg" } else { "rad" }
    })))
}
