//! Inbound Native Graph Connector (`NGC`) server helpers for mounting Omni Utility
//! directly as a child subgraph under an external GAP Supergraph:
//! - Model B (`--stdio`): serverless NDJSON-RPC 2.0 over `stdin`/`stdout` (`FED-021`).
//! - Model C (`--uds`): local Unix Domain Socket NDJSON-RPC 2.0 (`FED-020`, `0600` + `peer_cred`).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gap_ngc_sdk::core::{ServerConfig, ServerCore};
use gap_ngc_sdk::stdio::serve_stdio_with_shutdown;
use gap_sec::vault::Redactor;
use gap_server::CancellationToken;

use crate::artifact_store::OmniUtilityArtifactStore;
use crate::connector::OmniUtilityBranchConnector;

/// Maximum NDJSON-RPC frame size accepted/emitted by Omni Utility NGC servers (`16 MiB`),
/// matching `gap_ngc_sdk::stdio::StdioClientConfig::default().max_response_bytes`.
pub const NGC_MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;

/// Supported `--module` selectors for inbound NGC subgraph servers.
pub const NGC_VALID_MODULES: &[&str] = &[
    "all", "text", "image", "pdf", "calc", "dev", "data", "design", "file", "media", "business",
    "meta", "net",
];

/// Returns the default Unix domain socket path for inbound NGC UDS mode:
/// `$HOME/.omnienc/run/ngc.sock` (kept separate from `hub.sock`), falling back to
/// `/tmp/omni-utility-ngc.sock`.
#[must_use]
pub fn default_ngc_uds_socket() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home)
                .join(".omnienc")
                .join("run")
                .join("ngc.sock");
        }
    }
    PathBuf::from("/tmp/omni-utility-ngc.sock")
}

/// Returns the default artifact blob directory for inbound NGC modes:
/// `$HOME/.omnienc/ngc-blobs`, falling back to `<temp_dir>/omni-utility-ngc-blobs`.
#[must_use]
pub fn default_ngc_blob_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home).join(".omnienc").join("ngc-blobs");
        }
    }
    std::env::temp_dir().join("omni-utility-ngc-blobs")
}

/// Opens a writable [`OmniUtilityArtifactStore`] for inbound NGC modes.
///
/// When `explicit_dir` is `None`, probes candidate directories in priority order so
/// OS-sandboxed serverless `stdio://` spawns (where only `current_dir()` is writable
/// and `$HOME` may be unset or read-only) initialize cleanly without failing.
///
/// # Errors
/// Returns an `io::Error` if no candidate directory can be created/opened.
pub fn open_ngc_artifact_store(
    explicit_dir: Option<&Path>,
    prefer_cwd: bool,
) -> io::Result<Arc<OmniUtilityArtifactStore>> {
    if let Some(dir) = explicit_dir {
        return OmniUtilityArtifactStore::new(dir).map(Arc::new);
    }

    let mut candidates: Vec<PathBuf> = Vec::with_capacity(3);
    let cwd_candidate = std::env::current_dir()
        .ok()
        .map(|cwd| cwd.join(".omni-utility-ngc-blobs"));
    let home_candidate = Some(default_ngc_blob_dir());
    let tmp_candidate = Some(std::env::temp_dir().join("omni-utility-ngc-blobs"));

    if prefer_cwd {
        for c in [cwd_candidate, home_candidate, tmp_candidate]
            .into_iter()
            .flatten()
        {
            if !candidates.contains(&c) {
                candidates.push(c);
            }
        }
    } else {
        for c in [home_candidate, cwd_candidate, tmp_candidate]
            .into_iter()
            .flatten()
        {
            if !candidates.contains(&c) {
                candidates.push(c);
            }
        }
    }

    let mut last_err: Option<io::Error> = None;
    for candidate in candidates {
        match OmniUtilityArtifactStore::new(&candidate) {
            Ok(store) => return Ok(Arc::new(store)),
            Err(err) => last_err = Some(err),
        }
    }

    Err(last_err.unwrap_or_else(|| io::Error::other("no writable NGC blob directory available")))
}

/// Builds an [`OmniUtilityBranchConnector`] serving either all 527 operations (`None`, `""`,
/// or `"all"`) or one sharded module (`"text"`, `"image"`, ..., `"meta"`, `"net"`).
///
/// # Errors
/// Returns a descriptive error naming [`NGC_VALID_MODULES`] when `module` is unrecognized.
pub fn build_ngc_connector(
    module: Option<&str>,
    artifact_store: Arc<OmniUtilityArtifactStore>,
    redactor: Arc<Redactor>,
) -> Result<OmniUtilityBranchConnector, String> {
    let raw = module.map(str::trim).unwrap_or("all");
    if raw.is_empty() || raw.eq_ignore_ascii_case("all") {
        return Ok(OmniUtilityBranchConnector::all(artifact_store, redactor));
    }
    let normalized = raw.to_ascii_lowercase();
    OmniUtilityBranchConnector::for_module(&normalized, artifact_store, redactor).map_err(|_| {
        format!(
            "module NGC không hợp lệ `{raw}` (chọn một trong: {})",
            NGC_VALID_MODULES.join(", ")
        )
    })
}

