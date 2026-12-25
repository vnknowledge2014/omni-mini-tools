//! Structured per-tool JSON input schemas, valid enums, compact key summaries,
//! and concrete working example inputs for all 522 Omni Utility tools and 5 meta-ops.

use serde_json::{json, Map, Value};

/// Machine-readable input contract advertised over GAP `Describe`, SDL docstrings,
/// MCP discovery, and `omni-utility describe` / `omni_utility_describe`.
#[derive(Debug, Clone)]
pub struct ToolInputSpec {
    /// JSON Schema object describing the tool's `input` parameter (`properties`, `required`, `enum`).
    pub schema: Value,
    /// Concrete example JSON object matching `schema` (for executable GAP-QL examples).
    pub example_input: Value,
    /// Compact human-readable parameter summary (e.g. `url*, method(GET|POST|...), headers`).
    pub key_summary: String,
    /// Ordered list of top-level input parameter names.
    pub input_keys: Vec<String>,
}

struct PropDef {
    name: &'static str,
    schema: Value,
    required: bool,
    hint: String,
}

fn s_prop(name: &'static str, desc: &str, required: bool) -> PropDef {
    PropDef {
        name,
        schema: json!({ "type": "string", "description": desc }),
        required,
        hint: if required {
            format!("{name}*")
        } else {
            name.to_owned()
        },
    }
}

fn enum_prop(name: &'static str, values: &[&str], desc: &str, required: bool) -> PropDef {
    let vals: Vec<Value> = values.iter().map(|v| json!(v)).collect();
    let label = if required {
        format!("{name}*({})", values.join("|"))
    } else {
        format!("{name}({})", values.join("|"))
    };
    PropDef {
        name,
        schema: json!({ "type": "string", "enum": vals, "description": desc }),
        required,
        hint: label,
    }
}

fn int_enum_prop(name: &'static str, values: &[u64], desc: &str, required: bool) -> PropDef {
    let vals: Vec<Value> = values.iter().map(|v| json!(v)).collect();
    let joined = values
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("|");
    PropDef {
        name,
        schema: json!({ "type": "integer", "enum": vals, "description": desc }),
        required,
        hint: if required {
            format!("{name}*({joined})")
        } else {
            format!("{name}({joined})")
        },
    }
}

fn num_prop(name: &'static str, desc: &str, required: bool) -> PropDef {
    PropDef {
        name,
        schema: json!({ "type": "number", "description": desc }),
        required,
        hint: if required {
            format!("{name}*")
        } else {
            name.to_owned()
        },
    }
}

fn int_prop(name: &'static str, desc: &str, required: bool) -> PropDef {
    PropDef {
        name,
        schema: json!({ "type": "integer", "description": desc }),
        required,
        hint: if required {
            format!("{name}*")
        } else {
            name.to_owned()
        },
    }
}

fn bool_prop(name: &'static str, desc: &str) -> PropDef {
    PropDef {
        name,
        schema: json!({ "type": "boolean", "description": desc }),
        required: false,
        hint: name.to_owned(),
    }
}

fn obj_prop(name: &'static str, desc: &str, required: bool) -> PropDef {
    PropDef {
        name,
        schema: json!({ "type": "object", "additionalProperties": true, "description": desc }),
        required,
        hint: if required {
            format!("{name}*")
        } else {
            name.to_owned()
        },
    }
}

fn arr_prop(name: &'static str, desc: &str, required: bool) -> PropDef {
    PropDef {
        name,
        schema: json!({ "type": "array", "description": desc }),
        required,
        hint: if required {
            format!("{name}*")
        } else {
            name.to_owned()
        },
    }
}

fn any_prop(name: &'static str, desc: &str, required: bool) -> PropDef {
    PropDef {
        name,
        schema: json!({ "description": desc }),
        required,
        hint: if required {
            format!("{name}*")
        } else {
            name.to_owned()
        },
    }
}

fn build_spec(props: Vec<PropDef>, example_input: Value) -> ToolInputSpec {
    let mut properties = Map::new();
    let mut required = Vec::new();
    let mut hints = Vec::new();
    let mut input_keys = Vec::new();
    for p in props {
        properties.insert(p.name.to_owned(), p.schema);
        if p.required {
            required.push(json!(p.name));
        }
        hints.push(p.hint);
        input_keys.push(p.name.to_owned());
    }
    let mut schema = Map::new();
    schema.insert("type".to_owned(), json!("object"));
    schema.insert("properties".to_owned(), Value::Object(properties));
    if !required.is_empty() {
        schema.insert("required".to_owned(), Value::Array(required));
    }
    schema.insert("additionalProperties".to_owned(), json!(true));

    ToolInputSpec {
        schema: Value::Object(schema),
        example_input,
        key_summary: hints.join(", "),
        input_keys,
    }
}

