use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "omni-utility-cli-test-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn short(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
            % 1_000_000;
        let path = std::env::temp_dir().join(format!("{name}{}-{}", std::process::id(), nanos));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

struct ChildGuard {
    child: Option<Child>,
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn omni_utility_bin() -> &'static str {
    env!("CARGO_BIN_EXE_omni-utility")
}

#[test]
fn list_utility_and_business_categories_both_include_vietqr() {
    for category in ["utilities", "business"] {
        let out = Command::new(omni_utility_bin())
            .args(["list", "--category", category, "--json"])
            .output()
            .expect("run omni-utility list");
        assert!(
            out.status.success(),
            "list --category {category} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let items: Vec<serde_json::Value> =
            serde_json::from_slice(&out.stdout).expect("valid JSON list");
        assert!(
            items.iter().any(|item| item["slug"] == "vietqr"),
            "expected `vietqr` under category `{category}`"
        );
    }
}

#[test]
fn describe_word_count_tool_returns_catalog_metadata() {
    let out = Command::new(omni_utility_bin())
        .args(["describe", "word-counter"])
        .output()
        .expect("run omni-utility describe");
    assert!(
        out.status.success(),
        "describe failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let meta: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("describe outputs JSON");
    assert_eq!(meta["slug"], "word-counter");
    assert_eq!(meta["category"], "text");
    assert!(
        meta["input_schema"].is_object(),
        "missing input_schema: {meta}"
    );
    assert!(
        meta["example_input"].is_object(),
        "missing example_input: {meta}"
    );
    assert!(
        meta["gapql_example"]
            .as_str()
            .is_some_and(|s| s.contains("word_counter(")),
        "missing gapql_example: {meta}"
    );
    assert_eq!(meta["gap"]["branch"], "omni_utility_text");
    assert_eq!(meta["gap"]["requires_approval"], false);
}

#[test]
fn cli_approvals_list_and_ask_via_gap_no_daemon() {
    let home = TempDir::new("approvals-ask-gap");
    let app_out = Command::new(omni_utility_bin())
        .args(["approvals", "list", "--no-daemon"])
        .env("HOME", home.path())
        .output()
        .expect("run omni-utility approvals list --no-daemon");
    assert!(
        app_out.status.success(),
        "approvals list --no-daemon failed: {}",
        String::from_utf8_lossy(&app_out.stderr)
    );
    let app_val: serde_json::Value =
        serde_json::from_slice(&app_out.stdout).expect("valid approvals JSON");
    assert!(
        app_val["pendingApprovals"].is_array(),
        "expected pendingApprovals array: {app_val}"
    );

    let ask_out = Command::new(omni_utility_bin())
        .args([
            "ask",
            "--via-gap",
            "--no-daemon",
            "đếm từ trong: xin chào thế giới",
        ])
        .env("HOME", home.path())
        .output()
        .expect("run omni-utility ask --via-gap --no-daemon");
    assert!(
        ask_out.status.success(),
        "ask --via-gap --no-daemon failed: {}",
        String::from_utf8_lossy(&ask_out.stderr)
    );
    let ask_val: serde_json::Value =
        serde_json::from_slice(&ask_out.stdout).expect("valid ask --via-gap JSON");
    assert_eq!(ask_val["via"], "gap", "{ask_val}");
    assert_eq!(ask_val["route"]["slug"], "word-counter", "{ask_val}");
    assert_eq!(
        ask_val["response"]["data"]["word_counter"]["result"]["words"], 4,
        "{ask_val}"
    );
}

#[test]
fn run_word_count_tool_counts_words() {
    let out = Command::new(omni_utility_bin())
        .args(["run", "word-counter", "--input", r#"{"text":"xin chào"}"#])
        .output()
        .expect("run omni-utility run word-counter");
    assert!(
        out.status.success(),
        "run word-counter failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON");
    assert_eq!(result["words"], 2);
}

#[test]
fn run_qr_generator_sanitizes_traversal_filename_strictly_inside_out_dir() {
    let dir = TempDir::new("sec-c3");
    let out = Command::new(omni_utility_bin())
        .args([
            "run",
            "qr-generator",
            "--input",
            r#"{"text":"x","filename":"../../.zshrc"}"#,
            "--out",
            dir.path().to_str().expect("utf8 path"),
        ])
        .output()
        .expect("run omni-utility run qr-generator");
    assert!(
        out.status.success(),
        "run qr-generator failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let mut files: Vec<String> = std::fs::read_dir(dir.path())
        .expect("read temp out dir")
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    files.sort();
    assert_eq!(files, vec!["zshrc.png", "zshrc.svg"]);
    assert!(dir.path().join("zshrc.png").is_file());
    assert!(dir.path().join("zshrc.svg").is_file());
}

#[test]
fn run_local_cli_allows_reading_local_file() {
    let dir = TempDir::new("local-fs");
    let sample = dir.path().join("hello.txt");
    std::fs::write(&sample, b"AB").expect("write sample file");
    let input = serde_json::json!({ "path": sample }).to_string();
    let out = Command::new(omni_utility_bin())
        .args(["run", "hex-viewer", "--input", &input])
        .output()
        .expect("run hex-viewer");
    assert!(
        out.status.success(),
        "local CLI path read failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let payload: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON");
    let text = payload["text"].as_str().expect("hex text output");
    assert!(
        text.contains("41 42"),
        "expected hex bytes `41 42` for `AB`, got {text}"
    );
}

#[test]
fn run_stdin_invalid_utf8_exits_cleanly_without_panic() {
    let mut child = Command::new(omni_utility_bin())
        .args(["run", "word-counter", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn omni-utility run --stdin");
    {
        let mut stdin = child.stdin.take().expect("stdin handle");
        stdin
            .write_all(&[0xff, 0xfe, 0xfd])
            .expect("write raw bytes");
    }
    let out = child.wait_with_output().expect("wait omni-utility");
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.contains("panicked"), "unexpected panic: {stderr}");
}

#[test]
fn batch_executes_multiple_calls() {
    let dir = TempDir::new("batch");
    let batch_file = dir.path().join("calls.json");
    std::fs::write(
        &batch_file,
        r#"{"calls":[{"slug":"word-counter","input":{"text":"xin chào"}},{"slug":"to-uppercase","input":{"text":"omni-utility"}}]}"#,
    )
    .expect("write batch file");

    let out = Command::new(omni_utility_bin())
        .args(["batch", "--file", batch_file.to_str().expect("utf8 path")])
        .output()
        .expect("run omni-utility batch");
    assert!(
        out.status.success(),
        "batch failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let results: Vec<serde_json::Value> =
        serde_json::from_slice(&out.stdout).expect("valid JSON array");
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["ok"], true);
    assert_eq!(results[0]["result"]["words"], 2);
    assert_eq!(results[1]["ok"], true);
    assert_eq!(results[1]["result"]["text"], "OMNI-UTILITY");
}

#[test]
fn ask_direct_execution_writes_artifacts_to_out_dir() {
    let dir = TempDir::new("ask-out");
    let out = Command::new(omni_utility_bin())
        .args([
            "ask",
            "--out",
            dir.path().to_str().expect("utf8 path"),
            "tạo qr: https://example.com",
        ])
        .output()
        .expect("run omni-utility ask");
    assert!(
        out.status.success(),
        "ask failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let payload: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON");
    assert_eq!(payload["route"]["slug"], "qr-generator");
    assert_eq!(payload["result"]["payload"], "https://example.com");
    assert!(dir.path().join("qr.png").is_file());
    assert!(dir.path().join("qr.svg").is_file());
}

#[test]
fn load_env_file_trims_both_keys_and_values() {
    let home = TempDir::new("env-trim");
    let env_dir = home.path().join(".omnienc");
    std::fs::create_dir_all(&env_dir).expect("create .omnienc");
    std::fs::write(
        env_dir.join("env"),
        "  OMNI_UTILITY_SYSTEM1_THRESHOLD  =  \"0.62\"  \n  export  OMNI_UTILITY_SYSTEM1_BATCH_SIZE = '4' \n",
    )
    .expect("write env file");

    let out = Command::new(omni_utility_bin())
        .args(["system1", "status"])
        .env("HOME", home.path())
        .env_remove("OMNI_UTILITY_SYSTEM1_THRESHOLD")
        .env_remove("OMNI_UTILITY_SYSTEM1_BATCH_SIZE")
        .output()
        .expect("run omni-utility system1 status");
    assert!(
        out.status.success(),
        "system1 status failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let status: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON");
    assert_eq!(status["threshold"], 0.62);
    assert_eq!(status["batch_size"], 4);
}

#[test]
fn exec_no_daemon_runs_word_count_and_blocks_local_fs() {
    let home = TempDir::new("exec-home");
    let out = Command::new(omni_utility_bin())
        .args([
            "exec",
            "--no-daemon",
            r#"{ word_counter(input: { text: "xin chào" }) { ok result } }"#,
        ])
        .env("HOME", home.path())
        .output()
        .expect("run omni-utility exec --no-daemon");
    assert!(
        out.status.success(),
        "exec --no-daemon failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let resp: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("valid GraphqlResponse JSON");
    assert_eq!(resp["data"]["word_counter"]["ok"], true);
    assert_eq!(resp["data"]["word_counter"]["result"]["words"], 2);

    // GAP execution keeps allow_fs: false (SEC-C1)
    let fs_probe = Command::new(omni_utility_bin())
        .args([
            "exec",
            "--no-daemon",
            r#"{ hex_viewer(input: { path: "/etc/passwd" }) { ok error { code } } }"#,
        ])
        .env("HOME", home.path())
        .output()
        .expect("run omni-utility exec fs probe");
    assert!(!fs_probe.status.success(), "fs probe over GAP should fail");
}

#[test]
fn mcp_stdio_handles_initialize_request() {
    let home = TempDir::new("mcp-home");
    let mut child = Command::new(omni_utility_bin())
        .args(["mcp", "--stdio"])
        .env("HOME", home.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn omni-utility mcp --stdio");

    {
        let mut stdin = child.stdin.take().expect("stdin");
        stdin
            .write_all(br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"cli-test","version":"1"}}}"#)
            .expect("write init");
        stdin.write_all(b"\n").expect("newline");
    }

    let out = child.wait_with_output().expect("wait omni-utility mcp");
    assert!(
        out.status.success(),
        "mcp --stdio failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).expect("utf8 stdout");
    let first_line = stdout.lines().next().expect("MCP initialize response line");
    let rpc: serde_json::Value = serde_json::from_str(first_line).expect("valid JSON-RPC");
    assert_eq!(rpc["id"], 1);
    assert!(rpc["result"]["serverInfo"].is_object());
}

#[cfg(unix)]
#[test]
fn hub_start_status_exec_and_stop_lifecycle() {
    let dir = TempDir::short("ch");
    let home = dir.path().join("h");
    std::fs::create_dir_all(&home).expect("create home");
    let sock_path = dir.path().join("h.sock");
    let pid_path = dir.path().join("hub.pid");

    let child = Command::new(omni_utility_bin())
        .args([
            "hub",
            "start",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
        ])
        .env("HOME", &home)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn omni-utility hub start");
    let mut guard = ChildGuard { child: Some(child) };

    let startup_line = {
        let stdout = guard
            .child
            .as_mut()
            .and_then(|c| c.stdout.as_mut())
            .expect("child stdout");
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).expect("read hub startup line");
        line
    };
    assert!(
        !startup_line.trim().is_empty(),
        "hub start exited before printing startup JSON (sock={})",
        sock_path.display()
    );
    let startup: serde_json::Value =
        serde_json::from_str(startup_line.trim()).expect("valid startup JSON");
    assert_eq!(startup["status"], "running");
    assert!(pid_path.is_file(), "hub.pid should exist alongside socket");

    let status_out = Command::new(omni_utility_bin())
        .args([
            "hub",
            "status",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
        ])
        .env("HOME", &home)
        .output()
        .expect("run omni-utility hub status");
    assert!(
        status_out.status.success(),
        "hub status failed: {}",
        String::from_utf8_lossy(&status_out.stderr)
    );
    let status: serde_json::Value =
        serde_json::from_slice(&status_out.stdout).expect("valid status JSON");
    assert_eq!(status["alive"], true);

    let exec_out = Command::new(omni_utility_bin())
        .args([
            "exec",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
            "--vars",
            r#"{"in":{"text":"xin chào hub"}}"#,
            r#"query($in: JSON) { word_counter(input: $in) { ok result } }"#,
        ])
        .env("HOME", &home)
        .output()
        .expect("run omni-utility exec via hub");
    assert!(
        exec_out.status.success(),
        "exec via hub failed: {}",
        String::from_utf8_lossy(&exec_out.stderr)
    );
    let resp: serde_json::Value =
        serde_json::from_slice(&exec_out.stdout).expect("valid exec JSON");
    assert_eq!(resp["data"]["word_counter"]["ok"], true);
    assert_eq!(resp["data"]["word_counter"]["result"]["words"], 3);

    let stop_out = Command::new(omni_utility_bin())
        .args([
            "hub",
            "stop",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
        ])
        .env("HOME", &home)
        .output()
        .expect("run omni-utility hub stop");
    assert!(
        stop_out.status.success(),
        "hub stop failed: {}",
        String::from_utf8_lossy(&stop_out.stderr)
    );
    let stop_val: serde_json::Value =
        serde_json::from_slice(&stop_out.stdout).expect("valid stop JSON");
    assert_eq!(stop_val["stopped"], true);

    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && pid_path.exists() {
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(!pid_path.exists(), "hub.pid should be removed after stop");

    if let Some(mut c) = guard.child.take() {
        let _ = c.wait();
    }
}

#[test]
fn cli_exec_rejects_invalid_framing() {
    let home = TempDir::new("bad-framing");
    let out = Command::new(omni_utility_bin())
        .args([
            "exec",
            "--no-daemon",
            "--framing",
            "invalid",
            "{ __typename }",
        ])
        .env("HOME", home.path())
        .output()
        .expect("run omni-utility exec --framing invalid");
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("--framing"),
        "expected `--framing` in error message: {stderr}"
    );
}

#[cfg(unix)]
#[test]
fn cli_hub_gapb_v1_binary_exec_and_status() {
    let dir = TempDir::short("cb");
    let home = dir.path().join("h");
    std::fs::create_dir_all(&home).expect("create home");

    let cfg_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../configs");
    let pol_dst = dir.path().join("policies");
    std::fs::create_dir_all(&pol_dst).expect("create policies dir");
    for entry in std::fs::read_dir(cfg_dir.join("policies")).expect("read policies") {
        let entry = entry.expect("dir entry");
        if entry.path().is_file() {
            std::fs::copy(entry.path(), pol_dst.join(entry.file_name())).expect("copy policy");
        }
    }
    let raw_toml = std::fs::read_to_string(cfg_dir.join("gap.toml")).expect("read gap.toml");
    let state_db = dir.path().join("state.db");
    let blob_dir = dir.path().join("blobs");
    let patched_toml = raw_toml
        .replace(
            "sqlite_path = \".gap/state.db\"",
            &format!("sqlite_path = \"{}\"", state_db.display()),
        )
        .replace(
            "blob_dir = \".gap/blobs\"",
            &format!("blob_dir = \"{}\"", blob_dir.display()),
        );
    let toml_path = dir.path().join("gap.toml");
    std::fs::write(&toml_path, patched_toml).expect("write temp gap.toml");

    let sock_path = dir.path().join("h.sock");
    let pid_path = dir.path().join("hub.pid");

    let child = Command::new(omni_utility_bin())
        .args([
            "hub",
            "start",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
            "--config",
            toml_path.to_str().expect("utf8 config"),
        ])
        .env("HOME", &home)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn omni-utility hub start");
    let mut guard = ChildGuard { child: Some(child) };

    let startup_line = {
        let stdout = guard
            .child
            .as_mut()
            .and_then(|c| c.stdout.as_mut())
            .expect("child stdout");
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).expect("read hub startup line");
        line
    };
    let startup: serde_json::Value =
        serde_json::from_str(startup_line.trim()).expect("valid startup JSON");
    assert_eq!(startup["status"], "running");

    let status_out = Command::new(omni_utility_bin())
        .args([
            "hub",
            "status",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
        ])
        .env("HOME", &home)
        .output()
        .expect("run omni-utility hub status");
    assert!(
        status_out.status.success(),
        "hub status failed: {}",
        String::from_utf8_lossy(&status_out.stderr)
    );
    let status: serde_json::Value =
        serde_json::from_slice(&status_out.stdout).expect("valid status JSON");
    assert_eq!(status["alive"], true);
    assert_eq!(status["framing"], "gapb-v1");
    assert_eq!(status["typename"], "Query");

    let bin_out = Command::new(omni_utility_bin())
        .args([
            "exec",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
            "--framing",
            "binary",
            r#"{ word_counter(input: { text: "xin chào việt nam" }) { ok result } }"#,
        ])
        .env("HOME", &home)
        .output()
        .expect("run omni-utility exec --framing binary");
    assert!(
        bin_out.status.success(),
        "exec --framing binary failed: {}",
        String::from_utf8_lossy(&bin_out.stderr)
    );
    let bin_resp: serde_json::Value =
        serde_json::from_slice(&bin_out.stdout).expect("valid binary exec JSON");
    assert_eq!(bin_resp["data"]["word_counter"]["ok"], true);
    assert_eq!(bin_resp["data"]["word_counter"]["result"]["words"], 4);

    let json_out = Command::new(omni_utility_bin())
        .args([
            "exec",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
            "--framing=json",
            r#"{ word_counter(input: { text: "xin chào" }) { ok result } }"#,
        ])
        .env("HOME", &home)
        .output()
        .expect("run omni-utility exec --framing=json");
    assert!(
        json_out.status.success(),
        "exec --framing=json failed: {}",
        String::from_utf8_lossy(&json_out.stderr)
    );
    let json_resp: serde_json::Value =
        serde_json::from_slice(&json_out.stdout).expect("valid json exec JSON");
    assert_eq!(json_resp["data"]["word_counter"]["ok"], true);
    assert_eq!(json_resp["data"]["word_counter"]["result"]["words"], 2);

    let stop_out = Command::new(omni_utility_bin())
        .args([
            "hub",
            "stop",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
        ])
        .env("HOME", &home)
        .output()
        .expect("run omni-utility hub stop");
    assert!(
        stop_out.status.success(),
        "hub stop failed: {}",
        String::from_utf8_lossy(&stop_out.stderr)
    );
    let stop_val: serde_json::Value =
        serde_json::from_slice(&stop_out.stdout).expect("valid stop JSON");
    assert_eq!(stop_val["stopped"], true);

    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && pid_path.exists() {
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(!pid_path.exists(), "hub.pid should be removed after stop");

    if let Some(mut c) = guard.child.take() {
        let _ = c.wait();
    }
}

#[test]
fn cli_doctor_validates_dev_prod_and_flags_bad_cua_config() {
    let home = TempDir::new("doc-home");
    let repo_configs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../configs");

    for fname in ["gap.toml", "gap.prod.toml"] {
        let cfg = repo_configs.join(fname);
        let out = Command::new(omni_utility_bin())
            .args([
                "doctor",
                "--config",
                cfg.to_str().expect("utf8 path"),
                "--json",
            ])
            .env("HOME", home.path())
            .output()
            .expect("run omni-utility doctor");
        assert!(
            out.status.success(),
            "omni-utility doctor {fname} failed: stdout={} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let report: serde_json::Value =
            serde_json::from_slice(&out.stdout).expect("valid doctor JSON");
        assert_eq!(report["ok"], true, "{report}");
        assert_eq!(report["gap_version"], "2.2.0");
        assert_eq!(report["failed"], 0);
        let checks = report["checks"].as_array().expect("doctor checks array");
        assert_eq!(checks.len(), 12, "{report}");
        assert!(
            checks
                .iter()
                .any(|c| c["id"] == "branches.peers" && c["status"] == "pass"),
            "missing passing branches.peers check: {report}"
        );
        assert!(
            checks
                .iter()
                .any(|c| c["id"] == "branches.m22_m23" && c["status"] == "pass"),
            "missing passing branches.m22_m23 check: {report}"
        );
        assert!(
            checks
                .iter()
                .any(|c| c["id"] == "a2a.profile" && c["status"] == "pass"),
            "missing passing a2a.profile check: {report}"
        );
        assert!(
            checks
                .iter()
                .any(|c| c["id"] == "engine.adaptive" && c["status"] == "pass"),
            "missing passing engine.adaptive check: {report}"
        );
        assert!(
            checks.iter().any(|c| c["id"] == "agent.providers"),
            "missing agent.providers check: {report}"
        );
        assert!(
            checks.iter().any(|c| {
                c["id"] == "features.compiled"
                    && c["detail"].as_str().is_some_and(|d| d.contains("s1=true"))
            }),
            "expected features.compiled to report s1=true: {report}"
        );
    }

    let prod_raw =
        std::fs::read_to_string(repo_configs.join("gap.prod.toml")).expect("read gap.prod.toml");
    let bad_path = home.path().join("bad_cua.toml");
    std::fs::write(
        &bad_path,
        format!(
            "{prod_raw}\n[[branches]]\nid = \"cua_bad\"\nprotocol = \"computer\"\ntrust = \"T2\"\n[branches.computer]\nisolation = \"local_desktop\"\nallow_local_desktop = true\nallowed_apps = [\"com.infiniteagentlabs.desktop\"]\n"
        ),
    )
    .expect("write bad_cua.toml");
    let bad_out = Command::new(omni_utility_bin())
        .args([
            "doctor",
            "--config",
            bad_path.to_str().expect("utf8 path"),
            "--json",
        ])
        .env("HOME", home.path())
        .output()
        .expect("run omni-utility doctor on bad config");
    assert!(
        !bad_out.status.success(),
        "bad CUA prod config must exit non-zero"
    );
    let bad_report: serde_json::Value =
        serde_json::from_slice(&bad_out.stdout).expect("valid bad doctor JSON");
    assert_eq!(bad_report["ok"], false, "{bad_report}");
}

#[test]
fn cli_search_decide_and_schema_no_daemon() {
    let home = TempDir::new("gap-cmds");

    let search_out = Command::new(omni_utility_bin())
        .args(["search", "word counter", "--first", "5", "--no-daemon"])
        .env("HOME", home.path())
        .output()
        .expect("run omni-utility search");
    assert!(
        search_out.status.success(),
        "omni-utility search failed: stdout={} stderr={}",
        String::from_utf8_lossy(&search_out.stdout),
        String::from_utf8_lossy(&search_out.stderr)
    );
    let search_json: serde_json::Value =
        serde_json::from_slice(&search_out.stdout).expect("valid search JSON");
    let hits = search_json["data"]["__search"]["hits"]
        .as_array()
        .expect("hits array");
    assert!(
        hits.iter().any(|h| h["name"]
            .as_str()
            .is_some_and(|n| n.contains("word_counter"))),
        "expected word_counter in search hits: {search_json}"
    );

    let schema_out = Command::new(omni_utility_bin())
        .args(["schema", "--no-daemon"])
        .env("HOME", home.path())
        .output()
        .expect("run omni-utility schema");
    assert!(
        schema_out.status.success(),
        "omni-utility schema failed: {}",
        String::from_utf8_lossy(&schema_out.stderr)
    );
    let schema_json: serde_json::Value =
        serde_json::from_slice(&schema_out.stdout).expect("valid schema JSON");
    let branches = schema_json["data"]["__metaGraph"]["branches"]
        .as_array()
        .expect("branches array");
    assert_eq!(branches.len(), 12, "{schema_json}");

    let single_branch_out = Command::new(omni_utility_bin())
        .args(["schema", "--branch", "omni_utility_text", "--no-daemon"])
        .env("HOME", home.path())
        .output()
        .expect("run omni-utility schema --branch omni_utility_text");
    assert!(
        single_branch_out.status.success(),
        "omni-utility schema --branch failed: {}",
        String::from_utf8_lossy(&single_branch_out.stderr)
    );
    let single_json: serde_json::Value =
        serde_json::from_slice(&single_branch_out.stdout).expect("valid branch JSON");
    assert_eq!(single_json["id"], "omni_utility_text");
    assert!(single_json["operationCount"].as_u64().unwrap() > 0);

    let decide_out = Command::new(omni_utility_bin())
        .args([
            "decide",
            "--no-daemon",
            "--state",
            r#"{"summary":"invoice approved and paid in full"}"#,
            "--questions",
            r#"[{"key":"invoice_ok","kind":"NOUL","instructions":"Does the invoice pass?","criteria":[{"key":"true","description":"invoice approved and paid"},{"key":"false","description":"invoice rejected or unpaid"}]}]"#,
        ])
        .env("HOME", home.path())
        .output()
        .expect("run omni-utility decide");
    assert!(
        decide_out.status.success(),
        "omni-utility decide failed: stdout={} stderr={}",
        String::from_utf8_lossy(&decide_out.stdout),
        String::from_utf8_lossy(&decide_out.stderr)
    );
    let decide_json: serde_json::Value =
        serde_json::from_slice(&decide_out.stdout).expect("valid decide JSON");
    assert_eq!(decide_json["data"]["gap"]["decide"]["status"], "COMPLETED");
    assert_eq!(
        decide_json["data"]["gap"]["decide"]["answers"][0]["yes"],
        true
    );
}

#[cfg(unix)]
#[test]
fn cli_exec_batch_and_pipelined_over_gapb_v1_hub() {
    let dir = TempDir::short("cp");
    let home = dir.path().join("h");
    std::fs::create_dir_all(&home).expect("create home");

    let cfg_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../configs");
    let pol_dst = dir.path().join("policies");
    std::fs::create_dir_all(&pol_dst).expect("create policies dir");
    for entry in std::fs::read_dir(cfg_dir.join("policies")).expect("read policies") {
        let entry = entry.expect("dir entry");
        if entry.path().is_file() {
            std::fs::copy(entry.path(), pol_dst.join(entry.file_name())).expect("copy policy");
        }
    }
    let raw_toml = std::fs::read_to_string(cfg_dir.join("gap.toml")).expect("read gap.toml");
    let state_db = dir.path().join("state.db");
    let blob_dir = dir.path().join("blobs");
    let patched_toml = raw_toml
        .replace(
            "sqlite_path = \".gap/state.db\"",
            &format!("sqlite_path = \"{}\"", state_db.display()),
        )
        .replace(
            "blob_dir = \".gap/blobs\"",
            &format!("blob_dir = \"{}\"", blob_dir.display()),
        );
    let toml_path = dir.path().join("gap.toml");
    std::fs::write(&toml_path, patched_toml).expect("write temp gap.toml");

    let sock_path = dir.path().join("h.sock");
    let batch_path = dir.path().join("batch.json");
    std::fs::write(
        &batch_path,
        serde_json::json!([
            { "query": r#"{ word_counter(input: { text: "một hai ba" }) { ok result } }"# },
            { "query": r#"query($in: JSON) { base64_encode(input: $in) { ok result } }"#, "variables": { "in": { "text": "omni-utility" } } },
            { "query": r#"{ to_uppercase(input: { text: "Xin Chào" }) { ok result } }"# }
        ])
        .to_string(),
    )
    .expect("write batch.json");

    let child = Command::new(omni_utility_bin())
        .args([
            "hub",
            "start",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
            "--config",
            toml_path.to_str().expect("utf8 config"),
        ])
        .env("HOME", &home)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn omni-utility hub start");
    let mut guard = ChildGuard { child: Some(child) };

    let startup_line = {
        let stdout = guard
            .child
            .as_mut()
            .and_then(|c| c.stdout.as_mut())
            .expect("child stdout");
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).expect("read hub startup line");
        line
    };
    let startup: serde_json::Value =
        serde_json::from_str(startup_line.trim()).expect("valid startup JSON");
    assert_eq!(startup["status"], "running");

    let status_out = Command::new(omni_utility_bin())
        .args([
            "hub",
            "status",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
        ])
        .env("HOME", &home)
        .output()
        .expect("hub status");
    assert!(status_out.status.success());
    let status: serde_json::Value = serde_json::from_slice(&status_out.stdout).unwrap();
    assert_eq!(status["framing"], "gapb-v1");

    for flag in ["--batch", "--pipelined"] {
        let out = Command::new(omni_utility_bin())
            .args([
                "exec",
                flag,
                batch_path.to_str().expect("utf8 batch"),
                "--socket",
                sock_path.to_str().expect("utf8 sock"),
            ])
            .env("HOME", &home)
            .output()
            .expect("run omni-utility exec batch/pipelined");
        assert!(
            out.status.success(),
            "exec {flag} failed: stdout={} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let arr: serde_json::Value =
            serde_json::from_slice(&out.stdout).expect("valid array response");
        let resps = arr.as_array().expect("response array");
        assert_eq!(resps.len(), 3, "{flag}: {arr}");
        assert_eq!(resps[0]["data"]["word_counter"]["result"]["words"], 3);
        assert_eq!(resps[1]["data"]["base64_encode"]["ok"], true);
        assert_eq!(resps[2]["data"]["to_uppercase"]["ok"], true);
    }

    let search_bin = Command::new(omni_utility_bin())
        .args([
            "search",
            "vietqr",
            "--first",
            "5",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
            "--framing",
            "binary",
        ])
        .env("HOME", &home)
        .output()
        .expect("run omni-utility search over GAPB v1");
    assert!(
        search_bin.status.success(),
        "search over GAPB v1 failed: {}",
        String::from_utf8_lossy(&search_bin.stderr)
    );
    let search_val: serde_json::Value =
        serde_json::from_slice(&search_bin.stdout).expect("valid search JSON");
    assert!(
        search_val["data"]["__search"]["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .any(|h| h["name"].as_str().is_some_and(|n| n.contains("vietqr"))),
        "expected vietqr in GAPB v1 search hits: {search_val}"
    );

    let stop_out = Command::new(omni_utility_bin())
        .args([
            "hub",
            "stop",
            "--socket",
            sock_path.to_str().expect("utf8 sock"),
        ])
        .env("HOME", &home)
        .output()
        .expect("hub stop");
    assert!(stop_out.status.success());

    if let Some(mut c) = guard.child.take() {
        let _ = c.wait();
    }
}

#[test]
fn cli_ngc_stdio_ndjson_health_describe_and_query_roundtrip() {
    let dir = TempDir::new("ngc-stdio-raw");
    let mut child = Command::new(omni_utility_bin())
        .args(["ngc", "--stdio", "--module", "text"])
        .current_dir(dir.path())
        .env_remove("HOME")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn omni-utility ngc --stdio");

    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let mut reader = BufReader::new(stdout);
    let mut lines: Vec<serde_json::Value> = Vec::new();
    let reqs = [
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"gap.ngc.Health","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"gap.ngc.Describe","params":{}}),
        serde_json::json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"gap.ngc.Query",
            "params":{
                "operation":"word_counter",
                "arguments":{"input":{"text":"xin chào thế giới"}}
            }
        }),
    ];
    for r in reqs {
        let id = r["id"].clone();
        writeln!(stdin, "{r}").expect("write NDJSON request");
        stdin.flush().expect("flush stdin");
        loop {
            let mut line = String::new();
            let n = reader.read_line(&mut line).expect("read NDJSON line");
            assert!(n > 0, "unexpected EOF waiting for response id={id}");
            if line.trim().is_empty() {
                continue;
            }
            let val: serde_json::Value = serde_json::from_str(&line)
                .unwrap_or_else(|e| panic!("non-JSON line `{line}`: {e}"));
            let done = val["id"] == id;
            lines.push(val);
            if done {
                break;
            }
        }
    }
    drop(stdin);

    let out = child.wait_with_output().expect("wait omni-utility ngc");
    assert!(
        out.status.success(),
        "ngc --stdio failed: stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        lines
            .iter()
            .any(|v| v["id"] == 1 && v["result"]["status"] == "SERVING"),
        "missing Health SERVING"
    );
    assert!(
        lines.iter().any(|v| {
            v["id"] == 2
                && v["result"]["description"]["operations"]
                    .as_array()
                    .is_some_and(|ops| ops.len() == 89)
        }),
        "missing Describe 89 ops"
    );
    assert!(
        lines.iter().any(|v| {
            v["method"] == "gap.ngc.item"
                && v["params"]["item"]["rows"]["rows"]
                    .as_array()
                    .is_some_and(|rows| {
                        rows.iter().any(|r| {
                            r["ok"] == true
                                && r["result"]["words"]
                                    .as_f64()
                                    .is_some_and(|w| (w - 4.0).abs() < 1e-9)
                        })
                    })
        }),
        "missing word_counter words=4"
    );
    assert!(
        lines.iter().any(|v| v["id"] == 3 && v["error"].is_null()),
        "missing Query completion"
    );
}

#[cfg(unix)]
#[test]
fn cli_ngc_uds_mounts_in_real_parent_supergraph_via_gap_toml() {
    let dir = TempDir::short("nu");
    let sock_path = dir.path().join("n.sock");
    let blob_dir = dir.path().join("blobs");
    let child = Command::new(omni_utility_bin())
        .args([
            "ngc",
            "--uds",
            sock_path.to_str().expect("utf8 sock"),
            "--module",
            "text",
            "--blob-dir",
            blob_dir.to_str().expect("utf8 blob dir"),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn omni-utility ngc --uds");
    let mut guard = ChildGuard { child: Some(child) };

    let ready_line = {
        let stdout = guard
            .child
            .as_mut()
            .and_then(|c| c.stdout.as_mut())
            .expect("child stdout");
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .expect("read ngc uds ready line");
        line
    };
    let ready: serde_json::Value =
        serde_json::from_str(ready_line.trim()).expect("valid ready JSON");
    assert_eq!(ready["status"], "running", "{ready}");
    assert_eq!(ready["protocol"], "ngc-uds", "{ready}");
    assert_eq!(ready["operations"], 89, "{ready}");

    let peer_toml = format!(
        r#"
[[branches]]
id = "omni_uds"
protocol = "peer"
[branches.peer]
transport = "unix"
endpoint = "unix://{}"
"#,
        sock_path.display()
    );
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("runtime");
    let policies = dir.path().join("policies");
    std::fs::create_dir_all(&policies).unwrap();
    let schema_src =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../configs/policies/schema.cedarschema");
    std::fs::copy(&schema_src, policies.join("schema.cedarschema")).unwrap();
    std::fs::write(
        policies.join("peer.cedar"),
        r#"
permit (
    principal,
    action in [Action::"Discover", Action::"Traverse", Action::"Execute"],
    resource
) when {
    principal.tenant == resource.tenant
        && principal.scopes.contains("peer:read")
        && (resource.trust == "T2" || resource.sideEffect == "NONE")
};
forbid (
    principal,
    action == Action::"Mutate",
    resource
) when {
    resource.trust == "T2"
};
"#,
    )
    .unwrap();
    let tok = "parent-uds-test-token";
    let key_hash = blake3::hash(tok.as_bytes()).to_hex();
    let cfg_path = dir.path().join("parent-uds.toml");
    std::fs::write(
        &cfg_path,
        format!(
            r#"
profile = "dev"
[auth]
allow_anonymous = false
[security]
policy_dir = "policies"
[storage]
sqlite_path = "{}"
[limits]
max_request_body_bytes = 4194304
max_response_body_bytes = 16777216
[[api_keys]]
id = "parent_uds_caller"
key_hash = "{key_hash}"
tenant = "default"
scopes = ["read:all", "peer:read"]
{peer_toml}
"#,
            dir.path().join("state/parent.db").display()
        ),
    )
    .unwrap();

    rt.block_on(async {
        let sf = gap_server::assemble::ServerFile::load(&cfg_path).expect("load parent ServerFile");
        let gw = gap_server::EmbeddedGatewayBuilder::from_server_file(sf)
            .build()
            .await
            .expect("mount omni_uds peer via gap.toml");

        let make_ctx = || {
            let tenant = gap_core::ids::TenantId::new("default").unwrap();
            let mut principal = gap_core::context::Principal::new(
                "parent_uds_caller",
                gap_core::context::PrincipalKind::Agent,
                tenant.clone(),
            );
            principal.scopes =
                std::collections::BTreeSet::from(["read:all".to_owned(), "peer:read".to_owned()]);
            let snap = gw.assembled().snapshot_handle.pin();
            gap_core::context::RequestContext::try_new(
                gap_server::Uuid::new_v4(),
                tenant,
                principal,
                Instant::now() + Duration::from_secs(15),
                gap_core::context::Budget::new(10_000),
                gap_core::context::TraceCtx::generate_root(true),
                0,
                None,
                snap,
            )
            .unwrap()
        };

        let q_res = gw
            .execute(
                make_ctx(),
                r#"{ word_counter(input: { text: "xin chào ngc uds" }) { ok slug result } }"#,
                serde_json::json!({}),
                None,
            )
            .await;
        assert!(
            q_res.errors.is_empty(),
            "unexpected errors: {:?}",
            q_res.errors
        );
        let data = q_res.data.expect("query data");
        assert_eq!(data["word_counter"]["ok"], true, "{data}");
        assert!(
            data["word_counter"]["result"]["words"]
                .as_f64()
                .is_some_and(|w| (w - 4.0).abs() < 1e-9),
            "expected words == 4: {data}"
        );
        assert!(
            data["word_counter"]["slug"]
                .as_str()
                .is_some_and(|s| s.contains("<gap:untrusted") && s.contains("word-counter")),
            "expected `<gap:untrusted>` spotlighting on peer string: {data}"
        );

        let mut_res = gw
            .execute(
                make_ctx(),
                r#"mutation { shuffle_lines(input: { text: "a\nb" }) { ok } }"#,
                serde_json::json!({}),
                None,
            )
            .await;
        assert!(
            !mut_res.errors.is_empty(),
            "T2 mutation on omni_uds peer must be denied: {mut_res:?}"
        );
    });

    let _ = guard.child.as_mut().map(|c| c.kill());
    if let Some(mut c) = guard.child.take() {
        let _ = c.wait();
    }
}

#[cfg(unix)]
#[test]
fn cli_ngc_stdio_mounts_in_real_parent_supergraph_via_gap_toml() {
    let report = gap_sec::sandbox::doctor_check();
    if !report.functional_probe_ok {
        eprintln!(
            "skipping cli_ngc_stdio_mounts_in_real_parent_supergraph_via_gap_toml: OS sandbox unavailable ({:?}: {})",
            report.backend, report.detail
        );
        return;
    }

    let bin_path = PathBuf::from(omni_utility_bin());
    let bin_bytes = std::fs::read(&bin_path).expect("read omni-utility binary");
    let mut hasher = <sha2::Sha256 as sha2::Digest>::new();
    sha2::Digest::update(&mut hasher, &bin_bytes);
    let sha_hex = format!("{:x}", sha2::Digest::finalize(hasher));

    let dir = TempDir::short("ns");
    let policies = dir.path().join("policies");
    std::fs::create_dir_all(&policies).unwrap();
    let schema_src =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../configs/policies/schema.cedarschema");
    std::fs::copy(&schema_src, policies.join("schema.cedarschema")).unwrap();
    std::fs::write(
        policies.join("peer.cedar"),
        r#"
permit (
    principal,
    action in [Action::"Discover", Action::"Traverse", Action::"Execute"],
    resource
) when {
    principal.tenant == resource.tenant
        && principal.scopes.contains("peer:read")
        && (resource.trust == "T2" || resource.sideEffect == "NONE")
};
"#,
    )
    .unwrap();
    let tok = "parent-stdio-test-token";
    let key_hash = blake3::hash(tok.as_bytes()).to_hex();
    let cfg_path = dir.path().join("parent-stdio.toml");
    std::fs::write(
        &cfg_path,
        format!(
            r#"
profile = "dev"
[auth]
allow_anonymous = false
[security]
policy_dir = "policies"
[storage]
sqlite_path = "{}"
[limits]
max_request_body_bytes = 4194304
max_response_body_bytes = 16777216
[[api_keys]]
id = "parent_stdio_caller"
key_hash = "{key_hash}"
tenant = "default"
scopes = ["read:all", "peer:read"]
[[branches]]
id = "omni_stdio"
protocol = "peer"
[branches.peer]
transport = "stdio"
endpoint = "stdio://{}"
args = ["ngc", "--stdio", "--module", "text"]
sha256 = "{sha_hex}"
idle_ttl_ms = 10000
"#,
            dir.path().join("state/parent.db").display(),
            bin_path.display()
        ),
    )
    .unwrap();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async {
        let sf = gap_server::assemble::ServerFile::load(&cfg_path).expect("load parent ServerFile");
        let gw = gap_server::EmbeddedGatewayBuilder::from_server_file(sf)
            .build()
            .await
            .expect("mount omni_stdio peer via gap.toml");

        let tenant = gap_core::ids::TenantId::new("default").unwrap();
        let mut principal = gap_core::context::Principal::new(
            "parent_stdio_caller",
            gap_core::context::PrincipalKind::Agent,
            tenant.clone(),
        );
        principal.scopes =
            std::collections::BTreeSet::from(["read:all".to_owned(), "peer:read".to_owned()]);
        let snap = gw.assembled().snapshot_handle.pin();
        let ctx = gap_core::context::RequestContext::try_new(
            gap_server::Uuid::new_v4(),
            tenant,
            principal,
            Instant::now() + Duration::from_secs(20),
            gap_core::context::Budget::new(10_000),
            gap_core::context::TraceCtx::generate_root(true),
            0,
            None,
            snap,
        )
        .unwrap();

        let q_res = gw
            .execute(
                ctx,
                r#"{ word_counter(input: { text: "serverless stdio works" }) { ok result } }"#,
                serde_json::json!({}),
                None,
            )
            .await;
        assert!(
            q_res.errors.is_empty(),
            "unexpected errors: {:?}",
            q_res.errors
        );
        let data = q_res.data.expect("query data");
        assert_eq!(data["word_counter"]["ok"], true, "{data}");
        assert!(
            data["word_counter"]["result"]["words"]
                .as_f64()
                .is_some_and(|w| (w - 3.0).abs() < 1e-9),
            "expected words == 3: {data}"
        );
    });
}

struct MockCliHttpServer {
    base_url: String,
    requests: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Drop for MockCliHttpServer {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = std::net::TcpStream::connect(self.base_url.trim_start_matches("http://"));
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn spawn_mock_cli_http<F>(handler: F) -> MockCliHttpServer
where
    F: Fn(usize, &str, &serde_json::Value) -> (u16, serde_json::Value) + Send + Sync + 'static,
{
    use std::io::Read as _;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;

    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind mock server");
    listener.set_nonblocking(true).expect("nonblocking");
    let addr = listener.local_addr().expect("local addr");
    let requests = Arc::new(AtomicUsize::new(0));
    let req_count = Arc::clone(&requests);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);

    let handle = std::thread::spawn(move || {
        while !stop_flag.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    if stop_flag.load(Ordering::SeqCst) {
                        break;
                    }
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    let header_end = loop {
                        match stream.read(&mut chunk) {
                            Ok(0) | Err(_) => {
                                buf.clear();
                                break 0;
                            }
                            Ok(n) => {
                                buf.extend_from_slice(&chunk[..n]);
                                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                    break pos + 4;
                                }
                            }
                        }
                    };
                    if header_end == 0 {
                        continue;
                    }
                    let headers = String::from_utf8_lossy(&buf[..header_end]).into_owned();
                    let path = headers
                        .lines()
                        .next()
                        .unwrap_or("")
                        .split_whitespace()
                        .nth(1)
                        .unwrap_or("/")
                        .to_owned();
                    let content_len = headers
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            k.trim()
                                .eq_ignore_ascii_case("content-length")
                                .then(|| v.trim().parse::<usize>().ok())
                                .flatten()
                        })
                        .unwrap_or(0);
                    while buf.len() < header_end + content_len {
                        match stream.read(&mut chunk) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => buf.extend_from_slice(&chunk[..n]),
                        }
                    }
                    let body_bytes = &buf[header_end..buf.len().min(header_end + content_len)];
                    let body_json: serde_json::Value =
                        serde_json::from_slice(body_bytes).unwrap_or(serde_json::Value::Null);
                    let idx = req_count.fetch_add(1, Ordering::SeqCst);
                    let (status, resp_json) = handler(idx, &path, &body_json);
                    let reason = if status == 200 {
                        "OK"
                    } else if status == 503 {
                        "Service Unavailable"
                    } else {
                        "Error"
                    };
                    let resp_body = serde_json::to_vec(&resp_json).unwrap_or_default();
                    let resp_head = format!(
                        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        resp_body.len()
                    );
                    let _ = stream.write_all(resp_head.as_bytes());
                    let _ = stream.write_all(&resp_body);
                    let _ = stream.flush();
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    });

    MockCliHttpServer {
        base_url: format!("http://{addr}"),
        requests,
        stop,
        handle: Some(handle),
    }
}

#[test]
fn cli_providers_list_json_covers_ollama_cloud_gateways_and_gemini() {
    let home = TempDir::new("providers-list");
    let openai_canary = "sk-canary-never-print-9911";
    let gemini_canary = "gem-canary-never-print-2233";

    let out = Command::new(omni_utility_bin())
        .args(["providers", "list", "--json"])
        .env("HOME", home.path())
        .env_remove("OMNI_UTILITY_PROVIDERS_FILE")
        .env("OPENAI_API_KEY", openai_canary)
        .env("GEMINI_API_KEY", gemini_canary)
        .output()
        .expect("run omni-utility providers list --json");
    assert!(
        out.status.success(),
        "providers list --json failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stdout.contains(openai_canary), "leaked OPENAI_API_KEY");
    assert!(!stdout.contains(gemini_canary), "leaked GEMINI_API_KEY");
    assert!(
        !stderr.contains(openai_canary),
        "leaked OPENAI_API_KEY in stderr"
    );
    assert!(
        !stderr.contains(gemini_canary),
        "leaked GEMINI_API_KEY in stderr"
    );

    let payload: serde_json::Value = serde_json::from_str(&stdout).expect("valid providers JSON");
    assert_eq!(payload["count"], 20, "{payload}");
    let providers = payload["providers"].as_array().expect("providers array");
    assert_eq!(providers.len(), 20, "{payload}");

    let by_id = |id: &str| {
        providers
            .iter()
            .find(|p| p["id"] == id)
            .unwrap_or_else(|| panic!("missing provider `{id}` in {payload}"))
    };
    let has_alias = |alias: &str| {
        providers.iter().any(|p| {
            p["aliases"]
                .as_array()
                .is_some_and(|arr| arr.iter().any(|a| a == alias))
        })
    };

    assert_eq!(by_id("ollama")["default_model"], "gemma4:31b-cloud");
    assert_eq!(by_id("ollama-cloud")["default_model"], "gemma4:31b-cloud");
    assert_eq!(by_id("gemini")["wire_protocol"], "gemini");
    assert_eq!(by_id("gemini")["configured"], true);
    assert_eq!(by_id("openai")["configured"], true);
    assert!(by_id("openrouter")["category"] == "gateway");
    assert!(by_id("litellm")["category"] == "gateway");
    assert!(by_id("9router")["category"] == "gateway");
    assert!(
        has_alias("cloudflare-ai-gateway"),
        "missing cloudflare-ai-gateway alias: {payload}"
    );
    assert!(
        has_alias("vercel-ai-gateway"),
        "missing vercel-ai-gateway alias: {payload}"
    );

    let check_out = Command::new(omni_utility_bin())
        .args(["providers", "check", "--json"])
        .env("HOME", home.path())
        .env_remove("OMNI_UTILITY_PROVIDERS_FILE")
        .env("OPENAI_API_KEY", openai_canary)
        .env("GEMINI_API_KEY", gemini_canary)
        .output()
        .expect("run omni-utility providers check --json");
    assert!(
        check_out.status.success(),
        "providers check --json failed: {}",
        String::from_utf8_lossy(&check_out.stderr)
    );
    let check_stdout = String::from_utf8_lossy(&check_out.stdout);
    assert!(!check_stdout.contains(openai_canary));
    assert!(!check_stdout.contains(gemini_canary));
    let check_val: serde_json::Value =
        serde_json::from_str(&check_stdout).expect("valid providers check JSON");
    assert!(
        check_val["active_chain"]
            .as_array()
            .is_some_and(|arr| !arr.is_empty()),
        "expected non-empty active_chain: {check_val}"
    );
    assert!(
        check_val["system1_decision"].is_object(),
        "expected system1_decision object: {check_val}"
    );
}

#[test]
fn cli_ask_mock_ollama_gemma4_tool_loop_writes_artifacts_to_out_dir() {
    let home = TempDir::new("ask-ollama-qr");
    let out_dir = TempDir::new("ask-ollama-qr-out");

    let mock_ollama = spawn_mock_cli_http(|idx, path, body| {
        assert_eq!(path, "/api/chat");
        assert_eq!(body["model"], "gemma4:31b-cloud");
        if idx == 0 {
            (
                200,
                serde_json::json!({
                    "message": {
                        "role": "assistant",
                        "content": "",
                        "tool_calls": [{
                            "id": "call_qr_cli",
                            "function": {
                                "name": "omni_utility_call",
                                "arguments": {
                                    "slug": "qr-generator",
                                    "input": { "text": "https://omni.test/cli-qr" }
                                }
                            }
                        }]
                    }
                }),
            )
        } else {
            let tool_msg = body["messages"]
                .as_array()
                .and_then(|msgs| msgs.iter().rev().find(|m| m["role"] == "tool"))
                .expect("tool response message");
            assert!(
                tool_msg["content"]
                    .as_str()
                    .is_some_and(|s| s.contains("\"ok\":true")),
                "unexpected tool message: {tool_msg}"
            );
            (
                200,
                serde_json::json!({
                    "message": {
                        "role": "assistant",
                        "content": "Successfully generated the QR code PNG."
                    }
                }),
            )
        }
    });

    let out = Command::new(omni_utility_bin())
        .args([
            "ask",
            "--provider",
            "ollama",
            "--model",
            "gemma4:31b-cloud",
            "--base-url",
            &mock_ollama.base_url,
            "--out",
            out_dir.path().to_str().expect("utf8 out dir"),
            "--max-turns",
            "4",
            "please perform a complex task for me",
        ])
        .env("HOME", home.path())
        .env_remove("OMNI_UTILITY_PROVIDERS_FILE")
        .env_remove("OMNI_UTILITY_LLM_FALLBACKS")
        .env("OMNI_UTILITY_SYSTEM1_EMBED", "0")
        .env("OMNI_UTILITY_S1_DECISION_PROVIDER", "disabled")
        .output()
        .expect("run omni-utility ask with mock Ollama");
    assert!(
        out.status.success(),
        "ask mock ollama failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let payload: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid ask JSON");
    assert_eq!(payload["mode"], "llm", "{payload}");
    assert_eq!(payload["provider"], "ollama", "{payload}");
    assert_eq!(payload["model"], "gemma4:31b-cloud", "{payload}");
    assert_eq!(payload["turns"], 2, "{payload}");
    assert_eq!(payload["tool_calls_executed"], 1, "{payload}");
    assert_eq!(
        payload["answer"], "Successfully generated the QR code PNG.",
        "{payload}"
    );
    assert_eq!(
        mock_ollama
            .requests
            .load(std::sync::atomic::Ordering::SeqCst),
        2
    );

    let qr_png = out_dir.path().join("qr.png");
    assert!(
        qr_png.is_file(),
        "expected qr.png in {}",
        out_dir.path().display()
    );
    let bytes = std::fs::read(&qr_png).expect("read qr.png");
    assert!(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "qr.png does not have PNG header"
    );
}

#[test]
fn cli_ask_laya_system1_routes_and_escalates_to_fallback_provider() {
    let home = TempDir::new("ask-laya-fallback");
    let primary_secret = "sk-cli-fallback-canary-7788";

    let mock_laya = spawn_mock_cli_http(|_, path, body| {
        assert_eq!(path, "/v1/systemone");
        assert_eq!(body["model"], "vega");
        (
            200,
            serde_json::json!({
                "model": "nandakishorm/vega-U",
                "routing": { "model": "vega" },
                "answers": {
                    "tool_select": {
                        "type": "choice",
                        "choice": "word-counter",
                        "answer_confidence": 0.42,
                        "probabilities": {
                            "word-counter": 0.42,
                            "__escalate_llm__": 0.58
                        },
                        "abstain": true,
                        "route": "review",
                        "abstention": "abstained"
                    },
                    "needs_llm": {
                        "type": "noul",
                        "noul": 0.85
                    }
                },
                "usage": { "input_tokens": 48, "output_tokens": 0 }
            }),
        )
    });

    let failing_primary = spawn_mock_cli_http(move |_, path, _| {
        assert_eq!(path, "/chat/completions");
        (
            503,
            serde_json::json!({ "error": format!("upstream down for {primary_secret}") }),
        )
    });

    let healthy_fallback = spawn_mock_cli_http(|_, path, body| {
        assert_eq!(path, "/api/chat");
        assert_eq!(body["model"], "gemma4:31b-cloud");
        (
            200,
            serde_json::json!({
                "message": {
                    "role": "assistant",
                    "content": "Fallback answer ok"
                }
            }),
        )
    });

    let out = Command::new(omni_utility_bin())
        .args([
            "ask",
            "--provider",
            "openai",
            "--base-url",
            &failing_primary.base_url,
            "--fallback",
            "ollama/gemma4:31b-cloud",
            "--laya-provider",
            "laya_serve",
            "--laya-url",
            &mock_laya.base_url,
            "--laya-model",
            "vega",
            "please draft a detailed plan for me",
        ])
        .env("HOME", home.path())
        .env_remove("OMNI_UTILITY_PROVIDERS_FILE")
        .env_remove("OMNI_UTILITY_LLM_FALLBACKS")
        .env("OMNI_UTILITY_SYSTEM1_EMBED", "0")
        .env("OMNI_UTILITY_OPENAI_API_KEY", primary_secret)
        .env("OMNI_UTILITY_OLLAMA_URL", &healthy_fallback.base_url)
        .output()
        .expect("run omni-utility ask with Laya + fallback");
    assert!(
        out.status.success(),
        "ask Laya fallback failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains(primary_secret), "leaked primary secret");
    let payload: serde_json::Value = serde_json::from_str(&stdout).expect("valid ask JSON");
    assert_eq!(payload["mode"], "llm", "{payload}");
    assert_eq!(payload["provider"], "ollama", "{payload}");
    assert_eq!(payload["model"], "gemma4:31b-cloud", "{payload}");
    assert_eq!(payload["answer"], "Fallback answer ok", "{payload}");
    assert_eq!(
        payload["fallback_errors"].as_array().map(Vec::len),
        Some(1),
        "{payload}"
    );
    assert_eq!(
        mock_laya.requests.load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    assert_eq!(
        failing_primary
            .requests
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    assert_eq!(
        healthy_fallback
            .requests
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );
}

#[test]
fn cli_system1_decide_laya_candle_offline_roundtrip() {
    let home = TempDir::new("s1-decide-candle");
    let out = Command::new(omni_utility_bin())
        .args([
            "system1",
            "decide",
            "--provider",
            "laya_candle",
            "--state",
            "user asked to merge three pdf files",
            "--question",
            "Pick the best category",
            "--option",
            "pdf=PDF utilities",
            "--option",
            "text=Text utilities",
        ])
        .env("HOME", home.path())
        .output()
        .expect("run omni-utility system1 decide --provider laya_candle");
    assert!(
        out.status.success(),
        "system1 decide failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid decide JSON");
    assert_eq!(val["backend"], "laya_candle", "{val}");
    assert!(
        matches!(val["choice"].as_str(), Some("pdf") | Some("text")),
        "{val}"
    );
    assert_eq!(val["probabilities"].as_array().map(Vec::len), Some(2));
    assert_eq!(val["usage"]["output_tokens"], 0);
    let conf = val["confidence"].as_f64().expect("confidence number");
    assert!(
        (0.0..=1.0).contains(&conf),
        "confidence out of range: {conf}"
    );
}

#[test]
fn cli_system1_discover_probe_and_ask_fast_provider_failover() {
    let home = TempDir::new("s1-discover-probe-fast");

    // 1. `system1 discover` against mock Ollama `/api/tags`.
    let mock_ollama_tags = spawn_mock_cli_http(|_, path, _| {
        assert_eq!(path, "/api/tags");
        (
            200,
            serde_json::json!({
                "models": [
                    {"name": "gemma4:31b-cloud", "size": 320, "capabilities": ["completion"]},
                    {"name": "kev:0.8b-q8_0", "size": 800, "capabilities": ["decision"]},
                    {"name": "laya:322m-multilingual-bf16", "size": 600, "capabilities": ["decision"]}
                ]
            }),
        )
    });
    let disc = Command::new(omni_utility_bin())
        .args(["system1", "discover", "--url", &mock_ollama_tags.base_url])
        .env("HOME", home.path())
        .output()
        .expect("run system1 discover");
    assert!(
        disc.status.success(),
        "system1 discover failed: stderr={}",
        String::from_utf8_lossy(&disc.stderr)
    );
    let disc_json: serde_json::Value =
        serde_json::from_slice(&disc.stdout).expect("valid discover JSON");
    assert_eq!(disc_json["count"], 2, "{disc_json}");
    assert_eq!(
        disc_json["models"][0]["name"],
        "laya:322m-multilingual-bf16"
    );

    // 2. `system1 probe --provider laya_candle`.
    let probe = Command::new(omni_utility_bin())
        .args(["system1", "probe", "--provider", "laya_candle"])
        .env("HOME", home.path())
        .output()
        .expect("run system1 probe");
    assert!(
        probe.status.success(),
        "system1 probe failed: stderr={}",
        String::from_utf8_lossy(&probe.stderr)
    );
    let probe_json: serde_json::Value =
        serde_json::from_slice(&probe.stdout).expect("valid probe JSON");
    assert_eq!(probe_json["ok"], true, "{probe_json}");
    assert_eq!(probe_json["backend"], "laya_candle", "{probe_json}");

    // 3. `ask --fast-provider` failover to strong primary when fast tier returns 503.
    let failing_fast = spawn_mock_cli_http(|_, path, _| {
        assert_eq!(path, "/api/chat");
        (503, serde_json::json!({"error": "fast unavailable"}))
    });
    let strong_primary = spawn_mock_cli_http(|_, path, body| {
        assert_eq!(path, "/api/chat");
        let sys = body["messages"][0]["content"].as_str().unwrap_or("");
        assert!(
            sys.contains("[OMNI_RELEVANT_TOOLS"),
            "expected pre-routed discovery block in system prompt, got: {sys}"
        );
        (
            200,
            serde_json::json!({
                "message": {
                    "role": "assistant",
                    "content": "Strong primary answered after fast failover"
                }
            }),
        )
    });
    let ask_out = Command::new(omni_utility_bin())
        .args([
            "ask",
            "--provider",
            "ollama/gemma4:31b-cloud",
            "--base-url",
            &strong_primary.base_url,
            "--fast-provider",
            "ollama/qwen3:1.7b",
            "help me pick a tool to merge two documents",
        ])
        .env("HOME", home.path())
        .env_remove("OMNI_UTILITY_PROVIDERS_FILE")
        .env("OMNI_UTILITY_SYSTEM1_EMBED", "0")
        .env("OMNI_UTILITY_OLLAMA_URL", &failing_fast.base_url)
        .output()
        .expect("run ask --fast-provider");
    assert!(
        ask_out.status.success(),
        "ask --fast-provider failed: stdout={} stderr={}",
        String::from_utf8_lossy(&ask_out.stdout),
        String::from_utf8_lossy(&ask_out.stderr)
    );
    let ask_json: serde_json::Value =
        serde_json::from_slice(&ask_out.stdout).expect("valid ask JSON");
    assert_eq!(ask_json["tier"], "strong", "{ask_json}");
    assert_eq!(
        ask_json["answer"], "Strong primary answered after fast failover",
        "{ask_json}"
    );
    assert!(
        ask_json["fallback_errors"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "{ask_json}"
    );
    assert!(
        ask_json["pre_routed_slugs"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "{ask_json}"
    );
}