/// Builds an [`OmniUtilityBranchConnector`] using default redaction and sandbox-safe
/// artifact storage resolution via [`open_ngc_artifact_store`].
///
/// # Errors
/// Returns an error if `module` is unknown or no writable artifact directory exists.
pub fn build_ngc_connector_default(
    module: Option<&str>,
    explicit_blob_dir: Option<&Path>,
    prefer_cwd: bool,
) -> Result<OmniUtilityBranchConnector, String> {
    let store = open_ngc_artifact_store(explicit_blob_dir, prefer_cwd)
        .map_err(|err| format!("không thể mở thư mục artifact NGC: {err}"))?;
    build_ngc_connector(module, store, Arc::new(Redactor::default()))
}

/// Wraps `connector` in a [`ServerCore`] configured with [`NGC_MAX_FRAME_BYTES`].
#[must_use]
pub fn build_ngc_server_core(
    connector: OmniUtilityBranchConnector,
) -> Arc<ServerCore<OmniUtilityBranchConnector>> {
    Arc::new(ServerCore::new(
        connector,
        ServerConfig::default().with_max_request_bytes(NGC_MAX_FRAME_BYTES),
    ))
}

/// Serves NGC NDJSON-RPC 2.0 over `stdin`/`stdout` until EOF or `shutdown` cancellation
/// (`FED-021`, serverless `stdio://` child subgraph mode).
///
/// Never writes non-protocol bytes to `stdout`.
///
/// # Errors
/// Returns an `io::Error` if reading `stdin` or writing `stdout` fails.
pub async fn serve_ngc_stdio(
    connector: OmniUtilityBranchConnector,
    shutdown: CancellationToken,
) -> io::Result<()> {
    let core = build_ngc_server_core(connector);
    serve_stdio_with_shutdown(
        core,
        tokio::io::BufReader::new(tokio::io::stdin()),
        tokio::io::stdout(),
        shutdown,
    )
    .await
}

/// Binds `socket_path` securely (`0700` dir, `0600` socket), invokes `on_ready(socket_path)`
/// immediately after bind, and serves NGC NDJSON-RPC 2.0 with kernel `peer_cred()`
/// authentication until `shutdown` is cancelled, removing the socket file on clean exit
/// (`FED-020`).
///
/// # Errors
/// Returns an `io::Error` if binding fails or the accept loop encounters a fatal error.
#[cfg(unix)]
pub async fn serve_ngc_uds_with_ready<F>(
    socket_path: &Path,
    connector: OmniUtilityBranchConnector,
    shutdown: CancellationToken,
    on_ready: F,
) -> io::Result<()>
where
    F: FnOnce(&Path),
{
    use gap_ngc_sdk::uds::{
        bind_secure_uds, serve_uds_with_listener, socket_owner_uid, UdsServeOptions,
    };

    let listener = bind_secure_uds(socket_path)?;
    let owner_uid = socket_owner_uid(socket_path)?;
    on_ready(socket_path);
    let core = build_ngc_server_core(connector);
    let res = serve_uds_with_listener(
        listener,
        owner_uid,
        core,
        UdsServeOptions::default(),
        shutdown,
    )
    .await;
    let _ = std::fs::remove_file(socket_path);
    res
}