/// Returns the input schema, enum constraints, compact key summary, and working example
/// for any of the 5 `omni_utility_*` meta-operations.
#[must_use]
pub fn meta_input_spec(meta_op: &str) -> ToolInputSpec {
    match meta_op {
        "omni_utility_search" => build_spec(
            vec![
                s_prop(
                    "query",
                    "Search keywords (Vietnamese or ASCII folded)",
                    true,
                ),
                s_prop("category", "Optional catalog category slug filter", false),
                int_prop("limit", "Max hits (1..=50, default 10)", false),
            ],
            json!({ "query": "qr", "limit": 5 }),
        ),
        "omni_utility_describe" => build_spec(
            vec![s_prop(
                "slug",
                "Tool slug (e.g. `word-counter`, `http-request`)",
                true,
            )],
            json!({ "slug": "word-counter" }),
        ),
        "omni_utility_call" => build_spec(
            vec![
                s_prop("slug", "Target non-network tool slug", true),
                obj_prop("input", "Tool input JSON object", false),
                obj_prop(
                    "options",
                    "Optional execution options (`base64`, `locale`)",
                    false,
                ),
            ],
            json!({ "slug": "word-counter", "input": { "text": "xin chào thế giới" } }),
        ),
        "omni_utility_batch" => build_spec(
            vec![
                arr_prop(
                    "calls",
                    "Array of `{ slug, input, options? }` (max 32)",
                    true,
                ),
                bool_prop(
                    "continue_on_error",
                    "Continue remaining calls after an error",
                ),
            ],
            json!({
                "calls": [
                    { "slug": "word-counter", "input": { "text": "xin chào" } },
                    { "slug": "to-uppercase", "input": { "text": "omni utility" } }
                ]
            }),
        ),
        _ => build_spec(
            vec![arr_prop(
                "steps",
                "DAG steps `[{ id, slug, input, depends_on? }]` (max 16, acyclic)",
                true,
            )],
            json!({
                "steps": [
                    { "id": "s1", "slug": "to-uppercase", "input": { "text": "omni utility" } },
                    { "id": "s2", "slug": "word-counter", "depends_on": ["s1"], "input": { "text": "$s1.result.text" } }
                ]
            }),
        ),
    }
}

/// Returns the structured input schema, enum constraints, compact key summary,
/// and concrete example input for any registered Omni Utility tool slug.
#[must_use]
pub fn input_spec(slug: &str) -> ToolInputSpec {
    if let Some(explicit) = explicit_spec(slug) {
        return explicit;
    }
    let module = crate::module_for_slug(slug).unwrap_or("text");
    module_fallback_spec(slug, module)
}

