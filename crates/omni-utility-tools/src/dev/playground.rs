//! Sandboxed HTML/CSS/JS playground and in-process `boa_engine` JavaScript runner.

use crate::common::*;
use boa_engine::property::Attribute;
use boa_engine::{
    js_str, object::ObjectInitializer, Context, JsString, JsValue, NativeFunction, Source,
};
use omni_utility_core::{Artifact, Result, ToolError, ToolOutput};
use regex::Regex;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::sync::LazyLock;
use std::time::Instant;

static RE_SCRIPT_CLOSE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)</script").expect("regex"));
static RE_STYLE_CLOSE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)</style").expect("regex"));

struct ConsoleSink(RefCell<Vec<(String, String)>>);

fn log_level(level: &str, args: &[JsValue], ctx: &mut Context) -> boa_engine::JsResult<JsValue> {
    let mut parts = Vec::with_capacity(args.len());
    for a in args {
        let s = a.to_string(ctx)?.to_std_string_escaped();
        parts.push(s);
    }
    let msg = parts.join(" ");
    if let Some(sink) = ctx.get_data::<ConsoleSink>() {
        if let Ok(mut buf) = sink.0.try_borrow_mut() {
            if buf.len() < 1000 {
                buf.push((level.to_owned(), msg));
            }
        }
    }
    Ok(JsValue::undefined())
}

fn register_console(ctx: &mut Context) -> boa_engine::JsResult<()> {
    ctx.insert_data(ConsoleSink(RefCell::new(Vec::new())));
    let console = ObjectInitializer::new(ctx)
        .function(
            NativeFunction::from_copy_closure(|_, args, ctx| log_level("log", args, ctx)),
            JsString::from(js_str!("log")),
            0,
        )
        .function(
            NativeFunction::from_copy_closure(|_, args, ctx| log_level("info", args, ctx)),
            JsString::from(js_str!("info")),
            0,
        )
        .function(
            NativeFunction::from_copy_closure(|_, args, ctx| log_level("warn", args, ctx)),
            JsString::from(js_str!("warn")),
            0,
        )
        .function(
            NativeFunction::from_copy_closure(|_, args, ctx| log_level("error", args, ctx)),
            JsString::from(js_str!("error")),
            0,
        )
        .function(
            NativeFunction::from_copy_closure(|_, args, ctx| log_level("debug", args, ctx)),
            JsString::from(js_str!("debug")),
            0,
        )
        .build();
    ctx.register_global_property(js_str!("console"), console, Attribute::all())?;
    // Expose `print(...)` alias for sandboxed snippets.
    ctx.register_global_callable(
        JsString::from(js_str!("print")),
        0,
        NativeFunction::from_copy_closure(|_, args, ctx| log_level("log", args, ctx)),
    )?;
    Ok(())
}

fn js_value_to_json(v: &JsValue, ctx: &mut Context) -> Value {
    if v.is_undefined() {
        return Value::Null;
    }
    if v.is_null() {
        return Value::Null;
    }
    if let Some(b) = v.as_boolean() {
        return json!(b);
    }
    if let Some(i) = v.as_i32() {
        return json!(i);
    }
    if let Some(n) = v.as_number() {
        if n.is_finite() {
            return json!(n);
        }
        return json!(n.to_string());
    }
    if let Some(s) = v.as_string() {
        return json!(s.to_std_string_escaped());
    }
    if let Ok(Some(val)) = v.to_json(ctx) {
        return val;
    }
    let s = v.to_string(ctx).map_or_else(
        |_| "<unprintable>".to_owned(),
        |s| s.to_std_string_escaped(),
    );
    Value::String(s)
}

