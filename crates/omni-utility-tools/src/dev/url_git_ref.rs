//! URL tools, Git tools, HTTP/MIME reference tables, hex viewer, chmod, ASCII, BigInt base converter, and UA/KB tools.

use crate::common::*;
use num_bigint::BigInt;
use omni_utility_core::{ErrorCode, ExecuteOptions, Result, ToolError};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

// ---------------------------------------------------------------------------
// URL & Query String & 40+ Tracker Cleaner & Git URL Parser
// ---------------------------------------------------------------------------

const TRACKER_EXACT: &[&str] = &[
    "fbclid",
    "gclid",
    "gclsrc",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "ttclid",
    "twclid",
    "li_fat_id",
    "yclid",
    "ymclid",
    "_ga",
    "_gl",
    "_gac",
    "_ke",
    "mc_cid",
    "mc_eid",
    "igshid",
    "igsh",
    "si",
    "feature",
    "app",
    "ref",
    "ref_src",
    "ref_url",
    "referrer",
    "s",
    "mkt_tok",
    "oly_anon_id",
    "oly_enc_id",
    "vero_id",
    "wickedid",
    "hsctatracking",
    "_hsenc",
    "_hsmi",
    "spm",
    "scm",
    "zarsrc",
    "at_medium",
    "at_campaign",
    "epik",
    "ncid",
    "srsltid",
    "icid",
    "zanpid",
    "wt_mc",
    "pk_campaign",
    "pk_kwd",
    "piwik_campaign",
    "piwik_kwd",
    "mtm_source",
    "mtm_medium",
    "mtm_campaign",
    "hsa_acc",
    "hsa_cam",
    "hsa_grp",
    "hsa_ad",
    "hsa_src",
    "hsa_net",
];

fn is_tracker_param(k: &str, extra: &[String], keep: &[String]) -> bool {
    let kl = k.to_ascii_lowercase();
    if keep.iter().any(|x| x.eq_ignore_ascii_case(&kl)) {
        return false;
    }
    kl.starts_with("utm_")
        || kl.starts_with("mtm_")
        || kl.starts_with("hsa_")
        || TRACKER_EXACT.contains(&kl.as_str())
        || extra.iter().any(|x| x.eq_ignore_ascii_case(&kl))
}

fn parse_url_tolerant(raw: &str) -> Result<url::Url> {
    let trimmed = raw.trim();
    if let Ok(u) = url::Url::parse(trimmed) {
        return Ok(u);
    }
    if !trimmed.contains("://") && trimmed.contains('.') {
        return url::Url::parse(&format!("https://{trimmed}"))
            .map_err(|e| ToolError::field("url", format!("URL không hợp lệ: {e}")));
    }
    Err(ToolError::field("url", "URL không hợp lệ"))
}

fn decode_query_string_raw(raw_q: &str) -> Value {
    let q = raw_q.trim().trim_start_matches('?');
    let mut flat: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut nested = Map::new();

    for (k_cow, v_cow) in url::form_urlencoded::parse(q.as_bytes()) {
        let k = k_cow.into_owned();
        let v = v_cow.into_owned();
        flat.entry(k.clone()).or_default().push(v.clone());

        if let Some(base) = k.strip_suffix("[]") {
            let entry = nested
                .entry(base.to_owned())
                .or_insert_with(|| Value::Array(Vec::new()));
            if let Value::Array(arr) = entry {
                arr.push(Value::String(v));
            }
        } else if let Some((root, rest)) = k.split_once('[') {
            if let Some(sub) = rest.strip_suffix(']') {
                let entry = nested
                    .entry(root.to_owned())
                    .or_insert_with(|| Value::Object(Map::new()));
                if let Value::Object(obj) = entry {
                    obj.insert(sub.to_owned(), Value::String(v));
                }
                continue;
            }
            nested.insert(k, Value::String(v));
        } else {
            match nested.get_mut(&k) {
                None => {
                    nested.insert(k, Value::String(v));
                }
                Some(Value::Array(arr)) => arr.push(Value::String(v)),
                Some(prev) => {
                    let first = prev.take();
                    *prev = Value::Array(vec![first, Value::String(v)]);
                }
            }
        }
    }

    json!({
        "params": flat,
        "nested": nested,
        "count": flat.values().map(Vec::len).sum::<usize>()
    })
}

fn parse_git_url(raw: &str) -> Result<Value> {
    let trimmed = raw.trim();
    // SCP-style SSH URL: git@github.com:org/repo.git or ssh://git@host/org/repo.git
    if !trimmed.contains("://") {
        if let Some((left, path_raw)) = trimmed.split_once(':') {
            let host = left.rsplit_once('@').map_or(left, |(_, h)| h);
            let clean_path = path_raw.trim_start_matches('/').trim_end_matches(".git");
            let segs: Vec<&str> = clean_path.split('/').filter(|s| !s.is_empty()).collect();
            if segs.len() < 2 {
                return Err(ToolError::field("url", "SSH Git URL thiếu owner/repo"));
            }
            let (owner, repo, provider) =
                if host.contains("azure") && segs.len() >= 4 && segs[0] == "v3" {
                    (segs[1].to_owned(), segs[3].to_owned(), "azure-devops")
                } else if host.contains("gitlab") {
                    (
                        segs[..segs.len() - 1].join("/"),
                        segs[segs.len() - 1].to_owned(),
                        "gitlab",
                    )
                } else if host.contains("bitbucket") {
                    (segs[0].to_owned(), segs[1].to_owned(), "bitbucket")
                } else {
                    (segs[0].to_owned(), segs[1].to_owned(), "github")
                };
            let https_url = format!("https://{host}/{owner}/{repo}");
            let ssh_url = format!("git@{host}:{owner}/{repo}.git");
            let api_url = if provider == "github" {
                Some(format!("https://api.github.com/repos/{owner}/{repo}"))
            } else if provider == "gitlab" {
                Some(format!(
                    "https://{host}/api/v4/projects/{}",
                    percent_encoding::utf8_percent_encode(
                        &format!("{owner}/{repo}"),
                        percent_encoding::NON_ALPHANUMERIC
                    )
                ))
            } else {
                None
            };
            return Ok(json!({
                "provider": provider,
                "protocol": "ssh",
                "host": host,
                "owner": owner,
                "repo": repo,
                "segments": segs,
                "https_url": https_url,
                "ssh_url": ssh_url,
                "clone_https": format!("{https_url}.git"),
                "clone_ssh": ssh_url,
                "api_url": api_url
            }));
        }
    }

    let u = parse_url_tolerant(trimmed)?;
    let host = u.host_str().unwrap_or("");
    let raw_segs: Vec<&str> = u.path_segments().map(|s| s.collect()).unwrap_or_default();
    let segs: Vec<String> = raw_segs
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| (*s).to_owned())
        .collect();

    let provider = if host.contains("github") || host == "raw.githubusercontent.com" {
        "github"
    } else if host.contains("gitlab") {
        "gitlab"
    } else if host.contains("bitbucket") {
        "bitbucket"
    } else if host.contains("dev.azure.com") || host.contains("visualstudio.com") {
        "azure-devops"
    } else {
        "git"
    };

    if provider == "azure-devops" {
        // https://dev.azure.com/{org}/{project}/_git/{repo}
        let owner = segs.first().cloned();
        let project = segs.get(1).cloned();
        let repo = segs
            .iter()
            .position(|s| s == "_git")
            .and_then(|i| segs.get(i + 1))
            .map(|r| r.trim_end_matches(".git").to_owned())
            .or_else(|| segs.get(2).map(|r| r.trim_end_matches(".git").to_owned()));
        let clone_https = match (&owner, &project, &repo) {
            (Some(o), Some(p), Some(r)) => Some(format!("https://{host}/{o}/{p}/_git/{r}")),
            _ => None,
        };
        return Ok(json!({
            "provider": provider,
            "protocol": u.scheme(),
            "host": host,
            "owner": owner,
            "project": project,
            "repo": repo,
            "segments": segs,
            "clone_https": clone_https
        }));
    }

    let owner = segs.first().cloned();
    let repo = segs.get(1).map(|r| r.trim_end_matches(".git").to_owned());
    let kind = segs.get(2).cloned();
    let number = segs.get(3).cloned();

    let (https_url, ssh_url, clone_https, api_url, raw_url, jsdelivr_cdn) =
        if let (Some(o), Some(r)) = (&owner, &repo) {
            let web_host = if host == "raw.githubusercontent.com" {
                "github.com"
            } else {
                host
            };
            let base = format!("https://{web_host}/{o}/{r}");
            let ssh = format!("git@{web_host}:{o}/{r}.git");
            let api = if provider == "github" {
                Some(format!("https://api.github.com/repos/{o}/{r}"))
            } else if provider == "gitlab" {
                Some(format!("https://{web_host}/api/v4/projects/{o}%2F{r}"))
            } else {
                None
            };
            let (raw_f, cdn) = if provider == "github"
                && matches!(kind.as_deref(), Some("blob" | "raw"))
                && segs.len() >= 5
            {
                let branch = &segs[3];
                let file_path = segs[4..].join("/");
                (
                    Some(format!(
                        "https://raw.githubusercontent.com/{o}/{r}/{branch}/{file_path}"
                    )),
                    Some(format!(
                        "https://cdn.jsdelivr.net/gh/{o}/{r}@{branch}/{file_path}"
                    )),
                )
            } else if host == "raw.githubusercontent.com" && segs.len() >= 4 {
                let branch = &segs[2];
                let file_path = segs[3..].join("/");
                (
                    Some(trimmed.to_owned()),
                    Some(format!(
                        "https://cdn.jsdelivr.net/gh/{o}/{r}@{branch}/{file_path}"
                    )),
                )
            } else {
                (None, None)
            };
            (
                Some(base.clone()),
                Some(ssh),
                Some(format!("{base}.git")),
                api,
                raw_f,
                cdn,
            )
        } else {
            (None, None, None, None, None, None)
        };

    Ok(json!({
        "provider": provider,
        "protocol": u.scheme(),
        "host": host,
        "owner": owner,
        "repo": repo,
        "kind": kind,
        "number": number,
        "segments": segs,
        "https_url": https_url,
        "ssh_url": ssh_url,
        "clone_https": clone_https,
        "clone_ssh": ssh_url,
        "api_url": api_url,
        "raw_url": raw_url,
        "jsdelivr_cdn": jsdelivr_cdn
    }))
}