fn explicit_spec(slug: &str) -> Option<ToolInputSpec> {
    let spec = match slug {
        // --- Network (T1 IRREVERSIBLE) ---
        "http-request" => build_spec(
            vec![
                s_prop(
                    "url",
                    "Target HTTPS/HTTP URL (SSRF-guarded by EgressGuard)",
                    true,
                ),
                enum_prop(
                    "method",
                    &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"],
                    "HTTP method (default GET)",
                    false,
                ),
                obj_prop("headers", "Request header key/value map", false),
                s_prop("body", "Optional request body string", false),
                int_prop("timeout_secs", "Request timeout in seconds (1..=30)", false),
                bool_prop(
                    "follow_redirects",
                    "Follow up to 3 redirects (default false)",
                ),
                int_prop("max_redirects", "Max redirects when enabled (0..=3)", false),
            ],
            json!({ "url": "https://example.com", "method": "GET" }),
        ),

        // --- Dev: random / crypto / JWT / keys / formats ---
        "uuid-generator" => build_spec(
            vec![
                enum_prop("version", &["v4", "v7"], "UUID version (default v4)", false),
                int_prop("count", "Number of UUIDs to generate", false),
                bool_prop("uppercase", "Return uppercase UUIDs"),
                bool_prop("hyphens", "Include hyphen separators (default true)"),
            ],
            json!({ "version": "v4", "count": 1 }),
        ),
        "hash-generator" => build_spec(
            vec![
                s_prop("text", "Input text to hash", true),
                enum_prop(
                    "algo",
                    &[
                        "md5", "sha1", "sha256", "sha384", "sha512", "blake3", "crc32", "all",
                    ],
                    "Hash algorithm (default sha256)",
                    false,
                ),
                s_prop("secret", "Optional HMAC secret key", false),
                s_prop("expected", "Optional expected hex digest to verify", false),
            ],
            json!({ "text": "omni utility", "algo": "sha256" }),
        ),
        "keypair-generator" => build_spec(
            vec![enum_prop(
                "alg",
                &["ed25519", "p256", "p384", "rsa"],
                "Asymmetric key algorithm (default ed25519)",
                false,
            )],
            json!({ "alg": "ed25519" }),
        ),
        "rsa-key-generator" => build_spec(
            vec![int_enum_prop(
                "bits",
                &[2048, 3072, 4096],
                "RSA modulus bit length (default 2048)",
                false,
            )],
            json!({ "bits": 2048 }),
        ),
        "ssh-key-generator" => build_spec(
            vec![
                enum_prop(
                    "alg",
                    &["ed25519", "rsa"],
                    "SSH key type (default ed25519)",
                    false,
                ),
                int_enum_prop("bits", &[2048, 3072, 4096], "RSA bits when alg=rsa", false),
                s_prop("comment", "Optional SSH public key comment", false),
            ],
            json!({ "alg": "ed25519", "comment": "user@example.com" }),
        ),
        "jwt-generator" => build_spec(
            vec![
                obj_prop("payload", "JWT claims JSON object", true),
                s_prop("secret", "HMAC signing secret", true),
                enum_prop(
                    "alg",
                    &["HS256", "HS384", "HS512"],
                    "JWT signing algorithm",
                    false,
                ),
                int_prop("exp_secs", "Expiration offset in seconds", false),
            ],
            json!({ "payload": { "sub": "user-1" }, "secret": "example-secret", "alg": "HS256" }),
        ),
        "jwt-decode" | "jwt-security-checker" => build_spec(
            vec![
                s_prop(
                    "token",
                    "JWT token string (with or without Bearer prefix)",
                    true,
                ),
                s_prop("secret", "Optional HMAC secret to verify signature", false),
            ],
            json!({ "token": "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ1MSJ9.abc" }),
        ),
        "totp-generator" => build_spec(
            vec![
                s_prop("secret", "Base32 TOTP secret", true),
                int_prop("digits", "OTP digits (default 6)", false),
                int_prop("period", "Time step in seconds (default 30)", false),
            ],
            json!({ "secret": "JBSWY3DPEHPK3PXP" }),
        ),
        "minify-css" => build_spec(
            vec![
                s_prop("text", "CSS stylesheet source", true),
                enum_prop(
                    "mode",
                    &["minify", "format"],
                    "Minify or pretty-print CSS",
                    false,
                ),
                bool_prop("keep_license", "Preserve `/*! ... */` license comments"),
            ],
            json!({ "text": "body { color: #0f766e; margin: 0px; }", "mode": "minify" }),
        ),
        "format-html" | "minify-html" => build_spec(
            vec![s_prop("text", "HTML markup string", true)],
            json!({ "text": "<div>  <span>Omni Utility</span>  </div>" }),
        ),
        "format-sql" | "minify-sql" => build_spec(
            vec![s_prop("text", "SQL query statement", true)],
            json!({ "text": "select id,name from users where active=1" }),
        ),
        "format-xml" | "validate-xml" => build_spec(
            vec![s_prop("text", "XML document string", true)],
            json!({ "text": "<root><item id=\"1\">ok</item></root>" }),
        ),
        "format-yaml" => build_spec(
            vec![
                s_prop("text", "YAML document string", true),
                int_prop("indent", "Indentation spaces (1..=8, default 2)", false),
                bool_prop("sort_keys", "Sort mapping keys alphabetically"),
            ],
            json!({ "text": "name: omni-utility\nversion: 1" }),
        ),
        "curl-converter"
        | "curl-generator"
        | "fetch-code-generator"
        | "axios-code-generator"
        | "httpie-generator" => build_spec(
            vec![
                s_prop("url", "Target request URL", true),
                enum_prop(
                    "method",
                    &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"],
                    "HTTP method",
                    false,
                ),
                obj_prop("headers", "Optional HTTP headers object", false),
                s_prop("body", "Optional request body", false),
                s_prop("curl", "Optional raw curl command to convert", false),
            ],
            json!({ "url": "https://api.example.com/v1/items", "method": "GET" }),
        ),
        "regex-tester" | "regex-extractor" | "regex-splitter" => build_spec(
            vec![
                s_prop("pattern", "Regular expression pattern", true),
                s_prop("text", "Input text to match", true),
                s_prop("flags", "Optional regex flags (e.g. `i`, `m`, `s`)", false),
            ],
            json!({ "pattern": "[a-z]+", "text": "omni utility 2026" }),
        ),
        "semver-parser" | "compare-semver" => build_spec(
            vec![
                s_prop("version", "SemVer version string", slug == "semver-parser"),
                s_prop(
                    "a",
                    "First SemVer version for comparison",
                    slug == "compare-semver",
                ),
                s_prop(
                    "b",
                    "Second SemVer version for comparison",
                    slug == "compare-semver",
                ),
            ],
            if slug == "compare-semver" {
                json!({ "a": "1.2.3", "b": "2.0.0" })
            } else {
                json!({ "version": "2.0.1" })
            },
        ),
        "cron-explainer" => build_spec(
            vec![s_prop("cron", "Cron expression (5 or 6 fields)", true)],
            json!({ "cron": "*/15 * * * *" }),
        ),
        "cidr-splitter" | "ipv4-subnet-calculator" => build_spec(
            vec![
                s_prop("cidr", "IPv4/IPv6 CIDR block", true),
                int_prop("parts", "Number of subnets (for cidr-splitter)", false),
            ],
            json!({ "cidr": "192.168.1.0/24", "parts": 4 }),
        ),
        "ip-range-to-cidr" => build_spec(
            vec![
                s_prop("start", "Start IPv4 address", true),
                s_prop("end", "End IPv4 address", true),
            ],
            json!({ "start": "192.168.1.0", "end": "192.168.1.255" }),
        ),
        "number-base-converter" => build_spec(
            vec![
                s_prop("value", "Input numeric string", true),
                int_enum_prop("from", &[2, 8, 10, 16], "Source radix", false),
                int_enum_prop("to", &[2, 8, 10, 16], "Target radix", false),
            ],
            json!({ "value": "255", "from": 10, "to": 16 }),
        ),
        "chmod-calculator" => build_spec(
            vec![s_prop(
                "mode",
                "Octal or symbolic chmod mode (e.g. 755)",
                true,
            )],
            json!({ "mode": "755" }),
        ),
        "http-status-lookup" => build_spec(
            vec![int_prop(
                "code",
                "HTTP status code (e.g. 200, 404, 503)",
                true,
            )],
            json!({ "code": 404 }),
        ),
        "http-header-lookup" => build_spec(
            vec![s_prop("header", "HTTP header name", true)],
            json!({ "header": "content-type" }),
        ),
        "javascript-runner" | "web-playground" => build_spec(
            vec![s_prop(
                "text",
                "Sandboxed JavaScript snippet (boa_engine)",
                true,
            )],
            json!({ "text": "console.log(1 + 2)" }),
        ),

        // --- Text ---
        "word-counter" | "to-uppercase" | "to-lowercase" | "url-slug-generator"
        | "base64-encode" | "base64-decode" | "base32-encode" | "giai-ma-base32"
        | "extract-emails" | "markdown-to-html" | "html-to-markdown" => build_spec(
            vec![s_prop("text", "Input text", true)],
            match slug {
                "base64-decode" => json!({ "text": "T21uaSBVdGlsaXR5" }),
                "giai-ma-base32" => json!({ "text": "JBSWY3DP" }),
                "extract-emails" => {
                    json!({ "text": "Contact user@example.com or help@example.org" })
                }
                "markdown-to-html" => json!({ "text": "# Hello\n\nOmni **Utility**" }),
                "html-to-markdown" => json!({ "text": "<h1>Hello</h1><p>Omni</p>" }),
                _ => json!({ "text": "Xin chào Omni Utility" }),
            },
        ),
        "encrypt-text" | "decrypt-text" => build_spec(
            vec![
                s_prop(
                    "text",
                    "Plaintext (encrypt) or `OMNIU1.` ciphertext (decrypt)",
                    true,
                ),
                s_prop("password", "Passphrase for AES-GCM + PBKDF2", true),
            ],
            json!({ "text": "Xin chào", "password": "example-password" }),
        ),
        "compare-text" | "compare-markdown" | "text-diff" => build_spec(
            vec![
                s_prop("left", "Original text", true),
                s_prop("right", "Modified text", true),
            ],
            json!({ "left": "line 1\nline 2", "right": "line 1\nline 3" }),
        ),

        // --- Data ---
        "format-json" => build_spec(
            vec![
                any_prop("text", "JSON string or value", true),
                int_prop("indent", "Indentation width (0..=16, default 2)", false),
                bool_prop("sort_keys", "Sort object keys recursively"),
            ],
            json!({ "text": "{\"a\":1,\"b\":2}", "indent": 2 }),
        ),
        "minify-json" => build_spec(
            vec![
                any_prop("text", "JSON string to minify", true),
                bool_prop("validate", "Validate JSON syntax before minifying"),
            ],
            json!({ "text": "{\n  \"a\": 1,\n  \"b\": 2\n}" }),
        ),
        "yaml-json-converter" => build_spec(
            vec![
                s_prop("text", "JSON or YAML document text", true),
                enum_prop(
                    "to",
                    &["yaml", "json"],
                    "Target format (auto-detected if omitted)",
                    false,
                ),
            ],
            json!({ "text": "{\"app\":\"omni-utility\",\"count\":2}", "to": "yaml" }),
        ),
        "json-schema-validator" => build_spec(
            vec![
                enum_prop(
                    "mode",
                    &["validate", "generate"],
                    "Validate payload against schema or generate Draft 2020-12 schema",
                    false,
                ),
                any_prop("json", "Target JSON payload", true),
                obj_prop(
                    "schema",
                    "JSON Schema object (required for mode=validate)",
                    false,
                ),
            ],
            json!({ "mode": "generate", "json": { "id": 1, "name": "omni" } }),
        ),
        "jsonpath-query" => build_spec(
            vec![
                any_prop("json", "JSON document", true),
                s_prop("path", "JSONPath query (e.g. `$.items[*].name`)", true),
            ],
            json!({ "json": { "items": [{ "name": "alpha" }] }, "path": "$.items[*].name" }),
        ),
        "compare-json" => build_spec(
            vec![
                any_prop("left", "First JSON value", true),
                any_prop("right", "Second JSON value", true),
            ],
            json!({ "left": { "a": 1 }, "right": { "a": 2 } }),
        ),
        "csv-to-json" | "csv-to-tsv" | "csv-to-sql" => build_spec(
            vec![
                s_prop("text", "CSV text content", true),
                s_prop(
                    "delimiter",
                    "Optional column delimiter (default `,`)",
                    false,
                ),
            ],
            json!({ "text": "id,name\n1,Alpha\n2,Beta" }),
        ),
        "json-to-csv" | "json-to-sql" | "json-to-typescript" => build_spec(
            vec![
                any_prop("json", "JSON array or object (or string in `text`)", true),
                s_prop(
                    "root_name",
                    "Root TypeScript interface name (for json-to-typescript)",
                    false,
                ),
            ],
            json!({ "json": [{ "id": 1, "name": "Alpha" }] }),
        ),

        // --- File / QR / Barcode / Archive ---
        "qr-generator" => build_spec(
            vec![
                s_prop("text", "QR payload text or URL", true),
                int_prop("size", "Output image size in px", false),
                enum_prop("format", &["png", "svg"], "Output format", false),
            ],
            json!({ "text": "https://example.com", "size": 256 }),
        ),
        "pro-qr-generator" => build_spec(
            vec![
                enum_prop(
                    "preset",
                    &[
                        "adobe-classic",
                        "adobe-modern",
                        "adobe-dots",
                        "adobe-elegant",
                        "neon-gradient",
                        "ocean-wave",
                        "sunset-brand",
                        "luxury-gold",
                        "minimal-card",
                        "cafe-menu",
                        "corporate-badge",
                        "dark-mode",
                    ],
                    "1-click curated studio preset",
                    false,
                ),
                enum_prop(
                    "payload_type",
                    &[
                        "url", "text", "wifi", "vcard", "mecard", "email", "phone", "sms",
                        "whatsapp", "geo", "event", "epc", "vietqr", "crypto",
                    ],
                    "Structured QR payload type",
                    false,
                ),
                s_prop("url", "Target URL (supports utm_* query builder)", false),
                s_prop("text", "Plain text or fallback QR payload", false),
                enum_prop(
                    "dot_style",
                    &[
                        "square",
                        "dots",
                        "rounded",
                        "extra-rounded",
                        "classy",
                        "classy-rounded",
                        "diamond",
                        "star",
                        "fluid",
                    ],
                    "Data module dot shape",
                    false,
                ),
                enum_prop(
                    "marker_border",
                    &[
                        "square",
                        "rounded",
                        "extra-rounded",
                        "circle",
                        "leaf",
                        "leaf-alt",
                        "shield",
                    ],
                    "Finder outer border shape",
                    false,
                ),
                enum_prop(
                    "marker_center",
                    &[
                        "square", "rounded", "circle", "diamond", "star", "leaf", "heart",
                    ],
                    "Finder inner eyeball shape",
                    false,
                ),
                s_prop("dark", "Foreground hex color", false),
                s_prop("light", "Background hex color", false),
                enum_prop(
                    "gradient_type",
                    &["none", "linear", "radial"],
                    "SVG gradient fill mode",
                    false,
                ),
                s_prop("gradient_colors", "Array of 2-4 hex gradient stops", false),
                s_prop("transparent", "Transparent background (true/false)", false),
                enum_prop(
                    "logo_icon",
                    &[
                        "link",
                        "wifi",
                        "vcard",
                        "email",
                        "phone",
                        "whatsapp",
                        "youtube",
                        "instagram",
                        "facebook",
                        "x",
                        "linkedin",
                        "tiktok",
                        "calendar",
                        "location",
                        "cart",
                        "gift",
                        "star",
                        "check",
                    ],
                    "Built-in crisp center SVG icon",
                    false,
                ),
                s_prop(
                    "logo_base64",
                    "Custom center PNG/JPG/WebP/SVG logo (base64)",
                    false,
                ),
                s_prop(
                    "logo_path",
                    "Local logo path (requires allow_fs=true)",
                    false,
                ),
                enum_prop(
                    "logo_shape",
                    &["rounded", "circle", "square", "none"],
                    "Center logo badge shape",
                    false,
                ),
                enum_prop(
                    "frame",
                    &[
                        "none",
                        "bottom-banner",
                        "top-banner",
                        "pill-bottom",
                        "pill-top",
                        "tooltip-bottom",
                        "card",
                        "ribbon",
                    ],
                    "CTA frame template",
                    false,
                ),
                s_prop(
                    "frame_text",
                    "CTA frame text (UTF-8 Vietnamese supported)",
                    false,
                ),
                enum_prop(
                    "ec_level",
                    &["L", "M", "Q", "H"],
                    "Error correction level",
                    false,
                ),
                int_prop("size", "Output width in pixels (128..=4096)", false),
                enum_prop(
                    "formats",
                    &["svg", "png", "jpg", "webp", "pdf", "eps", "all"],
                    "Export formats array or comma string",
                    false,
                ),
            ],
            json!({
                "url": "https://infiniteagentlabs.com",
                "preset": "adobe-modern",
                "dot_style": "fluid",
                "marker_border": "leaf",
                "marker_center": "circle",
                "logo_icon": "star",
                "frame": "bottom-banner",
                "frame_text": "QUÉT MÃ",
                "formats": ["png", "svg"]
            }),
        ),
        "vietqr" => build_spec(
            vec![
                s_prop("bank_bin", "NAPAS bank BIN (e.g. `970436` for VCB)", false),
                s_prop(
                    "bank_code",
                    "Short bank code (e.g. `VCB`, `MB`, `TCB`)",
                    false,
                ),
                s_prop("account", "Beneficiary bank account number", true),
                s_prop("amount", "Optional transfer amount in VND", false),
                s_prop("message", "Optional transfer description", false),
            ],
            json!({ "bank_code": "VCB", "account": "0123456789", "amount": "50000", "message": "Thanh toan" }),
        ),
        "barcode-generator" | "ean-barcode-generator" | "upc-barcode-generator" => build_spec(
            vec![
                s_prop("text", "Barcode payload text/digits", true),
                enum_prop(
                    "format",
                    &[
                        "CODE128",
                        "CODE39",
                        "CODE93",
                        "ITF",
                        "EAN13",
                        "EAN8",
                        "UPCA",
                        "UPCE",
                        "CODABAR",
                        "PDF417",
                        "AZTEC",
                        "DATAMATRIX",
                    ],
                    "Barcode symbology",
                    false,
                ),
            ],
            match slug {
                "ean-barcode-generator" => json!({ "text": "4006381333931", "format": "EAN13" }),
                "upc-barcode-generator" => json!({ "text": "036000291452", "format": "UPCA" }),
                _ => json!({ "text": "OMNI-2026", "format": "CODE128" }),
            },
        ),
        "create-zip" => build_spec(
            vec![arr_prop(
                "files",
                "Array of `{ name, file_base64 }` entries",
                true,
            )],
            json!({ "files": [{ "name": "hello.txt", "file_base64": "aGVsbG8=" }] }),
        ),
        "extract-zip" | "list-zip-contents" => build_spec(
            vec![
                s_prop("file_base64", "Base64-encoded ZIP archive", true),
                s_prop("password", "Optional ZIP decryption password", false),
            ],
            json!({ "file_base64": "<base64-zip>" }),
        ),
        "encrypt-file" | "decrypt-file" => build_spec(
            vec![
                s_prop(
                    "file_base64",
                    "Base64-encoded input file (`.omnienc` for decrypt)",
                    true,
                ),
                s_prop(
                    "filename",
                    "Original filename (stored inside `.omnienc` header)",
                    false,
                ),
                s_prop("password", "Encryption/decryption password", true),
            ],
            json!({ "file_base64": "aGVsbG8=", "filename": "note.txt", "password": "example-password" }),
        ),

        // --- Image ---
        "convert-image-format" => build_spec(
            vec![
                s_prop(
                    "file_base64",
                    "Base64-encoded source image (or `svg` string)",
                    true,
                ),
                enum_prop(
                    "to",
                    &[
                        "png", "jpg", "jpeg", "webp", "bmp", "gif", "ico", "tiff", "tif",
                    ],
                    "Target output image format",
                    true,
                ),
                int_prop("quality", "Quality for lossy formats (1..=100)", false),
                bool_prop("lossless", "Enable lossless mode for WebP"),
            ],
            json!({ "file_base64": "<base64-image>", "to": "webp", "quality": 85 }),
        ),
        "placeholder-image-generator" => build_spec(
            vec![
                int_prop("width", "Image width in pixels", false),
                int_prop("height", "Image height in pixels", false),
                s_prop("text", "Optional centered label text", false),
                s_prop("background", "Background hex color", false),
            ],
            json!({ "width": 128, "height": 96, "text": "Omni Utility" }),
        ),
        "resize-image" | "crop-image" => build_spec(
            vec![
                s_prop("file_base64", "Base64-encoded source image", true),
                int_prop("width", "Target width in pixels", false),
                int_prop("height", "Target height in pixels", false),
                int_prop("x", "Crop left offset (for crop-image)", false),
                int_prop("y", "Crop top offset (for crop-image)", false),
            ],
            json!({ "file_base64": "<base64-image>", "width": 256, "height": 256 }),
        ),
        "rotate-image" | "flip-image" => build_spec(
            vec![
                s_prop("file_base64", "Base64-encoded source image", true),
                num_prop(
                    "angle",
                    "Rotation angle in degrees (for rotate-image)",
                    false,
                ),
                enum_prop(
                    "direction",
                    &["horizontal", "vertical"],
                    "Flip axis (for flip-image)",
                    false,
                ),
            ],
            json!({ "file_base64": "<base64-image>", "angle": 90 }),
        ),

        // --- PDF ---
        "merge-pdf" => build_spec(
            vec![arr_prop(
                "files",
                "Array of `{ name, file_base64 }` PDF files",
                true,
            )],
            json!({ "files": [{ "name": "a.pdf", "file_base64": "<base64-pdf>" }] }),
        ),
        "protect-pdf" | "unlock-pdf" | "restrict-pdf-permissions" | "change-pdf-password" => {
            build_spec(
                vec![
                    s_prop("file_base64", "Base64-encoded PDF document", true),
                    s_prop("password", "PDF user/owner password", true),
                    s_prop(
                        "new_password",
                        "New password (for change-pdf-password)",
                        slug == "change-pdf-password",
                    ),
                ],
                json!({ "file_base64": "<base64-pdf>", "password": "example-password" }),
            )
        }
        "text-to-pdf" => build_spec(
            vec![
                s_prop("text", "UTF-8/Vietnamese text content", true),
                s_prop("title", "Optional document title", false),
            ],
            json!({ "text": "Xin chào Omni Utility PDF" }),
        ),
        "pdf-to-png" | "pdf-to-jpg" | "pdf-to-webp" | "snapshot-pdf-page" => build_spec(
            vec![
                s_prop("file_base64", "Base64-encoded PDF document", true),
                int_prop("dpi", "Render DPI (default 150)", false),
                arr_prop("pages", "Optional 1-based page numbers", false),
            ],
            json!({ "file_base64": "<base64-pdf>", "dpi": 150, "pages": [1] }),
        ),

        // --- Calc ---
        "gross-net-salary-calculator" => build_spec(
            vec![
                num_prop(
                    "gross",
                    "Monthly gross salary in VND (for gross_to_net)",
                    false,
                ),
                num_prop("net", "Monthly net salary in VND (for net_to_gross)", false),
                enum_prop(
                    "mode",
                    &["gross_to_net", "net_to_gross"],
                    "Conversion direction",
                    false,
                ),
                int_prop("dependents", "Number of tax dependents", false),
                int_enum_prop(
                    "region",
                    &[1, 2, 3, 4],
                    "Vietnam minimum wage region (1..=4)",
                    false,
                ),
                enum_prop(
                    "regime",
                    &["2025", "2026"],
                    "Vietnam PIT tax regime year",
                    false,
                ),
            ],
            json!({ "gross": 30000000, "dependents": 1, "region": 1, "regime": "2026" }),
        ),
        "length-converter" => build_spec(
            vec![
                num_prop("value", "Numeric value to convert", true),
                enum_prop(
                    "from",
                    &["mm", "cm", "m", "km", "in", "ft", "yd", "mi"],
                    "Source unit",
                    true,
                ),
                enum_prop(
                    "to",
                    &["mm", "cm", "m", "km", "in", "ft", "yd", "mi"],
                    "Target unit",
                    true,
                ),
            ],
            json!({ "value": 10, "from": "m", "to": "cm" }),
        ),
        "mass-converter" => build_spec(
            vec![
                num_prop("value", "Numeric value to convert", true),
                enum_prop(
                    "from",
                    &["mg", "g", "kg", "t", "oz", "lb"],
                    "Source unit",
                    true,
                ),
                enum_prop(
                    "to",
                    &["mg", "g", "kg", "t", "oz", "lb"],
                    "Target unit",
                    true,
                ),
            ],
            json!({ "value": 2, "from": "kg", "to": "g" }),
        ),
        "area-converter" => build_spec(
            vec![
                num_prop("value", "Numeric value to convert", true),
                enum_prop(
                    "from",
                    &["mm2", "cm2", "m2", "ha", "km2", "sao", "mau"],
                    "Source unit",
                    true,
                ),
                enum_prop(
                    "to",
                    &["mm2", "cm2", "m2", "ha", "km2", "sao", "mau"],
                    "Target unit",
                    true,
                ),
            ],
            json!({ "value": 1, "from": "m2", "to": "cm2" }),
        ),
        "volume-converter" => build_spec(
            vec![
                num_prop("value", "Numeric value to convert", true),
                enum_prop("from", &["ml", "l", "m3", "gal"], "Source unit", true),
                enum_prop("to", &["ml", "l", "m3", "gal"], "Target unit", true),
            ],
            json!({ "value": 1, "from": "l", "to": "ml" }),
        ),
        "speed-converter" => build_spec(
            vec![
                num_prop("value", "Numeric value to convert", true),
                enum_prop("from", &["mps", "kmh", "mph", "knot"], "Source unit", true),
                enum_prop("to", &["mps", "kmh", "mph", "knot"], "Target unit", true),
            ],
            json!({ "value": 36, "from": "kmh", "to": "mps" }),
        ),
        "temperature-converter" => build_spec(
            vec![
                num_prop("value", "Temperature value", true),
                enum_prop("from", &["c", "f", "k"], "Source scale", true),
                enum_prop("to", &["c", "f", "k"], "Target scale", true),
            ],
            json!({ "value": 100, "from": "c", "to": "f" }),
        ),
        "data-size-converter" => build_spec(
            vec![
                num_prop("value", "Data size value", true),
                enum_prop(
                    "from",
                    &["b", "kb", "mb", "gb", "tb", "kib", "mib", "gib", "tib"],
                    "Source unit",
                    true,
                ),
                enum_prop(
                    "to",
                    &["b", "kb", "mb", "gb", "tb", "kib", "mib", "gib", "tib"],
                    "Target unit",
                    true,
                ),
            ],
            json!({ "value": 10, "from": "mib", "to": "mb" }),
        ),

        // --- Media ---
        "audio-info" | "audio-waveform-image" | "audio-spectrogram" => build_spec(
            vec![s_prop(
                "file_base64",
                "Base64-encoded audio file (WAV/MP3/FLAC/OGG/AAC)",
                true,
            )],
            json!({ "file_base64": "<base64-wav>" }),
        ),
        "xem-thong-tin-video"
        | "chuyen-dinh-dang-video"
        | "cat-video"
        | "nen-video"
        | "tach-am-thanh-tu-video" => build_spec(
            vec![
                s_prop(
                    "file_base64",
                    "Base64-encoded video file (MP4/MKV/WebM)",
                    true,
                ),
                s_prop("format", "Optional target output format", false),
                num_prop("start", "Start timestamp in seconds (for cat-video)", false),
                num_prop("duration", "Duration in seconds (for cat-video)", false),
            ],
            json!({ "file_base64": "<base64-mp4>" }),
        ),

        _ => return None,
    };
    Some(spec)
}

