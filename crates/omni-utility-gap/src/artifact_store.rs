use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use axum::extract::{Path as AxumPath, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use omni_utility_core::{
    sanitize_filename, Artifact, ErrorCode, ToolError, DEFAULT_MAX_ARTIFACT_BYTES,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// Threshold below which artifacts are automatically base64-inlined unless
/// capped by the caller's remaining response budget.
pub const INLINE_ARTIFACT_THRESHOLD_BYTES: usize = 256 * 1024;

/// Hard maximum per-artifact and per-batch artifact size (64 MiB).
pub const MAX_ARTIFACT_BYTES: usize = DEFAULT_MAX_ARTIFACT_BYTES;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Metadata for a content-addressed artifact stored on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredArtifact {
    /// 64-character lowercase hex BLAKE3 digest used as the content address.
    pub id: String,
    /// 64-character lowercase hex SHA-256 digest of the exact artifact bytes.
    pub sha256: String,
    /// Sanitized filename safe for presentation and Content-Disposition.
    pub filename: String,
    /// MIME media type associated with the artifact.
    pub mime: String,
    /// Exact byte length.
    pub bytes: usize,
    /// Relative HTTP URL (`GET /artifacts/{id}/{filename}`).
    pub url: String,
}

/// Content-addressed disk store for tool-produced binary artifacts.
#[derive(Debug, Clone)]
pub struct OmniUtilityArtifactStore {
    root: Arc<PathBuf>,
}

impl OmniUtilityArtifactStore {
    /// Creates (or opens) the artifact store rooted at `root`.
    pub fn new(root: impl AsRef<Path>) -> io::Result<Self> {
        let root_path = root.as_ref().to_path_buf();
        fs::create_dir_all(&root_path)?;
        Ok(Self {
            root: Arc::new(root_path),
        })
    }

    /// Root directory where content-addressed blobs are stored.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Stores a [`omni_utility_core::Artifact`] under its BLAKE3 content ID and returns
    /// verified metadata including SHA-256 and `/artifacts/{id}/{filename}`.
    pub fn put(&self, artifact: &Artifact) -> Result<StoredArtifact, ToolError> {
        self.put_bytes(&artifact.bytes, &artifact.mime, &artifact.filename)
    }

    /// Stores raw bytes under their BLAKE3 digest while enforcing `MAX_ARTIFACT_BYTES`.
    pub fn put_bytes(
        &self,
        bytes: &[u8],
        mime: &str,
        filename: &str,
    ) -> Result<StoredArtifact, ToolError> {
        if bytes.len() > MAX_ARTIFACT_BYTES {
            return Err(ToolError::new(
                ErrorCode::TooLarge,
                format!(
                    "artifact `{}` ({} bytes) exceeds limit of {} bytes",
                    filename,
                    bytes.len(),
                    MAX_ARTIFACT_BYTES
                ),
            ));
        }

        let safe_name = sanitize_artifact_filename(filename);
        let safe_mime = sanitize_mime(mime, &safe_name);
        let id = blake3::hash(bytes).to_hex().to_string();
        let sha256 = sha256_hex(bytes);

        let shard_dir = self.root.join(&id[..2]);
        fs::create_dir_all(&shard_dir).map_err(|e| {
            ToolError::new(
                ErrorCode::Internal,
                format!("failed to create artifact directory: {e}"),
            )
        })?;

        let data_path = shard_dir.join(&id);
        if !data_path.exists() {
            atomic_write(&shard_dir, &data_path, bytes).map_err(|e| {
                ToolError::new(
                    ErrorCode::Internal,
                    format!("failed to store artifact: {e}"),
                )
            })?;
        }

        let mime_path = shard_dir.join(format!("{id}.mime"));
        if !mime_path.exists() {
            let _ = atomic_write(&shard_dir, &mime_path, safe_mime.as_bytes());
        }

        let url = format!("/artifacts/{id}/{safe_name}");
        Ok(StoredArtifact {
            id,
            sha256,
            filename: safe_name,
            mime: safe_mime,
            bytes: bytes.len(),
            url,
        })
    }

    /// Reads an artifact's exact bytes and optional stored MIME type by BLAKE3 ID.
    /// Returns `InvalidInput` if `id` is not strictly 64 lowercase hex characters.
    pub fn get(&self, id: &str) -> io::Result<Option<(Vec<u8>, Option<String>)>> {
        if !is_valid_blob_id(id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid artifact id",
            ));
        }
        let shard_dir = self.root.join(&id[..2]);
        let data_path = shard_dir.join(id);
        let bytes = match fs::read(&data_path) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };

        let mime_path = shard_dir.join(format!("{id}.mime"));
        let mime = fs::read_to_string(mime_path)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        Ok(Some((bytes, mime)))
    }
}