pub(super) fn url_tools(slug: &str, input: &Value) -> Result<Value> {
    match slug {
        "doc-query-string" => {
            let raw = str_field(input, &["query", "url", "text"])
                .ok_or_else(|| ToolError::field("query", "thiếu query string hoặc URL"))?;
            let q_part = if let Some((_, after_q)) = raw.split_once('?') {
                after_q.split('#').next().unwrap_or(after_q)
            } else {
                raw.split('#').next().unwrap_or(raw)
            };
            Ok(decode_query_string_raw(q_part))
        }
        "tao-query-string" => {
            let params = input
                .get("params")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let skip_empty = bool_or(input, "skip_empty", false);
            let space_plus = bool_or(input, "space_as_plus", false);
            let replace = bool_or(input, "replace", false);

            let encode_pairs = |pairs: Vec<(String, String)>| -> String {
                if space_plus {
                    let mut ser = url::form_urlencoded::Serializer::new(String::new());
                    for (k, v) in pairs {
                        ser.append_pair(&k, &v);
                    }
                    ser.finish()
                } else {
                    const COMP: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
                        .remove(b'-')
                        .remove(b'_')
                        .remove(b'.')
                        .remove(b'~');
                    pairs
                        .into_iter()
                        .map(|(k, v)| {
                            format!(
                                "{}={}",
                                percent_encoding::utf8_percent_encode(&k, COMP),
                                percent_encoding::utf8_percent_encode(&v, COMP)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("&")
                }
            };

            let mut pairs: Vec<(String, String)> = Vec::new();
            for (k, v) in &params {
                let s = v.as_str().map_or_else(|| v.to_string(), ToOwned::to_owned);
                if skip_empty && s.is_empty() {
                    continue;
                }
                pairs.push((k.clone(), s));
            }

            if let Some(raw_url) = str_field(input, &["url", "base_url", "text"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let mut u = parse_url_tolerant(raw_url)?;
                let mut merged = if replace {
                    Vec::new()
                } else {
                    let new_keys: BTreeSet<&str> = pairs.iter().map(|(k, _)| k.as_str()).collect();
                    u.query_pairs()
                        .filter(|(k, _)| !new_keys.contains(k.as_ref()))
                        .map(|(k, v)| (k.into_owned(), v.into_owned()))
                        .collect()
                };
                merged.extend(pairs);
                let qs = encode_pairs(merged);
                u.set_query(if qs.is_empty() { None } else { Some(&qs) });
                Ok(json!({"url": u.to_string(), "query": qs}))
            } else {
                let qs = encode_pairs(pairs);
                Ok(json!({
                    "query": qs,
                    "url": if qs.is_empty() { String::new() } else { format!("?{qs}") }
                }))
            }
        }
        "xoa-tham-so-utm" => {
            let extra: Vec<String> = input
                .get("extra_params")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let keep_list: Vec<String> = input
                .get("keep_params")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect()
                })
                .unwrap_or_default();

            let clean_one = |raw: &str| -> Result<(String, Vec<String>)> {
                let mut u = parse_url_tolerant(raw)?;
                let mut removed = Vec::new();
                let mut kept = Vec::new();
                for (k, v) in u.query_pairs() {
                    if is_tracker_param(&k, &extra, &keep_list) {
                        removed.push(k.into_owned());
                    } else {
                        kept.push((k.into_owned(), v.into_owned()));
                    }
                }
                u.set_query(None);
                if !kept.is_empty() {
                    let mut q = u.query_pairs_mut();
                    for (k, v) in kept {
                        q.append_pair(&k, &v);
                    }
                }
                Ok((u.to_string(), removed))
            };

            if let Some(arr) = input.get("urls").and_then(Value::as_array) {
                let mut cleaned = Vec::new();
                for item in arr.iter().filter_map(Value::as_str) {
                    let (u, _) = clean_one(item)?;
                    cleaned.push(u);
                }
                return Ok(json!({"urls": cleaned, "count": cleaned.len()}));
            }
            let raw = str_field(input, &["url", "text"])
                .ok_or_else(|| ToolError::field("url", "thiếu URL"))?;
            let (cleaned, removed) = clean_one(raw)?;
            Ok(json!({
                "url": cleaned,
                "removed": removed,
                "removed_count": removed.len()
            }))
        }
        "phan-tich-link-github" => {
            let raw = str_field(input, &["url", "text"])
                .ok_or_else(|| ToolError::field("url", "thiếu URL Git/GitHub"))?;
            parse_git_url(raw)
        }
        _ => {
            // phan-tich-url
            let raw = str_field(input, &["url", "text"])
                .ok_or_else(|| ToolError::field("url", "thiếu URL"))?;
            let u = parse_url_tolerant(raw)?;
            let params: BTreeMap<String, Vec<String>> =
                u.query_pairs().fold(BTreeMap::new(), |mut m, (k, v)| {
                    m.entry(k.into_owned()).or_default().push(v.into_owned());
                    m
                });
            let segs: Vec<&str> = u
                .path_segments()
                .map(|s| s.filter(|p| !p.is_empty()).collect())
                .unwrap_or_default();
            Ok(json!({
                "scheme": u.scheme(),
                "host": u.host_str(),
                "port": u.port(),
                "origin": u.origin().unicode_serialization(),
                "path": u.path(),
                "segments": segs,
                "query": u.query(),
                "params": params,
                "fragment": u.fragment()
            }))
        }
    }
}

// ---------------------------------------------------------------------------
// Git tools (commit, branch, 26 composable .gitignore stacks, 42 git commands)
// ---------------------------------------------------------------------------

fn gitignore_template(stack: &str) -> Option<(&'static str, &'static str)> {
    Some(match stack.trim().to_ascii_lowercase().as_str() {
        "node" | "nodejs" | "npm" | "yarn" | "pnpm" => (
            "Node.js",
            "node_modules/\nnpm-debug.log*\nyarn-debug.log*\nyarn-error.log*\n.pnpm-debug.log*\ndist/\nbuild/\n.env\n.env.local\n.env.*.local\ncoverage/\n.nyc_output/\n",
        ),
        "next" | "nextjs" => (
            "Next.js",
            ".next/\nout/\nnode_modules/\n.vercel/\n*.tsbuildinfo\nnext-env.d.ts\n.env*.local\n",
        ),
        "react" | "vite" => (
            "React / Vite",
            "node_modules/\ndist/\ndist-ssr/\n*.local\n.env*.local\ncoverage/\n",
        ),
        "vue" | "nuxt" => (
            "Vue / Nuxt",
            "node_modules/\ndist/\n.nuxt/\n.output/\n.env*.local\n",
        ),
        "typescript" | "ts" => (
            "TypeScript",
            "dist/\nbuild/\n*.tsbuildinfo\nnode_modules/\n",
        ),
        "rust" | "cargo" => (
            "Rust",
            "target/\n**/*.rs.bk\n*.pdb\nCargo.lock\n.env\n",
        ),
        "python" | "py" => (
            "Python",
            "__pycache__/\n*.py[cod]\n*$py.class\n.Python\n.venv/\nvenv/\nENV/\n.pytest_cache/\n.mypy_cache/\n.ruff_cache/\n*.egg-info/\ndist/\nbuild/\n.env\n",
        ),
        "django" => (
            "Django",
            "*.log\nlocal_settings.py\ndb.sqlite3\ndb.sqlite3-journal\nmedia/\nstaticfiles/\n__pycache__/\n.venv/\n.env\n",
        ),
        "fastapi" | "flask" => (
            "FastAPI / Flask",
            "__pycache__/\n.venv/\ninstance/\n.webassets-cache\n.env\n*.db\n",
        ),
        "go" | "golang" => (
            "Go",
            "*.exe\n*.exe~\n*.dll\n*.so\n*.dylib\n*.test\n*.out\nvendor/\n.env\n",
        ),
        "java" | "maven" | "gradle" => (
            "Java",
            "target/\nbuild/\n.gradle/\n*.class\n*.jar\n*.war\n*.ear\nhs_err_pid*.log\n.idea/\n*.iml\n",
        ),
        "kotlin" => ("Kotlin", "*.class\n*.jar\nbuild/\n.gradle/\n.idea/\n"),
        "flutter" | "dart" => (
            "Flutter / Dart",
            ".dart_tool/\n.flutter-plugins\n.flutter-plugins-dependencies\n.packages\n.pub-cache/\n.pub/\nbuild/\nios/Pods/\nandroid/.gradle/\n",
        ),
        "swift" | "ios" | "xcode" => (
            "Swift / Xcode",
            ".build/\nDerivedData/\n*.xcuserdata\n*.xcworkspace/\nPods/\nCarthage/Build/\n.swiftpm/\n",
        ),
        "android" => (
            "Android",
            "*.apk\n*.aab\n*.ap_\n*.dex\n.gradle/\nbuild/\nlocal.properties\n.cxx/\ncaptures/\n",
        ),
        "php" | "composer" => ("PHP", "vendor/\ncomposer.phar\n.phpunit.result.cache\n.env\n"),
        "laravel" => (
            "Laravel",
            "/node_modules\n/public/build\n/public/hot\n/public/storage\n/storage/*.key\n/vendor\n.env\n.env.backup\n.phpunit.result.cache\n",
        ),
        "ruby" | "rails" => (
            "Ruby / Rails",
            "*.gem\n/.bundle/\n/vendor/bundle\n/log/*\n/tmp/*\n/storage/*\n.env\n",
        ),
        "dotnet" | "csharp" | "c#" => (
            ".NET / C#",
            "bin/\nobj/\n.vs/\n*.user\n*.suo\npackages/\nTestResults/\n",
        ),
        "cpp" | "c++" | "c" | "cmake" => (
            "C / C++",
            "build/\ncmake-build-*/\n*.o\n*.obj\n*.a\n*.lib\n*.so\n*.dylib\n*.exe\n*.out\n",
        ),
        "terraform" | "tf" => (
            "Terraform",
            ".terraform/\n*.tfstate\n*.tfstate.*\ncrash.log\n*.tfvars\noverride.tf\n",
        ),
        "docker" => ("Docker", ".docker/\ndocker-compose.override.yml\n"),
        "macos" | "osx" => (
            "macOS",
            ".DS_Store\n.AppleDouble\n.LSOverride\nIcon\r\n._*\n.Spotlight-V100\n.Trashes\n",
        ),
        "windows" => ("Windows", "Thumbs.db\nehthumbs.db\nDesktop.ini\n$RECYCLE.BIN/\n*.lnk\n"),
        "linux" => ("Linux", "*~\n.fuse_hidden*\n.directory\n.Trash-*\n.nfs*\n"),
        "vscode" => ("VS Code", ".vscode/*\n!.vscode/settings.json\n!.vscode/extensions.json\n"),
        "jetbrains" | "idea" => ("JetBrains", ".idea/\n*.iml\n*.iws\n*.ipr\nout/\n"),
        "vim" => ("Vim", "[._]*.s[a-v][a-z]\n!*.svg\n[._]*.sw[a-p]\n*.un~\nSession.vim\n"),
        "env" | "secrets" => ("Secrets / Env", ".env\n.env.*\n!.env.example\n*.pem\n*.key\n"),
        _ => return None,
    })
}

pub(super) fn git_gitignore(input: &Value) -> Value {
    let mut stacks = Vec::new();
    if let Some(arr) = input.get("stacks").and_then(Value::as_array) {
        for v in arr.iter().filter_map(Value::as_str) {
            stacks.push(v.to_owned());
        }
    } else {
        let raw = str_field(input, &["stack", "stacks", "text"]).unwrap_or("rust");
        for part in raw.split([',', '+', '\n', ' ']) {
            let p = part.trim();
            if !p.is_empty() {
                stacks.push(p.to_owned());
            }
        }
    }
    if stacks.is_empty() {
        stacks.push("rust".to_owned());
    }

    let mut sections = Vec::new();
    let mut matched_stacks = Vec::new();
    let mut unknown = Vec::new();
    let mut seen_lines = BTreeSet::new();

    for st in &stacks {
        if let Some((title, body)) = gitignore_template(st) {
            matched_stacks.push(title);
            let mut lines = vec![format!("# === {title} ===")];
            for line in body.lines() {
                if seen_lines.insert(line.to_owned()) {
                    lines.push(line.to_owned());
                }
            }
            sections.push(lines.join("\n"));
        } else {
            unknown.push(st.clone());
        }
    }

    if sections.is_empty() {
        if let Some((title, body)) = gitignore_template("rust") {
            matched_stacks.push(title);
            sections.push(format!("# === {title} ===\n{}", body.trim_end()));
        }
    }

    let text = format!("{}\n", sections.join("\n\n"));
    json!({
        "text": text,
        "stacks": matched_stacks,
        "unknown": unknown,
        "available_stacks": [
            "node", "nextjs", "react", "vue", "typescript", "rust", "python", "django",
            "fastapi", "go", "java", "kotlin", "flutter", "swift", "android", "php",
            "laravel", "ruby", "dotnet", "cpp", "terraform", "docker", "macos",
            "windows", "linux", "vscode", "jetbrains", "vim", "env"
        ]
    })
}

struct GitCmd {
    command: &'static str,
    category: &'static str,
    desc: &'static str,
    danger: &'static str,
}

const GIT_COMMANDS: &[GitCmd] = &[
    GitCmd {
        command: "git init",
        category: "init",
        desc: "Khởi tạo kho Git mới tại thư mục hiện tại",
        danger: "safe",
    },
    GitCmd {
        command: "git clone <url>",
        category: "init",
        desc: "Sao chép kho lưu trữ từ xa về máy",
        danger: "safe",
    },
    GitCmd {
        command: "git clone --depth 1 <url>",
        category: "init",
        desc: "Clone nông chỉ lấy commit mới nhất",
        danger: "safe",
    },
    GitCmd {
        command: "git status -sb",
        category: "inspect",
        desc: "Xem trạng thái nhánh và thay đổi gọn gàng",
        danger: "safe",
    },
    GitCmd {
        command: "git diff",
        category: "inspect",
        desc: "Xem thay đổi chưa stage trong working tree",
        danger: "safe",
    },
    GitCmd {
        command: "git diff --staged",
        category: "inspect",
        desc: "Xem thay đổi đã stage chuẩn bị commit",
        danger: "safe",
    },
    GitCmd {
        command: "git log --oneline --graph --decorate -20",
        category: "inspect",
        desc: "Xem cây lịch sử 20 commit gần nhất",
        danger: "safe",
    },
    GitCmd {
        command: "git show <commit>",
        category: "inspect",
        desc: "Xem chi tiết diff và metadata của một commit",
        danger: "safe",
    },
    GitCmd {
        command: "git blame <file>",
        category: "inspect",
        desc: "Xem tác giả và commit của từng dòng trong tệp",
        danger: "safe",
    },
    GitCmd {
        command: "git add -p",
        category: "stage",
        desc: "Chọn lọc từng đoạn thay đổi (hunk) để stage",
        danger: "safe",
    },
    GitCmd {
        command: "git add -A",
        category: "stage",
        desc: "Stage toàn bộ thêm, sửa, xóa",
        danger: "safe",
    },
    GitCmd {
        command: "git restore --staged <file>",
        category: "stage",
        desc: "Bỏ stage tệp nhưng giữ nguyên nội dung sửa",
        danger: "safe",
    },
    GitCmd {
        command: "git restore <file>",
        category: "undo",
        desc: "Hoàn tác thay đổi chưa stage trong tệp",
        danger: "caution",
    },
    GitCmd {
        command: "git commit -m \"<msg>\"",
        category: "commit",
        desc: "Tạo commit với thông điệp",
        danger: "safe",
    },
    GitCmd {
        command: "git commit --amend --no-edit",
        category: "commit",
        desc: "Gộp thay đổi mới vào commit gần nhất (giữ message)",
        danger: "caution",
    },
    GitCmd {
        command: "git branch -a",
        category: "branch",
        desc: "Liệt kê tất cả nhánh local và remote",
        danger: "safe",
    },
    GitCmd {
        command: "git switch -c <branch>",
        category: "branch",
        desc: "Tạo và chuyển sang nhánh mới",
        danger: "safe",
    },
    GitCmd {
        command: "git switch <branch>",
        category: "branch",
        desc: "Chuyển sang nhánh có sẵn",
        danger: "safe",
    },
    GitCmd {
        command: "git branch -d <branch>",
        category: "branch",
        desc: "Xóa nhánh đã được merge",
        danger: "safe",
    },
    GitCmd {
        command: "git branch -D <branch>",
        category: "branch",
        desc: "Ép xóa nhánh kể cả chưa merge",
        danger: "destructive",
    },
    GitCmd {
        command: "git merge --no-ff <branch>",
        category: "merge",
        desc: "Merge nhánh và luôn tạo merge commit",
        danger: "safe",
    },
    GitCmd {
        command: "git merge --squash <branch>",
        category: "merge",
        desc: "Gộp toàn bộ commit từ nhánh vào staging",
        danger: "safe",
    },
    GitCmd {
        command: "git rebase main",
        category: "rebase",
        desc: "Đưa các commit hiện tại lên đầu nhánh main",
        danger: "caution",
    },
    GitCmd {
        command: "git rebase -i HEAD~3",
        category: "rebase",
        desc: "Chỉnh sửa/gộp 3 commit gần nhất",
        danger: "caution",
    },
    GitCmd {
        command: "git cherry-pick <commit>",
        category: "merge",
        desc: "Áp dụng riêng một commit từ nhánh khác",
        danger: "safe",
    },
    GitCmd {
        command: "git fetch --prune",
        category: "remote",
        desc: "Cập nhật remote và dọn nhánh đã xóa trên remote",
        danger: "safe",
    },
    GitCmd {
        command: "git pull --rebase",
        category: "remote",
        desc: "Kéo thay đổi từ remote và rebase lịch sử sạch",
        danger: "caution",
    },
    GitCmd {
        command: "git push -u origin <branch>",
        category: "remote",
        desc: "Đẩy nhánh mới và gắn upstream tracking",
        danger: "safe",
    },
    GitCmd {
        command: "git push --force-with-lease",
        category: "remote",
        desc: "Force push an toàn hơn (kiểm tra không ghi đè người khác)",
        danger: "destructive",
    },
    GitCmd {
        command: "git stash push -u -m \"wip\"",
        category: "stash",
        desc: "Cất tạm thay đổi (gồm untracked files)",
        danger: "safe",
    },
    GitCmd {
        command: "git stash list",
        category: "stash",
        desc: "Xem danh sách stash đang lưu",
        danger: "safe",
    },
    GitCmd {
        command: "git stash pop",
        category: "stash",
        desc: "Khôi phục stash gần nhất và xóa khỏi danh sách",
        danger: "safe",
    },
    GitCmd {
        command: "git reset --soft HEAD~1",
        category: "undo",
        desc: "Hủy commit cuối nhưng giữ thay đổi ở trạng thái staged",
        danger: "caution",
    },
    GitCmd {
        command: "git reset --hard HEAD~1",
        category: "undo",
        desc: "Xóa hẳn commit cuối và toàn bộ thay đổi chưa commit",
        danger: "destructive",
    },
    GitCmd {
        command: "git revert <commit>",
        category: "undo",
        desc: "Tạo commit mới đảo ngược an toàn một commit cũ",
        danger: "safe",
    },
    GitCmd {
        command: "git clean -fd",
        category: "undo",
        desc: "Xóa vĩnh viễn tệp và thư mục untracked",
        danger: "destructive",
    },
    GitCmd {
        command: "git reflog",
        category: "undo",
        desc: "Xem nhật ký HEAD để cứu commit/nhánh vừa lỡ reset",
        danger: "safe",
    },
    GitCmd {
        command: "git bisect start",
        category: "debug",
        desc: "Tìm kiếm nhị phân commit gây lỗi",
        danger: "safe",
    },
    GitCmd {
        command: "git tag -a v1.0.0 -m \"Release\"",
        category: "tag",
        desc: "Tạo annotated tag cho phiên bản phát hành",
        danger: "safe",
    },
    GitCmd {
        command: "git worktree add ../wt <branch>",
        category: "branch",
        desc: "Mở đồng thời nhiều nhánh ở các thư mục riêng",
        danger: "safe",
    },
    GitCmd {
        command: "git submodule update --init --recursive",
        category: "remote",
        desc: "Khởi tạo và cập nhật toàn bộ submodule",
        danger: "safe",
    },
    GitCmd {
        command: "git log -S \"<text>\" -p",
        category: "debug",
        desc: "Tìm commit đã thêm hoặc xóa đoạn mã cụ thể",
        danger: "safe",
    },
];

pub(super) fn git_commands(input: &Value) -> Value {
    let q = str_field(input, &["query", "search", "q", "text"])
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let cat = str_field(input, &["category"])
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let items: Vec<Value> = GIT_COMMANDS
        .iter()
        .filter(|g| cat.is_empty() || g.category == cat)
        .filter(|g| {
            q.is_empty()
                || g.command.to_ascii_lowercase().contains(&q)
                || g.desc.to_ascii_lowercase().contains(&q)
                || g.category.contains(&q)
        })
        .map(|g| {
            json!({
                "command": g.command,
                "category": g.category,
                "desc": g.desc,
                "danger": g.danger
            })
        })
        .collect();
    json!({"items": items, "count": items.len()})
}

pub(super) fn git_commit_message(input: &Value) -> Value {
    let kind = str_field(input, &["type", "kind"]).unwrap_or("feat");
    let scope = str_field(input, &["scope"]).unwrap_or("");
    let desc = str_field(input, &["description", "text"]).unwrap_or("");
    let body = str_field(input, &["body"]).unwrap_or("");
    let breaking = bool_or(input, "breaking", false);
    let breaking_desc =
        str_field(input, &["breaking_change", "breaking_description"]).unwrap_or("");
    let issue = str_field(input, &["issue", "closes", "refs"]).unwrap_or("");

    let scope_s = if scope.is_empty() {
        String::new()
    } else {
        format!("({scope})")
    };
    let bang = if breaking || !breaking_desc.is_empty() {
        "!"
    } else {
        ""
    };
    let subject = format!("{kind}{scope_s}{bang}: {desc}");

    let mut parts = vec![subject.clone()];
    if !body.is_empty() {
        parts.push(body.to_owned());
    }
    let mut footers = Vec::new();
    if !breaking_desc.is_empty() {
        footers.push(format!("BREAKING CHANGE: {breaking_desc}"));
    } else if breaking {
        footers.push(format!("BREAKING CHANGE: {desc}"));
    }
    if !issue.is_empty() {
        footers.push(format!("Closes {issue}"));
    }
    if !footers.is_empty() {
        parts.push(footers.join("\n"));
    }
    let full = parts.join("\n\n");
    let git_cmd = format!("git commit -m '{}'", full.replace('\'', "'\\''"));
    json!({
        "message": full,
        "subject": subject,
        "conventional": true,
        "breaking": !bang.is_empty(),
        "command": git_cmd
    })
}

pub(super) fn git_branch_name(input: &Value) -> Value {
    let raw = str_field(input, &["text", "name"]).unwrap_or("");
    let prefix = str_field(input, &["prefix"])
        .unwrap_or("")
        .trim_matches('/');
    let ticket = str_field(input, &["ticket", "issue"]).unwrap_or("").trim();
    let max_len = u64_or(input, "max_length", 100) as usize;
    let slug = crate::text::slug(raw);
    let mut branch = if !ticket.is_empty() && !slug.is_empty() {
        format!("{ticket}-{slug}")
    } else if !ticket.is_empty() {
        ticket.to_owned()
    } else {
        slug
    };
    if !prefix.is_empty() {
        branch = format!("{prefix}/{branch}");
    }
    if max_len > 0 && branch.len() > max_len {
        branch.truncate(max_len);
        branch = branch.trim_end_matches(['-', '/']).to_owned();
    }
    let valid_ref = !branch.is_empty()
        && !branch.contains("..")
        && !branch.ends_with(".lock")
        && !branch.starts_with('/')
        && !branch.ends_with('/')
        && !branch.contains("//");
    json!({
        "branch": branch,
        "valid": valid_ref,
        "command": format!("git switch -c {branch}")
    })
}

// ---------------------------------------------------------------------------
// HTTP Status Codes (63), HTTP Headers (55+), MIME Types (85+ & sniff)
// ---------------------------------------------------------------------------

struct StatusEntry {
    code: u16,
    name: &'static str,
    desc: &'static str,
    group: &'static str,
}

const HTTP_STATUSES: &[StatusEntry] = &[
    StatusEntry {
        code: 100,
        name: "Continue",
        desc: "Tiếp tục gửi phần thân yêu cầu",
        group: "1xx",
    },
    StatusEntry {
        code: 101,
        name: "Switching Protocols",
        desc: "Chuyển đổi giao thức (ví dụ WebSocket)",
        group: "1xx",
    },
    StatusEntry {
        code: 102,
        name: "Processing",
        desc: "Máy chủ đang xử lý yêu cầu (WebDAV)",
        group: "1xx",
    },
    StatusEntry {
        code: 103,
        name: "Early Hints",
        desc: "Gợi ý tải trước tài nguyên qua Link header",
        group: "1xx",
    },
    StatusEntry {
        code: 200,
        name: "OK",
        desc: "Thành công",
        group: "2xx",
    },
    StatusEntry {
        code: 201,
        name: "Created",
        desc: "Đã tạo tài nguyên mới",
        group: "2xx",
    },
    StatusEntry {
        code: 202,
        name: "Accepted",
        desc: "Đã tiếp nhận, xử lý bất đồng bộ",
        group: "2xx",
    },
    StatusEntry {
        code: 203,
        name: "Non-Authoritative Information",
        desc: "Dữ liệu đã qua proxy chỉnh sửa",
        group: "2xx",
    },
    StatusEntry {
        code: 204,
        name: "No Content",
        desc: "Thành công, không có nội dung trả về",
        group: "2xx",
    },
    StatusEntry {
        code: 205,
        name: "Reset Content",
        desc: "Yêu cầu client đặt lại giao diện biểu mẫu",
        group: "2xx",
    },
    StatusEntry {
        code: 206,
        name: "Partial Content",
        desc: "Trả về một phần dữ liệu (Range request)",
        group: "2xx",
    },
    StatusEntry {
        code: 207,
        name: "Multi-Status",
        desc: "Trả về nhiều mã trạng thái (WebDAV)",
        group: "2xx",
    },
    StatusEntry {
        code: 208,
        name: "Already Reported",
        desc: "Đã liệt kê thành viên trước đó",
        group: "2xx",
    },
    StatusEntry {
        code: 226,
        name: "IM Used",
        desc: "Phản hồi áp dụng delta encoding",
        group: "2xx",
    },
    StatusEntry {
        code: 300,
        name: "Multiple Choices",
        desc: "Có nhiều lựa chọn tài nguyên",
        group: "3xx",
    },
    StatusEntry {
        code: 301,
        name: "Moved Permanently",
        desc: "Chuyển hướng vĩnh viễn sang URL mới",
        group: "3xx",
    },
    StatusEntry {
        code: 302,
        name: "Found",
        desc: "Chuyển hướng tạm thời",
        group: "3xx",
    },
    StatusEntry {
        code: 303,
        name: "See Other",
        desc: "Chuyển hướng sang tài nguyên khác bằng GET",
        group: "3xx",
    },
    StatusEntry {
        code: 304,
        name: "Not Modified",
        desc: "Tài nguyên không đổi, dùng bản cache",
        group: "3xx",
    },
    StatusEntry {
        code: 307,
        name: "Temporary Redirect",
        desc: "Chuyển hướng tạm thời giữ nguyên HTTP method",
        group: "3xx",
    },
    StatusEntry {
        code: 308,
        name: "Permanent Redirect",
        desc: "Chuyển hướng vĩnh viễn giữ nguyên HTTP method",
        group: "3xx",
    },
    StatusEntry {
        code: 400,
        name: "Bad Request",
        desc: "Yêu cầu sai cú pháp hoặc tham số",
        group: "4xx",
    },
    StatusEntry {
        code: 401,
        name: "Unauthorized",
        desc: "Chưa xác thực hoặc token không hợp lệ",
        group: "4xx",
    },
    StatusEntry {
        code: 402,
        name: "Payment Required",
        desc: "Yêu cầu thanh toán (dự phòng)",
        group: "4xx",
    },
    StatusEntry {
        code: 403,
        name: "Forbidden",
        desc: "Không có quyền truy cập tài nguyên",
        group: "4xx",
    },
    StatusEntry {
        code: 404,
        name: "Not Found",
        desc: "Không tìm thấy tài nguyên",
        group: "4xx",
    },
    StatusEntry {
        code: 405,
        name: "Method Not Allowed",
        desc: "Phương thức HTTP không được hỗ trợ tại route này",
        group: "4xx",
    },
    StatusEntry {
        code: 406,
        name: "Not Acceptable",
        desc: "Không thể đáp ứng header Accept của client",
        group: "4xx",
    },
    StatusEntry {
        code: 407,
        name: "Proxy Authentication Required",
        desc: "Cần xác thực với máy chủ proxy",
        group: "4xx",
    },
    StatusEntry {
        code: 408,
        name: "Request Timeout",
        desc: "Hết thời gian chờ client gửi yêu cầu",
        group: "4xx",
    },
    StatusEntry {
        code: 409,
        name: "Conflict",
        desc: "Xung đột trạng thái tài nguyên",
        group: "4xx",
    },
    StatusEntry {
        code: 410,
        name: "Gone",
        desc: "Tài nguyên đã bị xóa vĩnh viễn",
        group: "4xx",
    },
    StatusEntry {
        code: 411,
        name: "Length Required",
        desc: "Thiếu header Content-Length",
        group: "4xx",
    },
    StatusEntry {
        code: 412,
        name: "Precondition Failed",
        desc: "Điều kiện tiên quyết (If-Match/ETag) không thỏa",
        group: "4xx",
    },
    StatusEntry {
        code: 413,
        name: "Payload Too Large",
        desc: "Dữ liệu gửi lên vượt giới hạn kích thước",
        group: "4xx",
    },
    StatusEntry {
        code: 414,
        name: "URI Too Long",
        desc: "Đường dẫn URL quá dài",
        group: "4xx",
    },
    StatusEntry {
        code: 415,
        name: "Unsupported Media Type",
        desc: "Content-Type không được hỗ trợ",
        group: "4xx",
    },
    StatusEntry {
        code: 416,
        name: "Range Not Satisfiable",
        desc: "Dải byte trong Range không hợp lệ",
        group: "4xx",
    },
    StatusEntry {
        code: 417,
        name: "Expectation Failed",
        desc: "Không đáp ứng được header Expect",
        group: "4xx",
    },
    StatusEntry {
        code: 418,
        name: "I'm a teapot",
        desc: "Ấm trà từ chối pha cà phê (RFC 2324)",
        group: "4xx",
    },
    StatusEntry {
        code: 421,
        name: "Misdirected Request",
        desc: "Yêu cầu gửi sai máy chủ không có thẩm quyền",
        group: "4xx",
    },
    StatusEntry {
        code: 422,
        name: "Unprocessable Content",
        desc: "Cú pháp đúng nhưng dữ liệu sai ngữ nghĩa/validation",
        group: "4xx",
    },
    StatusEntry {
        code: 423,
        name: "Locked",
        desc: "Tài nguyên đang bị khóa (WebDAV)",
        group: "4xx",
    },
    StatusEntry {
        code: 424,
        name: "Failed Dependency",
        desc: "Thất bại do phụ thuộc thao tác trước đó",
        group: "4xx",
    },
    StatusEntry {
        code: 425,
        name: "Too Early",
        desc: "Từ chối xử lý dữ liệu sớm 0-RTT dễ replay",
        group: "4xx",
    },
    StatusEntry {
        code: 426,
        name: "Upgrade Required",
        desc: "Yêu cầu nâng cấp giao thức",
        group: "4xx",
    },
    StatusEntry {
        code: 428,
        name: "Precondition Required",
        desc: "Máy chủ yêu cầu phải có header điều kiện",
        group: "4xx",
    },
    StatusEntry {
        code: 429,
        name: "Too Many Requests",
        desc: "Vượt giới hạn tốc độ gọi (Rate limit)",
        group: "4xx",
    },
    StatusEntry {
        code: 431,
        name: "Request Header Fields Too Large",
        desc: "Header yêu cầu quá lớn",
        group: "4xx",
    },
    StatusEntry {
        code: 451,
        name: "Unavailable For Legal Reasons",
        desc: "Bị chặn vì lý do pháp lý",
        group: "4xx",
    },
    StatusEntry {
        code: 500,
        name: "Internal Server Error",
        desc: "Lỗi nội bộ máy chủ",
        group: "5xx",
    },
    StatusEntry {
        code: 501,
        name: "Not Implemented",
        desc: "Chức năng/method chưa được hỗ trợ",
        group: "5xx",
    },
    StatusEntry {
        code: 502,
        name: "Bad Gateway",
        desc: "Gateway nhận phản hồi lỗi từ upstream",
        group: "5xx",
    },
    StatusEntry {
        code: 503,
        name: "Service Unavailable",
        desc: "Dịch vụ quá tải hoặc đang bảo trì",
        group: "5xx",
    },
    StatusEntry {
        code: 504,
        name: "Gateway Timeout",
        desc: "Gateway hết thời gian chờ upstream",
        group: "5xx",
    },
    StatusEntry {
        code: 505,
        name: "HTTP Version Not Supported",
        desc: "Phiên bản HTTP không được hỗ trợ",
        group: "5xx",
    },
    StatusEntry {
        code: 506,
        name: "Variant Also Negotiates",
        desc: "Lỗi cấu hình đàm phán nội dung vòng lặp",
        group: "5xx",
    },
    StatusEntry {
        code: 507,
        name: "Insufficient Storage",
        desc: "Máy chủ không đủ dung lượng lưu trữ",
        group: "5xx",
    },
    StatusEntry {
        code: 508,
        name: "Loop Detected",
        desc: "Phát hiện vòng lặp vô hạn (WebDAV)",
        group: "5xx",
    },
    StatusEntry {
        code: 510,
        name: "Not Extended",
        desc: "Cần mở rộng thêm chính sách cho yêu cầu",
        group: "5xx",
    },
    StatusEntry {
        code: 511,
        name: "Network Authentication Required",
        desc: "Cần xác thực mạng (Captive Portal)",
        group: "5xx",
    },
    StatusEntry {
        code: 444,
        name: "Connection Closed Without Response",
        desc: "Nginx đóng kết nối không phản hồi",
        group: "4xx",
    },
    StatusEntry {
        code: 499,
        name: "Client Closed Request",
        desc: "Nginx ghi nhận client tự ngắt kết nối sớm",
        group: "4xx",
    },
];

pub(super) fn http_status_lookup(input: &Value) -> Value {
    if let Some(q) = str_field(input, &["query", "search", "group"]) {
        let ql = q.trim().to_ascii_lowercase();
        let items: Vec<Value> = HTTP_STATUSES
            .iter()
            .filter(|s| {
                ql.is_empty()
                    || s.group == ql
                    || s.code.to_string().contains(&ql)
                    || s.name.to_ascii_lowercase().contains(&ql)
                    || s.desc.to_ascii_lowercase().contains(&ql)
            })
            .map(|s| json!({"code": s.code, "name": s.name, "description": s.desc, "group": s.group}))
            .collect();
        return json!({"items": items, "count": items.len()});
    }
    let code = u64_or(input, "code", 200) as u16;
    if let Some(found) = HTTP_STATUSES.iter().find(|s| s.code == code) {
        json!({"code": found.code, "name": found.name, "description": found.desc, "group": found.group})
    } else {
        let group = match code / 100 {
            1 => "1xx",
            2 => "2xx",
            3 => "3xx",
            4 => "4xx",
            5 => "5xx",
            _ => "other",
        };
        json!({"code": code, "name": "Unknown", "description": "Mã trạng thái không chuẩn hoặc ít gặp", "group": group})
    }
}

struct HttpHeaderEntry {
    name: &'static str,
    direction: &'static str,
    category: &'static str,
    desc: &'static str,
    example: &'static str,
}

const HTTP_HEADERS: &[HttpHeaderEntry] = &[
    HttpHeaderEntry {
        name: "accept",
        direction: "request",
        category: "negotiation",
        desc: "Khai báo kiểu MIME mà client mong muốn nhận",
        example: "Accept: application/json, text/plain;q=0.8",
    },
    HttpHeaderEntry {
        name: "accept-encoding",
        direction: "request",
        category: "negotiation",
        desc: "Các thuật toán nén phản hồi được hỗ trợ",
        example: "Accept-Encoding: gzip, deflate, br, zstd",
    },
    HttpHeaderEntry {
        name: "accept-language",
        direction: "request",
        category: "negotiation",
        desc: "Ngôn ngữ ưu tiên của người dùng",
        example: "Accept-Language: vi-VN,vi;q=0.9,en;q=0.8",
    },
    HttpHeaderEntry {
        name: "accept-ranges",
        direction: "response",
        category: "transfer",
        desc: "Máy chủ hỗ trợ tải từng phần theo byte",
        example: "Accept-Ranges: bytes",
    },
    HttpHeaderEntry {
        name: "access-control-allow-credentials",
        direction: "response",
        category: "cors",
        desc: "Cho phép gửi cookie/credential trong CORS",
        example: "Access-Control-Allow-Credentials: true",
    },
    HttpHeaderEntry {
        name: "access-control-allow-headers",
        direction: "response",
        category: "cors",
        desc: "Danh sách header được phép khi preflight CORS",
        example: "Access-Control-Allow-Headers: Content-Type, Authorization",
    },
    HttpHeaderEntry {
        name: "access-control-allow-methods",
        direction: "response",
        category: "cors",
        desc: "Các phương thức HTTP được phép trong CORS",
        example: "Access-Control-Allow-Methods: GET, POST, PUT, DELETE",
    },
    HttpHeaderEntry {
        name: "access-control-allow-origin",
        direction: "response",
        category: "cors",
        desc: "Origin được phép truy cập tài nguyên (CORS)",
        example: "Access-Control-Allow-Origin: https://example.com",
    },
    HttpHeaderEntry {
        name: "access-control-expose-headers",
        direction: "response",
        category: "cors",
        desc: "Header phản hồi cho phép JS client đọc",
        example: "Access-Control-Expose-Headers: X-Request-Id",
    },
    HttpHeaderEntry {
        name: "access-control-max-age",
        direction: "response",
        category: "cors",
        desc: "Thời gian cache kết quả preflight OPTIONS (giây)",
        example: "Access-Control-Max-Age: 86400",
    },
    HttpHeaderEntry {
        name: "access-control-request-headers",
        direction: "request",
        category: "cors",
        desc: "Trình duyệt hỏi trước header sắp gửi trong preflight",
        example: "Access-Control-Request-Headers: authorization",
    },
    HttpHeaderEntry {
        name: "access-control-request-method",
        direction: "request",
        category: "cors",
        desc: "Trình duyệt hỏi trước method sắp gửi trong preflight",
        example: "Access-Control-Request-Method: DELETE",
    },
    HttpHeaderEntry {
        name: "age",
        direction: "response",
        category: "cache",
        desc: "Số giây phản hồi đã nằm trong proxy/CDN cache",
        example: "Age: 120",
    },
    HttpHeaderEntry {
        name: "allow",
        direction: "response",
        category: "meta",
        desc: "Các HTTP method hợp lệ của tài nguyên",
        example: "Allow: GET, HEAD, OPTIONS",
    },
    HttpHeaderEntry {
        name: "alt-svc",
        direction: "response",
        category: "transport",
        desc: "Quảng bá dịch vụ thay thế như HTTP/3 QUIC",
        example: "Alt-Svc: h3=\":443\"; ma=86400",
    },
    HttpHeaderEntry {
        name: "authorization",
        direction: "request",
        category: "auth",
        desc: "Thông tin xác thực (Bearer JWT, Basic...)",
        example: "Authorization: Bearer eyJ...",
    },
    HttpHeaderEntry {
        name: "cache-control",
        direction: "both",
        category: "cache",
        desc: "Chỉ thị lưu trữ và thời hạn cache cho trình duyệt/CDN",
        example: "Cache-Control: public, max-age=3600, immutable",
    },
    HttpHeaderEntry {
        name: "clear-site-data",
        direction: "response",
        category: "security",
        desc: "Yêu cầu trình duyệt xóa cache/cookies/storage",
        example: "Clear-Site-Data: \"cache\", \"cookies\"",
    },
    HttpHeaderEntry {
        name: "connection",
        direction: "both",
        category: "transport",
        desc: "Quản lý giữ kết nối TCP (keep-alive / close / Upgrade)",
        example: "Connection: keep-alive",
    },
    HttpHeaderEntry {
        name: "content-disposition",
        direction: "response",
        category: "payload",
        desc: "Hiển thị nội tuyến hay tải xuống tệp kèm tên file",
        example: "Content-Disposition: attachment; filename=\"report.pdf\"",
    },
    HttpHeaderEntry {
        name: "content-encoding",
        direction: "both",
        category: "payload",
        desc: "Định dạng nén đang áp dụng cho thân thông điệp",
        example: "Content-Encoding: br",
    },
    HttpHeaderEntry {
        name: "content-language",
        direction: "response",
        category: "payload",
        desc: "Ngôn ngữ tự nhiên của nội dung trả về",
        example: "Content-Language: vi",
    },
    HttpHeaderEntry {
        name: "content-length",
        direction: "both",
        category: "payload",
        desc: "Độ dài phần thân thông điệp tính bằng byte",
        example: "Content-Length: 4096",
    },
    HttpHeaderEntry {
        name: "content-range",
        direction: "response",
        category: "transfer",
        desc: "Vị trí byte của đoạn dữ liệu trong phản hồi 206",
        example: "Content-Range: bytes 0-1023/4096",
    },
    HttpHeaderEntry {
        name: "content-security-policy",
        direction: "response",
        category: "security",
        desc: "Chính sách CSP chống XSS và tải mã ngoài trái phép",
        example: "Content-Security-Policy: default-src 'self'",
    },
    HttpHeaderEntry {
        name: "content-type",
        direction: "both",
        category: "payload",
        desc: "Kiểu MIME và charset của dữ liệu trong body",
        example: "Content-Type: application/json; charset=utf-8",
    },
    HttpHeaderEntry {
        name: "cookie",
        direction: "request",
        category: "auth",
        desc: "Cookie trình duyệt gửi kèm lên máy chủ",
        example: "Cookie: session=abc123; theme=dark",
    },
    HttpHeaderEntry {
        name: "cross-origin-embedder-policy",
        direction: "response",
        category: "security",
        desc: "Kiểm soát nhúng tài nguyên cross-origin (COEP)",
        example: "Cross-Origin-Embedder-Policy: require-corp",
    },
    HttpHeaderEntry {
        name: "cross-origin-opener-policy",
        direction: "response",
        category: "security",
        desc: "Cách ly browsing context group (COOP)",
        example: "Cross-Origin-Opener-Policy: same-origin",
    },
    HttpHeaderEntry {
        name: "date",
        direction: "both",
        category: "meta",
        desc: "Thời điểm tạo thông điệp HTTP theo chuẩn GMT",
        example: "Date: Tue, 15 Dec 2026 12:00:00 GMT",
    },
    HttpHeaderEntry {
        name: "etag",
        direction: "response",
        category: "cache",
        desc: "Mã định danh phiên bản tài nguyên để kiểm tra cache",
        example: "ETag: \"v1-8a4f2c\"",
    },
    HttpHeaderEntry {
        name: "expect",
        direction: "request",
        category: "transfer",
        desc: "Yêu cầu kỳ vọng trước khi gửi body (100-continue)",
        example: "Expect: 100-continue",
    },
    HttpHeaderEntry {
        name: "expires",
        direction: "response",
        category: "cache",
        desc: "Mốc thời gian hết hạn cache (cũ hơn max-age)",
        example: "Expires: Wed, 21 Oct 2026 07:28:00 GMT",
    },
    HttpHeaderEntry {
        name: "forwarded",
        direction: "request",
        category: "proxy",
        desc: "Chuẩn hóa thông tin client gốc qua proxy (RFC 7239)",
        example: "Forwarded: for=203.0.113.1;proto=https",
    },
    HttpHeaderEntry {
        name: "from",
        direction: "request",
        category: "meta",
        desc: "Email liên hệ người vận hành client/bot",
        example: "From: bot@example.com",
    },
    HttpHeaderEntry {
        name: "host",
        direction: "request",
        category: "routing",
        desc: "Tên miền và cổng đích của máy chủ",
        example: "Host: api.example.com",
    },
    HttpHeaderEntry {
        name: "if-match",
        direction: "request",
        category: "cache",
        desc: "Chỉ thực hiện khi ETag hiện tại khớp (chống ghi đè)",
        example: "If-Match: \"v1-8a4f2c\"",
    },
    HttpHeaderEntry {
        name: "if-modified-since",
        direction: "request",
        category: "cache",
        desc: "Chỉ tải mới nếu tệp thay đổi sau mốc thời gian",
        example: "If-Modified-Since: Tue, 15 Dec 2026 00:00:00 GMT",
    },
    HttpHeaderEntry {
        name: "if-none-match",
        direction: "request",
        category: "cache",
        desc: "Trả 304 nếu ETag vẫn khớp bản cache ở client",
        example: "If-None-Match: \"v1-8a4f2c\"",
    },
    HttpHeaderEntry {
        name: "last-modified",
        direction: "response",
        category: "cache",
        desc: "Thời điểm chỉnh sửa cuối cùng của tài nguyên",
        example: "Last-Modified: Mon, 14 Dec 2026 10:00:00 GMT",
    },
    HttpHeaderEntry {
        name: "link",
        direction: "response",
        category: "meta",
        desc: "Liên kết phân trang, canonical hoặc preload",
        example: "Link: </next>; rel=\"next\"",
    },
    HttpHeaderEntry {
        name: "location",
        direction: "response",
        category: "routing",
        desc: "URL đích cho mã chuyển hướng 3xx hoặc 201 Created",
        example: "Location: https://example.com/new",
    },
    HttpHeaderEntry {
        name: "origin",
        direction: "request",
        category: "cors",
        desc: "Scheme + host + port nơi khởi phát yêu cầu",
        example: "Origin: https://example.com",
    },
    HttpHeaderEntry {
        name: "permissions-policy",
        direction: "response",
        category: "security",
        desc: "Giới hạn API phần cứng/trình duyệt (camera, mic...)",
        example: "Permissions-Policy: camera=(), microphone=()",
    },
    HttpHeaderEntry {
        name: "pragma",
        direction: "both",
        category: "cache",
        desc: "Chỉ thị tương thích ngược HTTP/1.0 no-cache",
        example: "Pragma: no-cache",
    },
    HttpHeaderEntry {
        name: "range",
        direction: "request",
        category: "transfer",
        desc: "Yêu cầu tải một đoạn byte (resume/streaming)",
        example: "Range: bytes=0-1048575",
    },
    HttpHeaderEntry {
        name: "referer",
        direction: "request",
        category: "meta",
        desc: "URL trang trước đã dẫn tới yêu cầu hiện tại",
        example: "Referer: https://example.com/",
    },
    HttpHeaderEntry {
        name: "referrer-policy",
        direction: "response",
        category: "security",
        desc: "Kiểm soát mức độ gửi Referer khi chuyển trang",
        example: "Referrer-Policy: strict-origin-when-cross-origin",
    },
    HttpHeaderEntry {
        name: "retry-after",
        direction: "response",
        category: "rate-limit",
        desc: "Thời gian (giây hoặc HTTP date) cần đợi trước khi thử lại",
        example: "Retry-After: 60",
    },
    HttpHeaderEntry {
        name: "server",
        direction: "response",
        category: "meta",
        desc: "Thông tin phần mềm máy chủ hoặc reverse proxy",
        example: "Server: cloudflare",
    },
    HttpHeaderEntry {
        name: "set-cookie",
        direction: "response",
        category: "auth",
        desc: "Máy chủ gán cookie kèm HttpOnly/Secure/SameSite",
        example: "Set-Cookie: sid=xyz; Path=/; HttpOnly; Secure; SameSite=Lax",
    },
    HttpHeaderEntry {
        name: "strict-transport-security",
        direction: "response",
        category: "security",
        desc: "Bắt buộc trình duyệt chỉ truy cập qua HTTPS (HSTS)",
        example: "Strict-Transport-Security: max-age=31536000; includeSubDomains",
    },
    HttpHeaderEntry {
        name: "transfer-encoding",
        direction: "both",
        category: "transfer",
        desc: "Cách truyền tải payload từng đoạn (chunked)",
        example: "Transfer-Encoding: chunked",
    },
    HttpHeaderEntry {
        name: "upgrade",
        direction: "both",
        category: "transport",
        desc: "Yêu cầu nâng cấp kết nối (ví dụ websocket, h2c)",
        example: "Upgrade: websocket",
    },
    HttpHeaderEntry {
        name: "user-agent",
        direction: "request",
        category: "meta",
        desc: "Chuỗi định danh trình duyệt, hệ điều hành hoặc bot",
        example: "User-Agent: Mozilla/5.0 ...",
    },
    HttpHeaderEntry {
        name: "vary",
        direction: "response",
        category: "cache",
        desc: "Các request header ảnh hưởng đến khóa cache CDN",
        example: "Vary: Accept-Encoding, Origin",
    },
    HttpHeaderEntry {
        name: "www-authenticate",
        direction: "response",
        category: "auth",
        desc: "Cơ chế xác thực yêu cầu kèm phản hồi 401",
        example: "WWW-Authenticate: Bearer realm=\"api\"",
    },
    HttpHeaderEntry {
        name: "x-content-type-options",
        direction: "response",
        category: "security",
        desc: "Chặn trình duyệt đoán MIME (MIME sniffing)",
        example: "X-Content-Type-Options: nosniff",
    },
    HttpHeaderEntry {
        name: "x-forwarded-for",
        direction: "request",
        category: "proxy",
        desc: "Chuỗi IP client gốc đi qua các proxy",
        example: "X-Forwarded-For: 203.0.113.10, 10.0.0.1",
    },
    HttpHeaderEntry {
        name: "x-frame-options",
        direction: "response",
        category: "security",
        desc: "Ngăn nhúng trang vào iframe (chống clickjacking)",
        example: "X-Frame-Options: DENY",
    },
    HttpHeaderEntry {
        name: "x-request-id",
        direction: "both",
        category: "tracing",
        desc: "Mã định danh theo dõi yêu cầu phân tán",
        example: "X-Request-Id: 9f1c2e3a-...",
    },
];

pub(super) fn http_header_lookup(input: &Value) -> Value {
    if let Some(q) = str_field(input, &["query", "search"]) {
        let ql = q.trim().to_ascii_lowercase();
        let items: Vec<Value> = HTTP_HEADERS
            .iter()
            .filter(|h| {
                ql.is_empty()
                    || h.name.contains(&ql)
                    || h.category.contains(&ql)
                    || h.direction.contains(&ql)
                    || h.desc.to_ascii_lowercase().contains(&ql)
            })
            .map(|h| {
                json!({
                    "header": h.name,
                    "direction": h.direction,
                    "category": h.category,
                    "description": h.desc,
                    "example": h.example
                })
            })
            .collect();
        return json!({"items": items, "count": items.len()});
    }
    let name = str_field(input, &["header", "name", "text"])
        .unwrap_or("content-type")
        .trim()
        .to_ascii_lowercase();
    if let Some(h) = HTTP_HEADERS.iter().find(|h| h.name == name) {
        json!({
            "header": h.name,
            "direction": h.direction,
            "category": h.category,
            "description": h.desc,
            "example": h.example
        })
    } else {
        json!({
            "header": name,
            "direction": "unknown",
            "category": "custom",
            "description": "Header tùy chỉnh hoặc ít gặp",
            "example": Value::Null
        })
    }
}

const MIME_TABLE: &[(&str, &str, &str)] = &[
    ("png", "image/png", "Ảnh PNG không mất dữ liệu"),
    ("jpg", "image/jpeg", "Ảnh JPEG"),
    ("jpeg", "image/jpeg", "Ảnh JPEG"),
    ("gif", "image/gif", "Ảnh động GIF"),
    ("webp", "image/webp", "Ảnh WebP tối ưu web"),
    ("avif", "image/avif", "Ảnh AVIF thế hệ mới"),
    ("svg", "image/svg+xml", "Đồ họa vector SVG"),
    ("ico", "image/x-icon", "Biểu tượng favicon ICO"),
    ("bmp", "image/bmp", "Ảnh Bitmap BMP"),
    ("tif", "image/tiff", "Ảnh TIFF"),
    ("tiff", "image/tiff", "Ảnh TIFF"),
    ("heic", "image/heic", "Ảnh HEIC Apple"),
    ("heif", "image/heif", "Ảnh HEIF"),
    ("jxl", "image/jxl", "Ảnh JPEG XL"),
    ("psd", "image/vnd.adobe.photoshop", "Tệp Adobe Photoshop"),
    ("pdf", "application/pdf", "Tài liệu PDF"),
    ("txt", "text/plain", "Văn bản thuần"),
    ("log", "text/plain", "Nhật ký hệ thống"),
    ("md", "text/markdown", "Tài liệu Markdown"),
    ("markdown", "text/markdown", "Tài liệu Markdown"),
    ("html", "text/html", "Trang web HTML"),
    ("htm", "text/html", "Trang web HTML"),
    ("css", "text/css", "Bảng định kiểu CSS"),
    ("scss", "text/x-scss", "SCSS stylesheet"),
    ("js", "text/javascript", "Mã nguồn JavaScript"),
    ("mjs", "text/javascript", "ES Module JavaScript"),
    ("cjs", "text/javascript", "CommonJS JavaScript"),
    ("ts", "text/typescript", "Mã nguồn TypeScript"),
    ("tsx", "text/tsx", "TypeScript JSX"),
    ("jsx", "text/jsx", "React JSX"),
    ("json", "application/json", "Dữ liệu JSON"),
    ("jsonld", "application/ld+json", "JSON Linked Data"),
    ("geojson", "application/geo+json", "Dữ liệu địa lý GeoJSON"),
    ("ndjson", "application/x-ndjson", "Newline-delimited JSON"),
    ("xml", "application/xml", "Tài liệu XML"),
    ("yaml", "application/yaml", "Cấu hình YAML"),
    ("yml", "application/yaml", "Cấu hình YAML"),
    ("toml", "application/toml", "Cấu hình TOML"),
    ("ini", "text/plain", "Cấu hình INI"),
    ("csv", "text/csv", "Bảng dữ liệu CSV"),
    ("tsv", "text/tab-separated-values", "Bảng dữ liệu TSV"),
    ("sql", "application/sql", "Truy vấn SQL"),
    ("graphql", "application/graphql", "Schema/Query GraphQL"),
    ("wasm", "application/wasm", "WebAssembly binary"),
    ("zip", "application/zip", "Kho lưu trữ ZIP"),
    ("tar", "application/x-tar", "Kho lưu trữ TAR"),
    ("gz", "application/gzip", "Nén Gzip"),
    ("tgz", "application/gzip", "TAR nén Gzip"),
    ("bz2", "application/x-bzip2", "Nén Bzip2"),
    ("xz", "application/x-xz", "Nén XZ"),
    ("zst", "application/zstd", "Nén Zstandard"),
    ("7z", "application/x-7z-compressed", "Kho lưu trữ 7-Zip"),
    ("rar", "application/vnd.rar", "Kho lưu trữ RAR"),
    ("mp3", "audio/mpeg", "Âm thanh MP3"),
    ("wav", "audio/wav", "Âm thanh WAV PCM"),
    ("ogg", "audio/ogg", "Âm thanh Ogg Vorbis/Opus"),
    ("oga", "audio/ogg", "Âm thanh Ogg"),
    ("opus", "audio/opus", "Âm thanh Opus"),
    ("flac", "audio/flac", "Âm thanh lossless FLAC"),
    ("aac", "audio/aac", "Âm thanh AAC"),
    ("m4a", "audio/mp4", "Âm thanh M4A"),
    ("weba", "audio/webm", "Âm thanh WebM"),
    ("mid", "audio/midi", "Nhạc cụ MIDI"),
    ("mp4", "video/mp4", "Video MP4"),
    ("m4v", "video/mp4", "Video M4V"),
    ("webm", "video/webm", "Video WebM"),
    ("mkv", "video/x-matroska", "Video Matroska MKV"),
    ("mov", "video/quicktime", "Video QuickTime MOV"),
    ("avi", "video/x-msvideo", "Video AVI"),
    ("flv", "video/x-flv", "Video Flash FLV"),
    ("mpeg", "video/mpeg", "Video MPEG"),
    ("ts_vid", "video/mp2t", "MPEG Transport Stream"),
    ("doc", "application/msword", "Microsoft Word (.doc)"),
    (
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "Microsoft Word (.docx)",
    ),
    ("xls", "application/vnd.ms-excel", "Microsoft Excel (.xls)"),
    (
        "xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "Microsoft Excel (.xlsx)",
    ),
    (
        "ppt",
        "application/vnd.ms-powerpoint",
        "Microsoft PowerPoint (.ppt)",
    ),
    (
        "pptx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "Microsoft PowerPoint (.pptx)",
    ),
    (
        "odt",
        "application/vnd.oasis.opendocument.text",
        "OpenDocument Text",
    ),
    (
        "ods",
        "application/vnd.oasis.opendocument.spreadsheet",
        "OpenDocument Spreadsheet",
    ),
    ("epub", "application/epub+zip", "Sách điện tử EPUB"),
    ("rtf", "application/rtf", "Rich Text Format"),
    ("ttf", "font/ttf", "Phông chữ TrueType"),
    ("otf", "font/otf", "Phông chữ OpenType"),
    ("woff", "font/woff", "Phông chữ Web WOFF"),
    ("woff2", "font/woff2", "Phông chữ Web WOFF2"),
    ("eot", "application/vnd.ms-fontobject", "Phông chữ EOT"),
    (
        "apk",
        "application/vnd.android.package-archive",
        "Gói cài đặt Android APK",
    ),
    (
        "exe",
        "application/vnd.microsoft.portable-executable",
        "Tệp thực thi Windows PE",
    ),
    ("dmg", "application/x-apple-diskimage", "Ảnh đĩa macOS DMG"),
    (
        "deb",
        "application/vnd.debian.binary-package",
        "Gói Debian DEB",
    ),
    ("rpm", "application/x-rpm", "Gói RPM"),
    ("sh", "application/x-sh", "Shell script"),
    ("py", "text/x-python", "Mã nguồn Python"),
    ("rs", "text/x-rust", "Mã nguồn Rust"),
    ("go", "text/x-go", "Mã nguồn Go"),
    ("java", "text/x-java-source", "Mã nguồn Java"),
    ("c", "text/x-c", "Mã nguồn C"),
    ("cpp", "text/x-c++src", "Mã nguồn C++"),
    ("ics", "text/calendar", "Lịch iCalendar"),
    ("vcf", "text/vcard", "Danh bạ vCard"),
    ("p12", "application/x-pkcs12", "Chứng thư PKCS#12"),
    ("pem", "application/x-pem-file", "Chứng thư/khóa PEM"),
];

pub(super) fn mime_lookup(input: &Value, opts: &ExecuteOptions) -> Result<Value> {
    if input.get("file_base64").is_some()
        || input.get("data_uri").is_some()
        || input.get("path").is_some()
        || input.get("file").is_some()
    {
        let raw_bytes = bytes(input, opts)?;
        let kind = infer::get(&raw_bytes);
        return Ok(json!({
            "mime": kind.map_or("application/octet-stream", |k| k.mime_type()),
            "ext": kind.map_or("", |k| k.extension()),
            "detected_by": "magic_bytes",
            "bytes": raw_bytes.len()
        }));
    }

    if let Some(q) = str_field(input, &["query", "search"]) {
        let ql = q.trim().to_ascii_lowercase();
        let items: Vec<Value> = MIME_TABLE
            .iter()
            .filter(|(ext, mime, desc)| {
                ql.is_empty()
                    || ext.contains(&ql)
                    || mime.contains(&ql)
                    || desc.to_ascii_lowercase().contains(&ql)
            })
            .map(|(ext, mime, desc)| json!({"ext": ext, "mime": mime, "description": desc}))
            .collect();
        return Ok(json!({"items": items, "count": items.len()}));
    }

    let name = str_field(input, &["mime", "filename", "ext", "text"])
        .unwrap_or("")
        .trim();
    if name.contains('/') {
        // Reverse lookup: MIME -> matching extensions
        let ml = name.to_ascii_lowercase();
        let exts: Vec<&str> = MIME_TABLE
            .iter()
            .filter(|(_, m, _)| *m == ml)
            .map(|(e, _, _)| *e)
            .collect();
        let desc = MIME_TABLE
            .iter()
            .find(|(_, m, _)| *m == ml)
            .map_or("Loại MIME tùy chỉnh", |(_, _, d)| *d);
        return Ok(json!({
            "mime": ml,
            "ext": exts.first().copied().unwrap_or(""),
            "extensions": exts,
            "description": desc
        }));
    }

    let ext = name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .trim_start_matches('.')
        .to_ascii_lowercase();
    if let Some((_, mime, desc)) = MIME_TABLE.iter().find(|(e, _, _)| *e == ext) {
        Ok(json!({"mime": mime, "ext": ext, "description": desc}))
    } else {
        Ok(
            json!({"mime": "application/octet-stream", "ext": ext, "description": "Dữ liệu nhị phân tổng quát"}),
        )
    }
}

// ---------------------------------------------------------------------------
// Hex viewer, chmod, ASCII 0..255, BigInt base converter, UA/Browser/Keyboard
// ---------------------------------------------------------------------------

pub(super) fn hex_viewer(input: &Value, opts: &ExecuteOptions) -> Result<Value> {
    let bytes = match bytes(input, opts) {
        Ok(b) => b,
        Err(e) if e.code == ErrorCode::NetworkDenied || e.code == ErrorCode::TooLarge => {
            return Err(e);
        }
        Err(_) => text(input)?.into_bytes(),
    };
    let offset = (u64_or(input, "offset", 0) as usize).min(bytes.len());
    let limit = (u64_or(input, "limit", bytes.len() as u64) as usize).clamp(1, 65_536);
    let slice = &bytes[offset..bytes.len().min(offset.saturating_add(limit))];

    let mut out = String::new();
    for (i, chunk) in slice.chunks(16).enumerate() {
        let hexs = chunk
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" ");
        let ascii: String = chunk
            .iter()
            .map(|b| {
                if b.is_ascii_graphic() || *b == b' ' {
                    *b as char
                } else {
                    '.'
                }
            })
            .collect();
        out.push_str(&format!(
            "{:08x}  {:<47}  {}\n",
            offset + i * 16,
            hexs,
            ascii
        ));
    }

    let mut inspector = Map::new();
    if !slice.is_empty() {
        inspector.insert("uint8".to_owned(), json!(slice[0]));
        inspector.insert("int8".to_owned(), json!(slice[0] as i8));
        if slice.len() >= 2 {
            inspector.insert(
                "uint16_le".to_owned(),
                json!(u16::from_le_bytes([slice[0], slice[1]])),
            );
            inspector.insert(
                "uint16_be".to_owned(),
                json!(u16::from_be_bytes([slice[0], slice[1]])),
            );
        }
        if slice.len() >= 4 {
            let b4 = [slice[0], slice[1], slice[2], slice[3]];
            inspector.insert("uint32_le".to_owned(), json!(u32::from_le_bytes(b4)));
            inspector.insert("uint32_be".to_owned(), json!(u32::from_be_bytes(b4)));
            let f_le = f32::from_le_bytes(b4);
            if f_le.is_finite() {
                inspector.insert("float32_le".to_owned(), json!(f_le));
            }
        }
    }

    let mut res = json!({
        "text": out,
        "total_bytes": bytes.len(),
        "offset": offset,
        "shown_bytes": slice.len(),
        "inspector": inspector
    });

    if let Some(needle) = str_field(input, &["search"]).filter(|s| !s.is_empty()) {
        let mut hits = Vec::new();
        let needle_bytes = if let Some(hx) = needle.strip_prefix("0x") {
            hex::decode(hx.replace(' ', "")).unwrap_or_else(|_| needle.as_bytes().to_vec())
        } else {
            needle.as_bytes().to_vec()
        };
        if !needle_bytes.is_empty() {
            for pos in bytes
                .windows(needle_bytes.len())
                .enumerate()
                .filter_map(|(i, w)| {
                    if w == needle_bytes.as_slice() {
                        Some(i)
                    } else {
                        None
                    }
                })
                .take(100)
            {
                hits.push(json!({"offset": pos, "hex_offset": format!("0x{pos:08x}")}));
            }
        }
        res["search_hits"] = json!(hits);
    }

    Ok(res)
}

pub(super) fn chmod_calc(input: &Value) -> Result<Value> {
    let raw = str_field(input, &["mode", "text"]).unwrap_or("755").trim();
    if raw.is_empty() {
        return Err(ToolError::field("mode", "thiếu quyền chmod"));
    }

    let octal: u32 = if raw.chars().all(|c| ('0'..='7').contains(&c)) && raw.len() <= 4 {
        let v = u32::from_str_radix(raw, 8)
            .map_err(|_| ToolError::field("mode", "octal không hợp lệ"))?;
        if v > 0o7777 {
            return Err(ToolError::field("mode", "octal vượt quá 7777"));
        }
        v
    } else if raw.contains('=') {
        // Parse `u=rwx,g=rx,o=rx`
        let mut o = 0u32;
        for part in raw.split(',') {
            let (who, perms) = part
                .trim()
                .split_once('=')
                .ok_or_else(|| ToolError::field("mode", "cú pháp chmod không hợp lệ"))?;
            let mut bits = 0u32;
            let mut spec_s = false;
            let mut spec_t = false;
            for ch in perms.chars() {
                match ch {
                    'r' => bits |= 4,
                    'w' => bits |= 2,
                    'x' => bits |= 1,
                    's' => {
                        bits |= 1;
                        spec_s = true;
                    }
                    't' => {
                        bits |= 1;
                        spec_t = true;
                    }
                    '-' => {}
                    _ => return Err(ToolError::field("mode", "ký tự quyền không hợp lệ")),
                }
            }
            for w in who.chars() {
                match w {
                    'u' => {
                        o = (o & !(7 << 6)) | (bits << 6);
                        if spec_s {
                            o |= 0o4000;
                        }
                    }
                    'g' => {
                        o = (o & !(7 << 3)) | (bits << 3);
                        if spec_s {
                            o |= 0o2000;
                        }
                    }
                    'o' => {
                        o = (o & !7) | bits;
                        if spec_t {
                            o |= 0o1000;
                        }
                    }
                    'a' => o = (o & !0o777) | (bits << 6) | (bits << 3) | bits,
                    _ => return Err(ToolError::field("mode", "đối tượng u/g/o/a không hợp lệ")),
                }
            }
        }
        o
    } else {
        // Parse symbolic `rwxr-xr-x` or 10-char `-rwxr-xr-x` / `drwxr-xr-x`
        let sym = if raw.len() == 10
            && matches!(
                raw.chars().next(),
                Some('-' | 'd' | 'l' | 'c' | 'b' | 's' | 'p')
            ) {
            &raw[1..]
        } else {
            raw
        };
        let cs: Vec<char> = sym.chars().collect();
        if cs.len() != 9 {
            return Err(ToolError::field(
                "mode",
                "symbolic chmod phải gồm 9 hoặc 10 ký tự (vd: rwxr-xr-x)",
            ));
        }
        let parse_triad = |t: &[char], is_sticky: bool| -> Result<(u32, bool)> {
            let mut b = 0u32;
            match t[0] {
                'r' => b |= 4,
                '-' => {}
                _ => return Err(ToolError::field("mode", "ký tự đọc phải là r hoặc -")),
            }
            match t[1] {
                'w' => b |= 2,
                '-' => {}
                _ => return Err(ToolError::field("mode", "ký tự ghi phải là w hoặc -")),
            }
            let spec = match (t[2], is_sticky) {
                ('x', _) => {
                    b |= 1;
                    false
                }
                ('-', _) => false,
                ('s', false) => {
                    b |= 1;
                    true
                }
                ('S', false) => true,
                ('t', true) => {
                    b |= 1;
                    true
                }
                ('T', true) => true,
                _ => return Err(ToolError::field("mode", "ký tự thực thi không hợp lệ")),
            };
            Ok((b, spec))
        };
        let (u, suid) = parse_triad(&cs[0..3], false)?;
        let (g, sgid) = parse_triad(&cs[3..6], false)?;
        let (o, sticky) = parse_triad(&cs[6..9], true)?;
        ((u32::from(suid) * 4 + u32::from(sgid) * 2 + u32::from(sticky)) << 9)
            | (u << 6)
            | (g << 3)
            | o
    };

    let special = (octal >> 9) & 7;
    let user = (octal >> 6) & 7;
    let group = (octal >> 3) & 7;
    let other = octal & 7;
    let sym_triad = |bits: u32, special_bit: bool, s_char: char| -> String {
        let r = if bits & 4 != 0 { 'r' } else { '-' };
        let w = if bits & 2 != 0 { 'w' } else { '-' };
        let x = match (bits & 1 != 0, special_bit) {
            (true, true) => s_char,
            (false, true) => s_char.to_ascii_uppercase(),
            (true, false) => 'x',
            (false, false) => '-',
        };
        format!("{r}{w}{x}")
    };
    let s = format!(
        "{}{}{}",
        sym_triad(user, special & 4 != 0, 's'),
        sym_triad(group, special & 2 != 0, 's'),
        sym_triad(other, special & 1 != 0, 't'),
    );
    let oct_str = if special > 0 {
        format!("{octal:04o}")
    } else {
        format!("{octal:03o}")
    };
    let perm_obj = |b: u32| json!({"read": b & 4 != 0, "write": b & 2 != 0, "execute": b & 1 != 0});

    Ok(json!({
        "octal": oct_str,
        "symbolic": s,
        "special": special,
        "suid": special & 4 != 0,
        "sgid": special & 2 != 0,
        "sticky": special & 1 != 0,
        "owner": perm_obj(user),
        "group": perm_obj(group),
        "other": perm_obj(other),
        "command": format!("chmod {oct_str} <file>")
    }))
}

fn ascii_control_name(b: u8) -> Option<(&'static str, &'static str)> {
    Some(match b {
        0 => ("NUL", "Null"),
        1 => ("SOH", "Start of Heading"),
        2 => ("STX", "Start of Text"),
        3 => ("ETX", "End of Text"),
        4 => ("EOT", "End of Transmission"),
        5 => ("ENQ", "Enquiry"),
        6 => ("ACK", "Acknowledge"),
        7 => ("BEL", "Bell"),
        8 => ("BS", "Backspace"),
        9 => ("HT", "Horizontal Tab (\\t)"),
        10 => ("LF", "Line Feed (\\n)"),
        11 => ("VT", "Vertical Tab"),
        12 => ("FF", "Form Feed"),
        13 => ("CR", "Carriage Return (\\r)"),
        14 => ("SO", "Shift Out"),
        15 => ("SI", "Shift In"),
        16 => ("DLE", "Data Link Escape"),
        17 => ("DC1", "Device Control 1"),
        18 => ("DC2", "Device Control 2"),
        19 => ("DC3", "Device Control 3"),
        20 => ("DC4", "Device Control 4"),
        21 => ("NAK", "Negative Acknowledge"),
        22 => ("SYN", "Synchronous Idle"),
        23 => ("ETB", "End of Transmission Block"),
        24 => ("CAN", "Cancel"),
        25 => ("EM", "End of Medium"),
        26 => ("SUB", "Substitute"),
        27 => ("ESC", "Escape"),
        28 => ("FS", "File Separator"),
        29 => ("GS", "Group Separator"),
        30 => ("RS", "Record Separator"),
        31 => ("US", "Unit Separator"),
        32 => ("SPACE", "Space"),
        127 => ("DEL", "Delete"),
        _ => return None,
    })
}

pub(super) fn ascii_table(input: &Value) -> Value {
    let extended = bool_or(input, "extended", false);
    let q = str_field(input, &["query", "search"])
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let max_b: u8 = if extended { 255 } else { 127 };
    let items: Vec<Value> = (0u8..=max_b)
        .filter_map(|b| {
            let category = if b < 32 || b == 127 {
                "control"
            } else if b <= 126 {
                "printable"
            } else {
                "extended"
            };
            let (ch_str, desc) = if let Some((abbr, d)) = ascii_control_name(b) {
                (abbr.to_owned(), d.to_owned())
            } else {
                let c = char::from(b);
                (c.to_string(), format!("Character '{c}'"))
            };
            if !q.is_empty()
                && !b.to_string().contains(&q)
                && !format!("{b:02x}").contains(&q)
                && !ch_str.to_ascii_lowercase().contains(&q)
                && !desc.to_ascii_lowercase().contains(&q)
                && category != q
            {
                return None;
            }
            Some(json!({
                "code": b,
                "hex": format!("{b:02x}"),
                "octal": format!("{b:03o}"),
                "binary": format!("{b:08b}"),
                "html_entity": format!("&#{b};"),
                "char": ch_str,
                "category": category,
                "description": desc
            }))
        })
        .collect();
    json!({"items": items, "count": items.len()})
}

pub(super) fn base_convert(input: &Value) -> Result<Value> {
    let raw = str_field(input, &["value", "number", "text"])
        .unwrap_or("0")
        .trim();
    let from = u64_or(input, "from", 10).clamp(2, 36) as u32;
    let to = u64_or(input, "to", 10).clamp(2, 36) as u32;

    let cleaned = raw
        .strip_prefix("0x")
        .or_else(|| raw.strip_prefix("0X"))
        .filter(|_| from == 16)
        .or_else(|| {
            raw.strip_prefix("0b")
                .or_else(|| raw.strip_prefix("0B"))
                .filter(|_| from == 2)
        })
        .or_else(|| {
            raw.strip_prefix("0o")
                .or_else(|| raw.strip_prefix("0O"))
                .filter(|_| from == 8)
        })
        .unwrap_or(raw);

    let n = BigInt::parse_bytes(cleaned.as_bytes(), from)
        .ok_or_else(|| ToolError::field("value", "số không hợp lệ với hệ cơ số đã chọn"))?;

    let dec_val: Value =
        i64::try_from(&n).map_or_else(|_| Value::String(n.to_str_radix(10)), |v| json!(v));
    Ok(json!({
        "binary": n.to_str_radix(2),
        "octal": n.to_str_radix(8),
        "decimal": dec_val,
        "decimal_str": n.to_str_radix(10),
        "hex": n.to_str_radix(16),
        "base32": n.to_str_radix(32),
        "base36": n.to_str_radix(36),
        "result": n.to_str_radix(to),
        "from": from,
        "to": to
    }))
}

fn extract_ua_version(ua: &str, prefix: &str) -> Option<String> {
    let idx = ua.find(prefix)?;
    let rest = &ua[idx + prefix.len()..];
    let ver: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if ver.is_empty() {
        None
    } else {
        Some(ver)
    }
}

fn parse_ua_details(ua: &str) -> Value {
    let is_bot = [
        "bot",
        "crawl",
        "spider",
        "slurp",
        "curl/",
        "wget/",
        "python-requests",
    ]
    .iter()
    .any(|k| ua.to_ascii_lowercase().contains(k));
    let (browser, version) = if let Some(v) = extract_ua_version(ua, "CocCocBrowser/") {
        ("Cốc Cốc", Some(v))
    } else if let Some(v) = extract_ua_version(ua, "Edg/") {
        ("Edge", Some(v))
    } else if let Some(v) =
        extract_ua_version(ua, "OPR/").or_else(|| extract_ua_version(ua, "Opera/"))
    {
        ("Opera", Some(v))
    } else if let Some(v) = extract_ua_version(ua, "SamsungBrowser/") {
        ("Samsung Internet", Some(v))
    } else if let Some(v) = extract_ua_version(ua, "Chrome/") {
        ("Chrome", Some(v))
    } else if let Some(v) = extract_ua_version(ua, "Firefox/") {
        ("Firefox", Some(v))
    } else if ua.contains("Safari/") {
        ("Safari", extract_ua_version(ua, "Version/"))
    } else if is_bot {
        ("Bot / Crawler", None)
    } else {
        ("Khác", None)
    };

    let os = if ua.contains("Windows") {
        "Windows"
    } else if ua.contains("Android") {
        "Android"
    } else if ua.contains("iPhone") || ua.contains("iPad") || ua.contains("iOS") {
        "iOS"
    } else if ua.contains("Mac OS X") || ua.contains("Macintosh") {
        "macOS"
    } else if ua.contains("Linux") {
        "Linux"
    } else {
        "Khác"
    };

    let engine = if ua.contains("AppleWebKit") {
        if ua.contains("Chrome/") || ua.contains("Edg/") || ua.contains("OPR/") {
            "Blink"
        } else {
            "WebKit"
        }
    } else if ua.contains("Gecko/") {
        "Gecko"
    } else {
        "Unknown"
    };

    let device_type = if is_bot {
        "bot"
    } else if ua.contains("iPad") || ua.contains("Tablet") {
        "tablet"
    } else if ua.contains("Mobile") || ua.contains("iPhone") || ua.contains("Android") {
        "mobile"
    } else {
        "desktop"
    };

    json!({
        "browser": browser,
        "browser_version": version,
        "os": os,
        "engine": engine,
        "device_type": device_type,
        "is_bot": is_bot,
        "mobile": device_type == "mobile" || ua.contains("Mobile")
    })
}

pub(super) fn ua_tools(slug: &str, input: &Value) -> Result<Value> {
    if slug == "thong-tin-trinh-duyet" {
        let ua = str_field(input, &["ua", "user_agent", "text"])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                ToolError::new(
                    ErrorCode::UnsupportedFormat,
                    "server không đọc trực tiếp trình duyệt client; cần truyền `user_agent`",
                )
            })?;
        let mut info = parse_ua_details(ua);
        let os_str = info["os"].as_str().unwrap_or("Khác").to_owned();
        info["platform"] = json!(str_field(input, &["platform"]).unwrap_or(&os_str));
        info["user_agent"] = json!(ua);
        return Ok(info);
    }

    let raw = str_field(input, &["ua", "user_agent", "text"]).unwrap_or("");
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() > 1 {
        let items: Vec<Value> = lines.iter().map(|l| parse_ua_details(l)).collect();
        return Ok(json!({"items": items, "count": items.len()}));
    }
    Ok(parse_ua_details(raw))
}