fn module_fallback_spec(slug: &str, module: &str) -> ToolInputSpec {
    // Common cross-module patterns derived from exact handler conventions.
    if slug.starts_with("compare-") || slug == "text-diff" {
        return build_spec(
            vec![
                any_prop("left", "First input value or base64 payload", true),
                any_prop("right", "Second input value or base64 payload", true),
            ],
            json!({ "left": "a", "right": "b" }),
        );
    }
    if slug.starts_with("merge-") || slug.starts_with("batch-") || slug == "images-to-pdf" {
        return build_spec(
            vec![arr_prop(
                "files",
                "Array of `{ name, file_base64 }` items",
                true,
            )],
            json!({ "files": [{ "name": "input.bin", "file_base64": "<base64>" }] }),
        );
    }

    match module {
        "image" => build_spec(
            vec![
                s_prop("file_base64", "Base64-encoded input image", true),
                int_prop("width", "Optional width in pixels", false),
                int_prop("height", "Optional height in pixels", false),
                int_prop("quality", "Optional quality (1..=100)", false),
                s_prop("color", "Optional hex color parameter", false),
            ],
            json!({ "file_base64": "<base64-image>" }),
        ),
        "pdf" => build_spec(
            vec![
                s_prop("file_base64", "Base64-encoded PDF document", true),
                arr_prop("pages", "Optional 1-based page numbers", false),
                s_prop("text", "Optional text/stamp/watermark payload", false),
                s_prop("password", "Optional PDF password", false),
            ],
            json!({ "file_base64": "<base64-pdf>" }),
        ),
        "media" => build_spec(
            vec![
                s_prop("file_base64", "Base64-encoded audio/video buffer", false),
                arr_prop("frames", "Optional base64 PNG frames array", false),
                num_prop("frequency", "Optional tone frequency in Hz", false),
                num_prop("duration", "Optional duration in seconds", false),
            ],
            json!({ "file_base64": "<base64-media>" }),
        ),
        "file" => build_spec(
            vec![
                s_prop("file_base64", "Base64-encoded file payload", false),
                s_prop(
                    "text",
                    "Text payload (for QR/barcode/password tools)",
                    false,
                ),
                s_prop("password", "Optional passphrase/password", false),
                int_prop("count", "Optional output count", false),
            ],
            json!({ "text": "omni-utility" }),
        ),
        "data" => {
            if slug.contains("csv") || slug.contains("tsv") {
                build_spec(
                    vec![
                        s_prop("text", "CSV/TSV input string (or `csv` field)", true),
                        s_prop("delimiter", "Optional delimiter character", false),
                    ],
                    json!({ "text": "name,value\nAlpha,1\nBeta,2" }),
                )
            } else if slug.contains("statistics")
                || slug.contains("percentile")
                || slug.contains("standard-deviation")
            {
                build_spec(
                    vec![s_prop(
                        "numbers",
                        "Space/comma-separated numeric series",
                        true,
                    )],
                    json!({ "numbers": "1 2 3 4 5" }),
                )
            } else {
                build_spec(
                    vec![
                        any_prop("json", "JSON document or string (alias: `text`)", true),
                        int_prop("limit", "Optional item/row limit", false),
                    ],
                    json!({ "json": { "a": 1, "b": 2 } }),
                )
            }
        }
        "design" => build_spec(
            vec![
                s_prop("color", "CSS/hex color (e.g. `#0f766e`)", false),
                s_prop("foreground", "Foreground hex color", false),
                s_prop("background", "Background hex color", false),
                s_prop("svg", "Optional SVG markup", false),
                s_prop("text", "Optional CSS/text input", false),
            ],
            json!({ "color": "#0f766e" }),
        ),
        "business" => build_spec(
            vec![
                arr_prop("items", "Line items `[{ name, qty, price }]`", true),
                s_prop("seller", "Optional seller/company name", false),
                s_prop("buyer", "Optional buyer/client name", false),
                s_prop("currency", "Currency code (e.g. `VND`, `USD`)", false),
                s_prop("note", "Optional footer note", false),
            ],
            json!({
                "items": [{ "name": "Dịch vụ phần mềm", "qty": 1, "price": 1000000 }],
                "currency": "VND"
            }),
        ),
        "calc" => build_spec(
            vec![
                num_prop("value", "Primary numeric input", false),
                num_prop("amount", "Monetary amount (for finance/tax tools)", false),
                num_prop("rate", "Annual/percentage rate", false),
                s_prop(
                    "date",
                    "ISO date (`YYYY-MM-DD`, for date/time tools)",
                    false,
                ),
                s_prop("text", "Optional expression or numeric text", false),
            ],
            json!({ "value": 100 }),
        ),
        "dev" => build_spec(
            vec![
                s_prop("text", "Primary string/code/token input", false),
                s_prop("url", "Optional URL input", false),
                s_prop("ip", "Optional IP/CIDR input", false),
                int_prop("length", "Optional length/count parameter", false),
            ],
            json!({ "text": "omni-utility" }),
        ),
        _ => build_spec(
            vec![
                s_prop("text", "Primary UTF-8 text input", true),
                s_prop("mode", "Optional transformation mode", false),
            ],
            json!({ "text": "Xin chào Omni Utility" }),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use omni_utility_core::ExecuteOptions;

    #[test]
    fn all_522_tools_and_5_meta_ops_have_non_empty_schemas() {
        for slug in omni_utility_core::registry().keys() {
            let spec = input_spec(slug);
            assert_eq!(spec.schema["type"], "object", "schema type for {slug}");
            assert!(
                spec.schema["properties"]
                    .as_object()
                    .is_some_and(|p| !p.is_empty()),
                "empty properties for {slug}"
            );
            assert!(!spec.key_summary.is_empty(), "empty key_summary for {slug}");
            assert!(!spec.input_keys.is_empty(), "empty input_keys for {slug}");
            assert!(
                spec.example_input.is_object(),
                "non-object example for {slug}"
            );
        }

        for op in [
            "omni_utility_search",
            "omni_utility_describe",
            "omni_utility_call",
            "omni_utility_batch",
            "omni_utility_task",
        ] {
            let spec = meta_input_spec(op);
            assert_eq!(spec.schema["type"], "object", "schema type for {op}");
            assert!(
                spec.schema["properties"]
                    .as_object()
                    .is_some_and(|p| !p.is_empty()),
                "empty properties for {op}"
            );
            assert!(!spec.key_summary.is_empty(), "empty key_summary for {op}");
        }
    }

    #[test]
    fn enum_tools_expose_valid_enum_arrays() {
        for (slug, field) in [
            ("http-request", "method"),
            ("uuid-generator", "version"),
            ("hash-generator", "algo"),
            ("convert-image-format", "to"),
            ("yaml-json-converter", "to"),
            ("gross-net-salary-calculator", "regime"),
            ("keypair-generator", "alg"),
            ("barcode-generator", "format"),
        ] {
            let spec = input_spec(slug);
            let vals = spec.schema["properties"][field]["enum"]
                .as_array()
                .unwrap_or_else(|| panic!("missing enum for {slug}.{field}: {}", spec.schema));
            assert!(!vals.is_empty(), "empty enum for {slug}.{field}");
        }
    }

    #[test]
    fn representative_example_inputs_execute_cleanly() {
        let opts = ExecuteOptions::default();
        for slug in [
            "word-counter",
            "to-uppercase",
            "url-slug-generator",
            "base64-encode",
            "base64-decode",
            "extract-emails",
            "markdown-to-html",
            "format-json",
            "minify-json",
            "yaml-json-converter",
            "json-schema-validator",
            "jsonpath-query",
            "compare-json",
            "csv-to-json",
            "json-to-csv",
            "minify-css",
            "minify-html",
            "format-sql",
            "format-xml",
            "hash-generator",
            "uuid-generator",
            "keypair-generator",
            "cidr-splitter",
            "cron-explainer",
            "chmod-calculator",
            "gross-net-salary-calculator",
            "length-converter",
            "temperature-converter",
            "qr-generator",
            "vietqr",
            "barcode-generator",
            "placeholder-image-generator",
            "text-to-pdf",
        ] {
            let spec = input_spec(slug);
            let out = crate::execute(slug, &spec.example_input, &opts);
            assert!(
                out.is_ok(),
                "example_input failed for {slug} ({:?}): {:?}",
                spec.example_input,
                out.err()
            );
        }
    }
}