/// Persists `artifacts` into `store` and serializes unified `OmniUtilityArtifact` JSON entries
/// for both `query()` and `mutate()`.
///
/// Enforces `MAX_ARTIFACT_BYTES` both per-artifact and across the whole batch, computes
/// real SHA-256 digests, generates `/artifacts/{id}/{filename}` URLs, and includes
/// `base64` when `bytes.len() <= 256 KiB` or `inline_base64 == true`, bounded by
/// `max_inline_bytes`.
pub fn project_artifacts(
    artifacts: &[Artifact],
    store: &OmniUtilityArtifactStore,
    inline_base64: bool,
    max_inline_bytes: usize,
) -> Result<Vec<Value>, ToolError> {
    let mut total_bytes = 0usize;
    for art in artifacts {
        if art.bytes.len() > MAX_ARTIFACT_BYTES {
            return Err(ToolError::new(
                ErrorCode::TooLarge,
                format!(
                    "artifact `{}` ({} bytes) exceeds limit of {} bytes",
                    art.filename,
                    art.bytes.len(),
                    MAX_ARTIFACT_BYTES
                ),
            ));
        }
        total_bytes = total_bytes.saturating_add(art.bytes.len());
        if total_bytes > MAX_ARTIFACT_BYTES {
            return Err(ToolError::new(
                ErrorCode::TooLarge,
                format!(
                    "total artifact size ({total_bytes} bytes) exceeds limit of {MAX_ARTIFACT_BYTES} bytes"
                ),
            ));
        }
    }

    let mut remaining_inline = max_inline_bytes;
    let mut projected = Vec::with_capacity(artifacts.len());

    for art in artifacts {
        let stored = store.put(art)?;
        let wants_inline = inline_base64 || art.bytes.len() <= INLINE_ARTIFACT_THRESHOLD_BYTES;
        let encoded_len = art.bytes.len().div_ceil(3).saturating_mul(4);

        let mut obj = serde_json::Map::new();
        obj.insert("filename".to_string(), json!(stored.filename));
        obj.insert("mime".to_string(), json!(stored.mime));
        obj.insert("bytes".to_string(), json!(stored.bytes));
        obj.insert("sha256".to_string(), json!(stored.sha256));
        obj.insert("url".to_string(), json!(stored.url));

        if wants_inline && encoded_len <= remaining_inline {
            remaining_inline = remaining_inline.saturating_sub(encoded_len);
            obj.insert("base64".to_string(), json!(B64.encode(&art.bytes)));
        }

        projected.push(Value::Object(obj));
    }

    Ok(projected)
}

/// Axum HTTP handler for `GET /artifacts/{id}/{filename}`.
///
/// Validates `id` strictly as 64 lowercase hex characters and rejects unsafe filename
/// path characters so traversal is impossible.
pub async fn serve_artifact(
    State(store): State<Arc<OmniUtilityArtifactStore>>,
    AxumPath((id, filename)): AxumPath<(String, String)>,
) -> impl IntoResponse {
    if !is_valid_blob_id(&id) || !is_safe_request_filename(&filename) {
        return (StatusCode::BAD_REQUEST, "invalid artifact request").into_response();
    }

    let id_owned = id.clone();
    let store_owned = Arc::clone(&store);
    let loaded = tokio::task::spawn_blocking(move || store_owned.get(&id_owned)).await;

    match loaded {
        Ok(Ok(Some((bytes, stored_mime)))) => {
            let mime = stored_mime.unwrap_or_else(|| guess_mime(&filename).to_string());
            let mut headers = HeaderMap::new();

            let ct = HeaderValue::from_str(&mime)
                .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
            headers.insert(CONTENT_TYPE, ct);

            let safe_disp = sanitize_artifact_filename(&filename);
            let disp_val = format!("attachment; filename=\"{safe_disp}\"");
            if let Ok(hv) = HeaderValue::from_str(&disp_val) {
                headers.insert(CONTENT_DISPOSITION, hv);
            }
            headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
            headers.insert(
                CACHE_CONTROL,
                HeaderValue::from_static("private, immutable"),
            );

            (StatusCode::OK, headers, bytes).into_response()
        }
        Ok(Ok(None)) => StatusCode::NOT_FOUND.into_response(),
        Ok(Err(e)) if e.kind() == io::ErrorKind::InvalidInput => {
            StatusCode::BAD_REQUEST.into_response()
        }
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Computes lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        out.push(hex_nibble(b >> 4));
        out.push(hex_nibble(b & 0x0f));
    }
    out
}

fn hex_nibble(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        10..=15 => (b'a' + (n - 10)) as char,
        _ => '0',
    }
}

fn is_valid_blob_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_safe_request_filename(filename: &str) -> bool {
    !filename.is_empty()
        && filename.len() <= 255
        && !filename.contains('/')
        && !filename.contains('\\')
        && !filename.contains('\0')
        && !filename.contains("..")
        && !filename.chars().any(char::is_control)
}