pub(super) fn run_playground(slug: &str, input: &Value) -> Result<ToolOutput> {
    if slug == "javascript-runner" {
        let code = text(input)?;
        let safe_js = RE_SCRIPT_CLOSE
            .replace_all(&code, "<\\/script")
            .into_owned();
        let html_artifact = format!(
            "<!doctype html><meta charset=utf-8><meta http-equiv=Content-Security-Policy content=\"default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'\"><body><pre id=out></pre><script>{safe_js}</script></body>"
        );

        let loop_limit = u64_or(input, "max_loop_iterations", 1_000_000).clamp(1_000, 10_000_000);
        let recursion_limit = u64_or(input, "max_recursion", 256).clamp(16, 1024) as usize;

        let mut ctx = Context::default();
        ctx.runtime_limits_mut()
            .set_loop_iteration_limit(loop_limit);
        ctx.runtime_limits_mut()
            .set_recursion_limit(recursion_limit);
        ctx.runtime_limits_mut().set_stack_size_limit(4096);
        let _ = register_console(&mut ctx);

        let t0 = Instant::now();
        let eval_res = ctx.eval(Source::from_bytes(code.as_bytes()));
        let elapsed_ms = t0.elapsed().as_millis() as u64;

        let logs: Vec<Value> = ctx
            .get_data::<ConsoleSink>()
            .map(|sink| {
                sink.0
                    .borrow()
                    .iter()
                    .map(|(lvl, msg)| json!({"level": lvl, "message": msg}))
                    .collect()
            })
            .unwrap_or_default();
        let stdout_lines: Vec<String> = ctx
            .get_data::<ConsoleSink>()
            .map(|sink| {
                sink.0
                    .borrow()
                    .iter()
                    .map(|(lvl, msg)| {
                        if lvl == "log" || lvl == "info" {
                            msg.clone()
                        } else {
                            format!("[{lvl}] {msg}")
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();

        let (ok, value, error) = match eval_res {
            Ok(v) => {
                let val_json = js_value_to_json(&v, &mut ctx);
                (true, val_json, Value::Null)
            }
            Err(e) => (false, Value::Null, Value::String(e.to_string())),
        };

        let warnings = if ok {
            vec![]
        } else {
            vec![format!(
                "JS execution error in Boa sandbox: {}",
                error.as_str().unwrap_or("")
            )]
        };

        return Ok(ToolOutput {
            result: json!({
                "ok": ok,
                "engine": "boa",
                "language": "javascript",
                "sandbox": true,
                "result": value,
                "stdout": stdout_lines.join("\n"),
                "logs": logs,
                "error": error,
                "elapsed_ms": elapsed_ms
            }),
            artifacts: vec![Artifact::new(
                "playground.html",
                "text/html; charset=utf-8",
                html_artifact.into_bytes(),
            )],
            warnings,
        });
    }

    // `web-playground`: compose separate `html`, `css`, `js` fields cleanly (or `text` as HTML).
    let has_split =
        input.get("html").is_some() || input.get("css").is_some() || input.get("js").is_some();
    let html_part = str_field(input, &["html"])
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| {
            if has_split {
                String::new()
            } else {
                text_or(input, "")
            }
        });
    if html_part.is_empty() && !has_split {
        return Err(ToolError::field("html", "missing HTML/CSS/JS code"));
    }
    let css_part = str_field(input, &["css"]).unwrap_or("");
    let js_part = str_field(input, &["js", "javascript"]).unwrap_or("");

    let safe_css = RE_STYLE_CLOSE
        .replace_all(css_part, "<\\/style")
        .into_owned();
    let safe_js = RE_SCRIPT_CLOSE
        .replace_all(js_part, "<\\/script")
        .into_owned();
    let scope_id = str_field(input, &["scope"]).unwrap_or("");
    let css_final = if scope_id.is_empty() || safe_css.trim().is_empty() {
        safe_css.clone()
    } else {
        format!("{scope_id} {{ {safe_css} }}")
    };

    let full_doc = format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:;\">\n<style>\n{css_final}\n</style>\n</head>\n<body>\n{html_part}\n<script>\n{safe_js}\n</script>\n</body>\n</html>\n"
    );

    Ok(ToolOutput {
        result: json!({
            "sandbox": true,
            "language": "html-css-js",
            "html": html_part,
            "css": css_final,
            "js": js_part,
            "bytes": full_doc.len(),
            "has_css": !css_part.trim().is_empty(),
            "has_js": !js_part.trim().is_empty()
        }),
        artifacts: vec![Artifact::new(
            "playground.html",
            "text/html; charset=utf-8",
            full_doc.into_bytes(),
        )],
        warnings: vec![],
    })
}