/// Binds `socket_path` securely and serves NGC NDJSON-RPC 2.0 until `shutdown` cancellation
/// (`FED-020`).
///
/// # Errors
/// Returns an `io::Error` if binding fails or the accept loop encounters a fatal error.
#[cfg(unix)]
pub async fn serve_ngc_uds(
    socket_path: &Path,
    connector: OmniUtilityBranchConnector,
    shutdown: CancellationToken,
) -> io::Result<()> {
    serve_ngc_uds_with_ready(socket_path, connector, shutdown, |_| {}).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    #[test]
    fn build_ngc_connector_supports_all_and_sharded_modules_and_rejects_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(OmniUtilityArtifactStore::new(dir.path()).unwrap());
        let redactor = Arc::new(Redactor::default());

        let all = build_ngc_connector(None, Arc::clone(&store), Arc::clone(&redactor)).unwrap();
        assert_eq!(all.description().operations.len(), 527);

        let all_explicit =
            build_ngc_connector(Some("all"), Arc::clone(&store), Arc::clone(&redactor)).unwrap();
        assert_eq!(all_explicit.description().operations.len(), 527);

        let text =
            build_ngc_connector(Some("text"), Arc::clone(&store), Arc::clone(&redactor)).unwrap();
        assert_eq!(text.description().operations.len(), 89);

        let meta =
            build_ngc_connector(Some("meta"), Arc::clone(&store), Arc::clone(&redactor)).unwrap();
        assert_eq!(meta.description().operations.len(), 5);

        let net =
            build_ngc_connector(Some("net"), Arc::clone(&store), Arc::clone(&redactor)).unwrap();
        assert_eq!(net.description().operations.len(), 1);

        let err = build_ngc_connector(Some("nonexistent"), store, redactor)
            .expect_err("unknown module must fail");
        assert!(err.contains("nonexistent"));
        assert!(err.contains("text"));
    }

    #[tokio::test]
    async fn ngc_stdio_duplex_describe_health_and_query_word_count_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(OmniUtilityArtifactStore::new(dir.path()).unwrap());
        let redactor = Arc::new(Redactor::default());

        // Verify the full 527-op `Describe` frame fits comfortably inside NGC_MAX_FRAME_BYTES.
        let all_conn =
            build_ngc_connector(Some("all"), Arc::clone(&store), Arc::clone(&redactor)).unwrap();
        let all_core = build_ngc_server_core(all_conn);
        let (all_client, all_server) = tokio::io::duplex(256 * 1024);
        let all_srv = tokio::spawn(async move {
            serve_stdio_with_shutdown(
                all_core,
                BufReader::new(all_server),
                tokio::io::sink(),
                CancellationToken::new(),
            )
            .await
        });
        drop(all_client);
        assert!(all_srv.await.unwrap().is_ok());

        // Full NDJSON-RPC 2.0 roundtrip on `all` (527 ops): Health, Describe, Query(word_counter).
        let conn = build_ngc_connector(Some("all"), store, redactor).unwrap();
        let core = build_ngc_server_core(conn);
        let (client_io, server_io) = tokio::io::duplex(256 * 1024);
        let (srv_r, srv_w) = tokio::io::split(server_io);
        let (cli_r, mut cli_w) = tokio::io::split(client_io);

        let server_task = tokio::spawn(async move {
            serve_stdio_with_shutdown(core, BufReader::new(srv_r), srv_w, CancellationToken::new())
                .await
        });

        let mut reader = BufReader::new(cli_r);
        let requests = [
            json!({ "jsonrpc": "2.0", "id": 1, "method": "gap.ngc.Health", "params": {} }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "gap.ngc.Describe", "params": {} }),
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "gap.ngc.Query",
                "params": {
                    "operation": "word_counter",
                    "arguments": { "input": { "text": "xin chào thế giới" } }
                }
            }),
        ];

        // 1. Health
        cli_w
            .write_all(format!("{}\n", requests[0]).as_bytes())
            .await
            .unwrap();
        cli_w.flush().await.unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).await.unwrap();
        let health: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(health["id"], 1);
        assert_eq!(health["result"]["status"], "SERVING", "{health}");

        // 2. Describe (527 ops fits under NGC_MAX_FRAME_BYTES)
        cli_w
            .write_all(format!("{}\n", requests[1]).as_bytes())
            .await
            .unwrap();
        cli_w.flush().await.unwrap();
        line.clear();
        reader.read_line(&mut line).await.unwrap();
        assert!(
            line.len() < NGC_MAX_FRAME_BYTES,
            "527-op Describe frame ({} bytes) exceeded NGC_MAX_FRAME_BYTES",
            line.len()
        );
        let desc: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(desc["id"], 2);
        assert_eq!(
            desc["result"]["description"]["operations"]
                .as_array()
                .expect("operations array")
                .len(),
            527
        );

        // 3. Query word_counter
        cli_w
            .write_all(format!("{}\n", requests[2]).as_bytes())
            .await
            .unwrap();
        cli_w.flush().await.unwrap();
        let mut saw_words_4 = false;
        let mut saw_done = false;
        let mut seen = Vec::new();
        while !saw_done {
            line.clear();
            let n = reader.read_line(&mut line).await.unwrap();
            assert!(n > 0, "unexpected EOF before Query completion");
            let msg: Value = serde_json::from_str(&line).unwrap();
            if msg["method"] == "gap.ngc.item" {
                if let Some(rows) = msg["params"]["item"]["rows"]["rows"].as_array() {
                    if rows.iter().any(|r| {
                        r["ok"] == true
                            && r["result"]["words"]
                                .as_f64()
                                .is_some_and(|w| (w - 4.0).abs() < 1e-9)
                    }) {
                        saw_words_4 = true;
                    }
                }
                seen.push(msg);
            } else if msg["id"] == 3 {
                assert!(msg["error"].is_null(), "unexpected Query error: {msg}");
                saw_done = true;
            }
        }
        assert!(
            saw_words_4,
            "expected word_counter result words == 4, saw: {seen:?}"
        );

        cli_w.shutdown().await.unwrap();
        drop(cli_w);
        drop(reader);
        assert!(server_task.await.unwrap().is_ok());
    }
}