pub(super) fn keyboard_tool(input: &Value) -> Result<Value> {
    let key = str_field(input, &["key", "code", "key_code"]);
    let code = str_field(input, &["code", "key_code"]).or(key);
    let Some(k) = key.filter(|s| !s.is_empty()) else {
        return Err(ToolError::new(
            ErrorCode::UnsupportedFormat,
            "server không bắt trực tiếp sự kiện bàn phím; cần truyền `key` hoặc `code`",
        ));
    };
    let k_lower = k.to_ascii_lowercase();
    let category = if k_lower.starts_with("arrow")
        || matches!(k_lower.as_str(), "home" | "end" | "pageup" | "pagedown")
    {
        "navigation"
    } else if matches!(
        k_lower.as_str(),
        "shift" | "control" | "ctrl" | "alt" | "meta" | "capslock" | "numlock" | "scrolllock"
    ) {
        "modifier"
    } else if k_lower.starts_with('f') && k_lower[1..].parse::<u8>().is_ok() {
        "function"
    } else if matches!(
        k_lower.as_str(),
        "enter" | "escape" | "esc" | "tab" | "backspace" | "delete" | "insert" | " "
    ) {
        "control"
    } else {
        "character"
    };
    Ok(json!({
        "key": k,
        "code": code.unwrap_or(k),
        "category": category,
        "ctrl": bool_or(input, "ctrl", false),
        "shift": bool_or(input, "shift", false),
        "alt": bool_or(input, "alt", false),
        "meta": bool_or(input, "meta", false)
    }))
}