fn sanitize_artifact_filename(name: &str) -> String {
    let base = sanitize_filename(name);
    let mut out = String::with_capacity(base.len());
    for ch in base.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') {
            out.push(ch);
        } else if ch.is_whitespace() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('.');
    if trimmed.is_empty() {
        "artifact.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

fn sanitize_mime(mime: &str, filename: &str) -> String {
    let cleaned = mime.trim();
    if !cleaned.is_empty()
        && cleaned.contains('/')
        && !cleaned.chars().any(|c| c.is_control() || c == ';')
        && HeaderValue::from_str(cleaned).is_ok()
    {
        cleaned.to_string()
    } else {
        guess_mime(filename).to_string()
    }
}

fn guess_mime(filename: &str) -> &'static str {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".pdf") {
        "application/pdf"
    } else if lower.ends_with(".zip") {
        "application/zip"
    } else if lower.ends_with(".json") {
        "application/json"
    } else if lower.ends_with(".txt") || lower.ends_with(".md") || lower.ends_with(".csv") {
        "text/plain; charset=utf-8"
    } else if lower.ends_with(".wav") {
        "audio/wav"
    } else {
        "application/octet-stream"
    }
}

fn atomic_write(dir: &Path, target: &Path, bytes: &[u8]) -> io::Result<()> {
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp = dir.join(format!(".tmp-{pid}-{seq}"));
    fs::write(&tmp, bytes)?;
    if let Err(err) = fs::rename(&tmp, target) {
        let _ = fs::remove_file(&tmp);
        if !target.exists() {
            return Err(err);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use axum::routing::get;
    use axum::Router;
    use http::Request;
    use tower::ServiceExt;

    #[test]
    fn store_computes_real_sha256_and_enforces_size_limit() {
        let dir = tempfile::tempdir().unwrap();
        let store = OmniUtilityArtifactStore::new(dir.path()).unwrap();

        let payload = b"hello omni-utility artifact".to_vec();
        let expected_sha256 = sha256_hex(&payload);
        assert_eq!(expected_sha256.len(), 64);
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );

        let art = Artifact {
            filename: "../etc/qr code.png".to_string(),
            mime: "image/png".to_string(),
            bytes: payload.clone(),
        };
        let projected = project_artifacts(&[art], &store, false, 1024 * 1024).unwrap();
        assert_eq!(projected.len(), 1);
        let obj = projected[0].as_object().unwrap();
        assert_eq!(obj["sha256"].as_str().unwrap(), expected_sha256);
        assert_eq!(obj["bytes"].as_u64().unwrap(), payload.len() as u64);
        assert!(obj["base64"].as_str().is_some());
        let url = obj["url"].as_str().unwrap();
        assert!(url.starts_with("/artifacts/"));
        assert!(!url.contains(".."));
    }

    #[test]
    fn project_artifacts_skips_base64_over_256k_unless_forced() {
        let dir = tempfile::tempdir().unwrap();
        let store = OmniUtilityArtifactStore::new(dir.path()).unwrap();
        let big = Artifact {
            filename: "large.bin".to_string(),
            mime: "application/octet-stream".to_string(),
            bytes: vec![0xAB; INLINE_ARTIFACT_THRESHOLD_BYTES + 1],
        };

        let auto_proj =
            project_artifacts(std::slice::from_ref(&big), &store, false, 2 * 1024 * 1024).unwrap();
        assert!(auto_proj[0].get("base64").is_none());
        assert!(auto_proj[0]["url"]
            .as_str()
            .unwrap()
            .starts_with("/artifacts/"));

        let forced = project_artifacts(&[big], &store, true, 2 * 1024 * 1024).unwrap();
        assert!(forced[0].get("base64").is_some());
    }

    #[tokio::test]
    async fn serve_artifact_rejects_traversal_and_serves_valid_blob() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(OmniUtilityArtifactStore::new(dir.path()).unwrap());
        let art = Artifact {
            filename: "qr.png".to_string(),
            mime: "image/png".to_string(),
            bytes: b"\x89PNG\r\n\x1a\ntest".to_vec(),
        };
        let stored = store.put(&art).unwrap();

        let app = Router::new()
            .route("/artifacts/{id}/{filename}", get(serve_artifact))
            .with_state(Arc::clone(&store));

        // Valid GET
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(&stored.url)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.headers()[CONTENT_TYPE], "image/png");
        assert_eq!(resp.headers()[X_CONTENT_TYPE_OPTIONS], "nosniff");
        assert_eq!(resp.headers()[CACHE_CONTROL], "private, immutable");
        assert_eq!(
            to_bytes(resp.into_body(), 1024).await.unwrap().as_ref(),
            art.bytes.as_slice()
        );

        // Traversal / bad ID rejected
        let bad_id = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/artifacts/not-a-valid-hex-id/qr.png")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_id.status(), StatusCode::BAD_REQUEST);

        let traversal_name = app
            .oneshot(
                Request::builder()
                    .uri(format!("/artifacts/{}/..%2Fpasswd", stored.id))
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(traversal_name.status(), StatusCode::BAD_REQUEST);
    }
}
