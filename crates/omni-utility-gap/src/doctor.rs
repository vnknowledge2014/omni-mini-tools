//! Read-only pre-flight diagnostics for Omni Utility's GAP v2.0.1 configuration
//! (`CUA-003`, `CUA-007`, `CUA-008`, `CUA-016`, M17 LMAX runtime profile, M18 S1 router,
//! M20 `r7–r12` hardening / TLS & SQLite posture, M21 Adaptive Engine, and Cedar security posture).

use std::io::ErrorKind;
use std::path::Path;

use gap_core::config::{
    has_forbidden_cua_scheme, BranchProtocol, CuaIsolationMode, GapConfig, PeerTransportKind,
    Profile, RouterProviderConfig, DEFAULT_CUA_DENIED_APPS, MAX_CUA_MAX_SCREENSHOT_BYTES,
};
use gap_core::filters::SplitBlockBloomFilter;
use gap_core::hw_profile::{HardwareProfile, SimdTier, VectorQuantMode};
use gap_core::runtime_profile::RuntimeTopology;
use gap_core::transport_mode::{EndpointScheme, EndpointUri};
use gap_sec::manifest::ExecAllowList;
use serde::Serialize;

use crate::connector::SHARDED_BRANCHES;

/// GAP specification / upstream version targeted by this diagnostic report.
pub const GAP_TARGET_VERSION: &str = "2.0.1";

/// Outcome status of a single diagnostic check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
}

/// One structured diagnostic finding emitted by [`run_doctor`].
#[derive(Debug, Clone, Serialize)]
pub struct DoctorCheck {
    pub id: &'static str,
    pub status: CheckStatus,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

impl DoctorCheck {
    fn pass(id: &'static str, detail: impl Into<String>) -> Self {
        Self {
            id,
            status: CheckStatus::Pass,
            detail: detail.into(),
            remediation: None,
        }
    }

    fn warn(id: &'static str, detail: impl Into<String>, remediation: impl Into<String>) -> Self {
        Self {
            id,
            status: CheckStatus::Warn,
            detail: detail.into(),
            remediation: Some(remediation.into()),
        }
    }

    fn fail(id: &'static str, detail: impl Into<String>, remediation: impl Into<String>) -> Self {
        Self {
            id,
            status: CheckStatus::Fail,
            detail: detail.into(),
            remediation: Some(remediation.into()),
        }
    }
}

/// Full pre-flight diagnostic report produced by [`run_doctor`].
#[derive(Debug, Clone, Serialize)]
pub struct DoctorReport {
    pub gap_version: &'static str,
    pub config_path: String,
    pub ok: bool,
    pub passed: usize,
    pub warnings: usize,
    pub failed: usize,
    pub checks: Vec<DoctorCheck>,
}

impl DoctorReport {
    fn from_checks(config_path: &Path, checks: Vec<DoctorCheck>) -> Self {
        let passed = checks
            .iter()
            .filter(|c| c.status == CheckStatus::Pass)
            .count();
        let warnings = checks
            .iter()
            .filter(|c| c.status == CheckStatus::Warn)
            .count();
        let failed = checks
            .iter()
            .filter(|c| c.status == CheckStatus::Fail)
            .count();
        Self {
            gap_version: GAP_TARGET_VERSION,
            config_path: config_path.display().to_string(),
            ok: failed == 0,
            passed,
            warnings,
            failed,
            checks,
        }
    }
}

fn compiled_features_check() -> DoctorCheck {
    let cua = cfg!(feature = "cua");
    let federation_peer = cfg!(feature = "federation-peer");
    let tool_count = omni_utility_core::registry().len();
    DoctorCheck::pass(
        "features.compiled",
        format!(
            "cua={cua}, federation_peer={federation_peer}, sharded_branches={}, tools={tool_count}, meta_ops={}",
            SHARDED_BRANCHES.len(),
            crate::connector::META_OPS.len()
        ),
    )
}

struct PeerCheckTarget<'a> {
    label: &'a str,
    transport: PeerTransportKind,
    endpoint: &'a str,
    sha256: Option<&'a str>,
    ssh_identity_file: Option<&'a str>,
    ssh_known_hosts_file: Option<&'a str>,
}

fn check_single_peer_entry(
    target: &PeerCheckTarget<'_>,
    allowlist: &mut ExecAllowList,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    let label = target.label;
    let endpoint = target.endpoint;
    let sha256 = target.sha256;
    let ssh_identity_file = target.ssh_identity_file;
    let ssh_known_hosts_file = target.ssh_known_hosts_file;
    match target.transport {
        PeerTransportKind::Unix => {
            let parsed = match EndpointUri::parse(endpoint) {
                Ok(uri) if uri.scheme() == EndpointScheme::Unix => uri,
                Ok(_) => {
                    errors.push(format!(
                        "{label}: unix peer endpoint must use unix:///path/to.sock (FED-020)"
                    ));
                    return;
                }
                Err(err) => {
                    errors.push(format!(
                        "{label}: invalid unix peer endpoint: {err} (FED-020)"
                    ));
                    return;
                }
            };
            let Some(sock_str) = parsed.path() else {
                errors.push(format!(
                    "{label}: unix peer endpoint missing socket path (FED-020)"
                ));
                return;
            };
            match std::fs::symlink_metadata(Path::new(sock_str)) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    errors.push(format!(
                        "{label}: refusing symlinked UDS socket path `{sock_str}` (FED-020)"
                    ));
                }
                Ok(meta) => {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::FileTypeExt as _;
                        if !meta.file_type().is_socket() {
                            errors.push(format!(
                                "{label}: unix peer path `{sock_str}` is not a Unix domain socket (FED-020)"
                            ));
                        }
                    }
                    #[cfg(not(unix))]
                    let _ = meta;
                }
                Err(err) if err.kind() == ErrorKind::NotFound => {
                    warnings.push(format!(
                        "{label}: unix peer socket `{sock_str}` not currently listening"
                    ));
                }
                Err(err) => {
                    errors.push(format!(
                        "{label}: unable to inspect unix peer socket `{sock_str}` ({:?}) (FED-020)",
                        err.kind()
                    ));
                }
            }
        }
        PeerTransportKind::Stdio => {
            let parsed = match EndpointUri::parse(endpoint) {
                Ok(uri)
                    if matches!(uri.scheme(), EndpointScheme::Stdio | EndpointScheme::Exec)
                        && uri.host().is_none() =>
                {
                    uri
                }
                Ok(_) => {
                    errors.push(format!(
                        "{label}: stdio peer endpoint must use absolute stdio:///abs/path or exec:///abs/path (FED-021)"
                    ));
                    return;
                }
                Err(err) => {
                    errors.push(format!(
                        "{label}: invalid stdio peer endpoint: {err} (FED-021)"
                    ));
                    return;
                }
            };
            let Some(abs_path) = parsed.path().filter(|p| p.starts_with('/')) else {
                errors.push(format!(
                    "{label}: stdio peer endpoint missing absolute executable path (FED-021)"
                ));
                return;
            };
            let Some(expected_sha) = sha256 else {
                errors.push(format!(
                    "{label}: stdio peer binary `{abs_path}` missing pinned `sha256` (SEC-062)"
                ));
                return;
            };
            let bin_path = Path::new(abs_path);
            if let Err(err) = allowlist
                .register(bin_path, Some(expected_sha))
                .and_then(|_| allowlist.verify_before_launch(bin_path))
            {
                errors.push(format!(
                    "{label}: allow-list verification failed for `{abs_path}`: {err} (SEC-062)"
                ));
            }
        }
        PeerTransportKind::Ssh => {
            for (field, maybe_path) in [
                ("ssh_identity_file", ssh_identity_file),
                ("ssh_known_hosts_file", ssh_known_hosts_file),
            ] {
                let Some(path_str) = maybe_path else {
                    continue;
                };
                match std::fs::symlink_metadata(Path::new(path_str)) {
                    Ok(meta) if meta.file_type().is_symlink() => {
                        errors.push(format!(
                            "{label}: `{field}` `{path_str}` must not be a symlink (FED-022)"
                        ));
                    }
                    Ok(meta) if !meta.file_type().is_file() => {
                        errors.push(format!(
                            "{label}: `{field}` `{path_str}` must be a regular file (FED-022)"
                        ));
                    }
                    Ok(_) => {}
                    Err(err) if err.kind() == ErrorKind::NotFound => {
                        warnings.push(format!("{label}: `{field}` `{path_str}` not found on disk"));
                    }
                    Err(err) => {
                        errors.push(format!(
                            "{label}: unable to inspect `{field}` `{path_str}` ({:?}) (FED-022)",
                            err.kind()
                        ));
                    }
                }
            }
        }
        PeerTransportKind::Grpc | PeerTransportKind::Http => {}
    }
}

fn check_peer_branches(cfg: &GapConfig) -> DoctorCheck {
    let branch_peers: Vec<_> = cfg
        .branches
        .iter()
        .filter(|b| b.protocol == BranchProtocol::Peer)
        .collect();
    let fed_peers = &cfg.federation.peers;
    let total = branch_peers.len() + fed_peers.len();

    if total == 0 {
        let peer_state = if cfg!(feature = "federation-peer") {
            "adapter-peer compiled in (unix/stdio/ssh/grpc/http)"
        } else {
            "federation-peer feature disabled"
        };
        return DoctorCheck::pass(
            "branches.peers",
            format!("no declarative peer branches configured; {peer_state}"),
        );
    }

    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    if !branch_peers.is_empty() && !cfg!(feature = "federation-peer") {
        errors.push(
            "peer branches configured but `omni-utility-gap` was built without feature `federation-peer`"
                .to_owned(),
        );
    }

    let mut allowlist = ExecAllowList::new();
    for branch in &branch_peers {
        let Some(spec) = branch.peer.as_ref() else {
            errors.push(format!(
                "branches.{}: missing `[branches.peer]` section",
                branch.id
            ));
            continue;
        };
        let label = format!("branches.{}", branch.id);
        let target = PeerCheckTarget {
            label: &label,
            transport: spec.transport,
            endpoint: &spec.endpoint,
            sha256: spec.sha256.as_deref(),
            ssh_identity_file: spec.ssh_identity_file.as_deref(),
            ssh_known_hosts_file: spec.ssh_known_hosts_file.as_deref(),
        };
        check_single_peer_entry(&target, &mut allowlist, &mut errors, &mut warnings);
    }
    for peer in fed_peers {
        let label = format!("federation.peers.{}", peer.id);
        let target = PeerCheckTarget {
            label: &label,
            transport: peer.transport,
            endpoint: &peer.endpoint,
            sha256: peer.sha256.as_deref(),
            ssh_identity_file: peer.ssh_identity_file.as_deref(),
            ssh_known_hosts_file: peer.ssh_known_hosts_file.as_deref(),
        };
        check_single_peer_entry(&target, &mut allowlist, &mut errors, &mut warnings);
    }

    if !errors.is_empty() {
        DoctorCheck::fail(
            "branches.peers",
            format!("{total} peer entry(ies) checked: {}", errors.join("; ")),
            "Fix unix socket path/type, stdio absolute path + 64-hex sha256, SSH key/known_hosts files, or enable feature `federation-peer` (`FED-020`..`022`, `SEC-062`).",
        )
    } else if !warnings.is_empty() {
        DoctorCheck::warn(
            "branches.peers",
            format!(
                "{total} peer entry(ies) valid with warnings: {}",
                warnings.join("; ")
            ),
            "Start local Unix peer services and provision SSH identity/known_hosts files before routing traffic.",
        )
    } else {
        DoctorCheck::pass(
            "branches.peers",
            format!("{total} declarative peer entry(ies) verified (FED-020..022, SEC-062)"),
        )
    }
}

fn check_cua_branches(cfg: &GapConfig) -> DoctorCheck {
    let cua_branches: Vec<_> = cfg
        .branches
        .iter()
        .filter(|b| {
            matches!(
                b.protocol,
                BranchProtocol::Browser | BranchProtocol::Computer
            )
        })
        .collect();

    if cua_branches.is_empty() {
        let cua_state = if cfg!(feature = "cua") {
            "adapter-browser & adapter-computer compiled in"
        } else {
            "cua feature disabled"
        };
        return DoctorCheck::pass(
            "branches.cua",
            format!(
                "no CUA branches configured; {} Omni Utility branches active; {cua_state}",
                SHARDED_BRANCHES.len()
            ),
        );
    }

    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    if !cfg!(feature = "cua") {
        errors.push(
            "CUA branches configured but `omni-utility-gap` was built without feature `cua`"
                .to_owned(),
        );
    }

    for branch in &cua_branches {
        match branch.protocol {
            BranchProtocol::Browser => {
                let Some(spec) = branch.browser.as_ref() else {
                    errors.push(format!(
                        "browser branch `{}` is missing `[branches.browser]`",
                        branch.id
                    ));
                    continue;
                };
                if has_forbidden_cua_scheme(&spec.cdp_endpoint) {
                    errors.push(format!(
                        "browser branch `{}` uses forbidden URL scheme in `cdp_endpoint` (`CUA-003`)",
                        branch.id
                    ));
                }
                if spec.allowed_hosts.is_empty() {
                    warnings.push(format!(
                        "browser branch `{}` has empty `allowed_hosts` allowlist (`CUA-003`)",
                        branch.id
                    ));
                }
                if spec.max_screenshot_bytes > MAX_CUA_MAX_SCREENSHOT_BYTES {
                    errors.push(format!(
                        "browser branch `{}` exceeds MAX_CUA_MAX_SCREENSHOT_BYTES ({} > {MAX_CUA_MAX_SCREENSHOT_BYTES}, `CUA-007`)",
                        branch.id, spec.max_screenshot_bytes
                    ));
                }
                if spec.allow_screenshots && cfg.profile == Profile::Prod {
                    warnings.push(format!(
                        "browser branch `{}` enables `allow_screenshots` in prod (`CUA-007`)",
                        branch.id
                    ));
                }
                if !spec.mask_sensitive_fields && cfg.profile == Profile::Prod {
                    errors.push(format!(
                        "browser branch `{}` disables `mask_sensitive_fields` in prod (`CUA-005`)",
                        branch.id
                    ));
                }
            }
            BranchProtocol::Computer => {
                let Some(spec) = branch.computer.as_ref() else {
                    errors.push(format!(
                        "computer branch `{}` is missing `[branches.computer]`",
                        branch.id
                    ));
                    continue;
                };
                if spec.isolation == CuaIsolationMode::LocalDesktop {
                    if cfg.profile == Profile::Prod {
                        errors.push(format!(
                            "computer branch `{}` uses `isolation = \"local_desktop\"` in prod (`CUA-008`)",
                            branch.id
                        ));
                    } else {
                        warnings.push(format!(
                            "computer branch `{}` uses `isolation = \"local_desktop\"` in dev (`CUA-008`)",
                            branch.id
                        ));
                    }
                }
                if spec.allowed_apps.is_empty() {
                    errors.push(format!(
                        "computer branch `{}` has empty `allowed_apps` (`CUA-008`)",
                        branch.id
                    ));
                }
                for app in &spec.allowed_apps {
                    let lower = app.trim().to_ascii_lowercase();
                    if DEFAULT_CUA_DENIED_APPS.contains(&lower.as_str()) {
                        errors.push(format!(
                            "computer branch `{}` allowlists denied app `{app}` (`CUA-008`)",
                            branch.id
                        ));
                    }
                }
                if spec.max_screenshot_bytes > MAX_CUA_MAX_SCREENSHOT_BYTES {
                    errors.push(format!(
                        "computer branch `{}` exceeds MAX_CUA_MAX_SCREENSHOT_BYTES ({} > {MAX_CUA_MAX_SCREENSHOT_BYTES}, `CUA-007`)",
                        branch.id, spec.max_screenshot_bytes
                    ));
                }
                if spec.allow_screenshots && cfg.profile == Profile::Prod {
                    warnings.push(format!(
                        "computer branch `{}` enables `allow_screenshots` in prod (`CUA-007`)",
                        branch.id
                    ));
                }
                if !spec.mask_sensitive_fields && cfg.profile == Profile::Prod {
                    errors.push(format!(
                        "computer branch `{}` disables `mask_sensitive_fields` in prod (`CUA-005`)",
                        branch.id
                    ));
                }
            }
            _ => {}
        }
    }

    if !errors.is_empty() {
        DoctorCheck::fail(
            "branches.cua",
            format!(
                "{} CUA branch(es) checked: {}",
                cua_branches.len(),
                errors.join("; ")
            ),
            "Fix CUA branch isolation, URL scheme, app allowlist, masking, or enable feature `cua` (`CUA-003`/`005`/`007`/`008`/`016`).",
        )
    } else if !warnings.is_empty() {
        DoctorCheck::warn(
            "branches.cua",
            format!(
                "{} CUA branch(es) valid with warnings: {}",
                cua_branches.len(),
                warnings.join("; ")
            ),
            "Restrict `allowed_hosts`, prefer `isolation = \"sandboxed\"`, and keep `allow_screenshots = false` in prod.",
        )
    } else {
        DoctorCheck::pass(
            "branches.cua",
            format!(
                "{} CUA branch(es) validated cleanly against CUA-003/005/007/008/016",
                cua_branches.len()
            ),
        )
    }
}

fn check_runtime_profile(cfg: &GapConfig) -> DoctorCheck {
    let rt = &cfg.server.runtime;
    let fp = &cfg.gateway.fast_path;
    let mb = &cfg.exec.micro_batch;
    let summary = format!(
        "topology={:?}, shards={}, wait={:?}, tcp_nodelay={}, backlog={}, op_cache={}, pre_parse_cache={}, micro_batch={}",
        rt.topology,
        rt.effective_shards(),
        rt.wait_strategy,
        rt.tcp_nodelay,
        rt.listen_backlog,
        fp.operation_cache_enabled,
        fp.pre_parse_response_cache,
        mb.enabled
    );

    let mut warnings = Vec::new();
    if cfg.profile == Profile::Prod && rt.topology == RuntimeTopology::WorkStealing {
        warnings.push("prod profile uses `work_stealing` instead of `thread_per_core`".to_owned());
    }
    if cfg.server.http3_listen.is_some()
        && (cfg.server.tls_cert_secret.is_none() || cfg.server.tls_key_secret.is_none())
    {
        warnings.push(
            "`server.http3_listen` set without both `tls_cert_secret` and `tls_key_secret`"
                .to_owned(),
        );
    }

    if warnings.is_empty() {
        DoctorCheck::pass("runtime.lmax_profile", summary)
    } else {
        DoctorCheck::warn(
            "runtime.lmax_profile",
            format!("{summary}; warnings: {}", warnings.join("; ")),
            "Use `topology = \"thread_per_core\"` for prod throughput and configure TLS cert/key when enabling `http3_listen`.",
        )
    }
}

fn is_loopback_http(endpoint: &str) -> bool {
    let trimmed = endpoint.trim().to_ascii_lowercase();
    trimmed.starts_with("http://127.0.0.1")
        || trimmed.starts_with("http://localhost")
        || trimmed.starts_with("http://[::1]")
}

fn check_router_s1(cfg: &GapConfig) -> DoctorCheck {
    let provider = cfg.router.provider;
    if provider == RouterProviderConfig::Disabled {
        return DoctorCheck::pass(
            "router.s1",
            "local OmniUtilityDecisionService active (offline zero-token NOUL/YES_NO/CHOICE/SCORE)",
        );
    }

    let endpoint = cfg.router.endpoint.as_deref().unwrap_or("");
    let model = cfg.router.model.as_deref().unwrap_or("default");
    let detail = format!(
        "provider={provider:?}, model={model}, endpoint={endpoint}, pqc_tls_mode={:?}",
        cfg.router.pqc_tls_mode
    );

    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let is_cloud_provider = matches!(
        provider,
        RouterProviderConfig::Jev
            | RouterProviderConfig::JevLts
            | RouterProviderConfig::GeminiDecision1
            | RouterProviderConfig::GeminiDecisions
    );
    let is_cleartext_http = endpoint.trim().to_ascii_lowercase().starts_with("http://");
    if is_cleartext_http && is_cloud_provider {
        errors.push(format!(
            "cloud router endpoint `{endpoint}` uses cleartext `http://`; require `https://` (`RTE-049`, `SEC-075`)"
        ));
    } else if is_cleartext_http && !is_loopback_http(endpoint) {
        warnings.push("non-loopback remote router uses plaintext `http://`".to_owned());
    }
    if cfg.profile == Profile::Prod && is_cloud_provider && cfg.router.api_key_secret.is_none() {
        warnings.push("prod remote provider lacks `router.api_key_secret`".to_owned());
    }

    if !errors.is_empty() {
        DoctorCheck::fail(
            "router.s1",
            format!("{detail}; errors: {}", errors.join("; ")),
            "Switch cloud `router.endpoint` to `https://` with PQC TLS (`RTE-049`, `SEC-075`).",
        )
    } else if warnings.is_empty() {
        DoctorCheck::pass("router.s1", detail)
    } else {
        DoctorCheck::warn(
            "router.s1",
            format!("{detail}; warnings: {}", warnings.join("; ")),
            "Use `https://` with PQC TLS for remote S1 endpoints and set `router.api_key_secret` in prod.",
        )
    }
}

fn check_transport_tls_and_storage(config_path: &Path, cfg: &GapConfig) -> DoctorCheck {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let has_cert = cfg.server.tls_cert_secret.is_some();
    let has_key = cfg.server.tls_key_secret.is_some();
    if has_cert != has_key {
        errors.push(
            "incomplete TCP TLS config: specify both `server.tls_cert_secret` and `server.tls_key_secret`"
                .to_owned(),
        );
    } else if cfg.server.http3_listen.is_some() && !(has_cert && has_key) {
        let msg = "`server.http3_listen` is set without both `server.tls_cert_secret` and `server.tls_key_secret` (`OPS-005`)".to_owned();
        if cfg.profile == Profile::Prod {
            errors.push(msg);
        } else {
            warnings.push(msg);
        }
    }

    let raw_db = cfg.storage.sqlite_path.trim();
    let db_path = if Path::new(raw_db).is_absolute() {
        Path::new(raw_db).to_path_buf()
    } else {
        config_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .join(raw_db)
    };
    let mut db_summary = "sqlite_not_created".to_owned();
    if let Ok(meta) = std::fs::symlink_metadata(&db_path) {
        if meta.file_type().is_symlink() {
            errors.push(format!(
                "SQLite DB `{}` is a symlink (`SEC-040`)",
                db_path.display()
            ));
            db_summary = "sqlite_symlink".to_owned();
        } else {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                let mode = meta.permissions().mode() & 0o777;
                db_summary = format!("sqlite_mode={mode:#05o}");
                if mode & 0o077 != 0 {
                    let msg = format!(
                        "SQLite DB `{}` permissions are {mode:#05o}; expected 0600 or stricter (`SEC-040`)",
                        db_path.display()
                    );
                    if cfg.profile == Profile::Prod {
                        errors.push(msg);
                    } else {
                        warnings.push(msg);
                    }
                }
            }
            #[cfg(not(unix))]
            {
                db_summary = "sqlite_regular".to_owned();
            }
        }
    }

    let tls_summary = match (has_cert, has_key) {
        (true, true) => "tls=configured",
        (false, false) => "tls=unset",
        _ => "tls=incomplete",
    };

    if !errors.is_empty() {
        DoctorCheck::fail(
            "transport.tls_and_storage",
            format!("{tls_summary}, {db_summary}; errors: {}", errors.join("; ")),
            "Configure both TLS cert/key secrets, replace symlinked SQLite DBs, and run `chmod 0600` on SQLite files.",
        )
    } else if !warnings.is_empty() {
        DoctorCheck::warn(
            "transport.tls_and_storage",
            format!(
                "{tls_summary}, {db_summary}; warnings: {}",
                warnings.join("; ")
            ),
            "Configure both TLS cert/key secrets for HTTP/3 and tighten SQLite DB permissions to 0600.",
        )
    } else {
        DoctorCheck::pass(
            "transport.tls_and_storage",
            format!("{tls_summary}, {db_summary}"),
        )
    }
}

fn check_security_posture(config_path: &Path, cfg: &GapConfig) -> DoctorCheck {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let policy_raw = cfg.security.policy_dir.trim();
    let policy_path = if Path::new(policy_raw).is_absolute() {
        Path::new(policy_raw).to_path_buf()
    } else {
        config_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .join(policy_raw)
    };

    if policy_raw.is_empty() || !policy_path.is_dir() {
        errors.push(format!(
            "policy_dir `{}` does not exist or is not a directory",
            policy_path.display()
        ));
    } else {
        let mut has_cedar = false;
        let mut has_schema = false;
        if let Ok(entries) = std::fs::read_dir(&policy_path) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.ends_with(".cedar") {
                    has_cedar = true;
                } else if name.ends_with(".cedarschema") {
                    has_schema = true;
                }
            }
        }
        if !has_cedar {
            errors.push(format!(
                "policy_dir `{}` contains no `.cedar` files",
                policy_path.display()
            ));
        }
        if !has_schema {
            errors.push(format!(
                "policy_dir `{}` contains no `.cedarschema` files",
                policy_path.display()
            ));
        }
    }

    if cfg.profile == Profile::Prod && cfg.auth.allow_anonymous {
        errors.push("`auth.allow_anonymous = true` is forbidden in prod".to_owned());
    }
    if !cfg.security.four_eyes_approval {
        warnings
            .push("`security.four_eyes_approval = false` weakens approval separation".to_owned());
    }
    if cfg.profile == Profile::Prod && !cfg.gateway.graphql_disable_introspection {
        warnings.push(
            "`gateway.graphql_disable_introspection = false` in prod (anti-recon)".to_owned(),
        );
    }
    if cfg.profile == Profile::Prod && cfg.gateway.graphql_field_suggestions == Some(true) {
        warnings.push("`gateway.graphql_field_suggestions = true` in prod (anti-recon)".to_owned());
    }

    if !errors.is_empty() {
        DoctorCheck::fail(
            "security.cedar_and_posture",
            errors.join("; "),
            "Restore valid `.cedar`/`.cedarschema` policies in `security.policy_dir` and disable anonymous auth in prod.",
        )
    } else if !warnings.is_empty() {
        DoctorCheck::warn(
            "security.cedar_and_posture",
            warnings.join("; "),
            "Enable `four_eyes_approval`, disable GraphQL introspection, and disable field suggestions in prod.",
        )
    } else {
        DoctorCheck::pass(
            "security.cedar_and_posture",
            format!(
                "policy_dir=`{}`, profile={:?}, four_eyes={}, allow_anonymous={}",
                policy_path.display(),
                cfg.profile,
                cfg.security.four_eyes_approval,
                cfg.auth.allow_anonymous
            ),
        )
    }
}

fn simd_tier_label(tier: SimdTier) -> &'static str {
    match tier {
        SimdTier::Scalar => "scalar",
        SimdTier::Neon => "neon",
        SimdTier::NeonDotProd => "neon_dot_prod",
        SimdTier::Avx2 => "avx2",
        SimdTier::Avx512Vnni => "avx512_vnni",
    }
}

fn vector_quant_mode_label(mode: VectorQuantMode) -> &'static str {
    match mode {
        VectorQuantMode::Auto => "auto",
        VectorQuantMode::Float32 => "float32",
        VectorQuantMode::Sq8 => "sq8",
        VectorQuantMode::Binary1Bit => "binary_1bit",
    }
}

fn negative_only_filter_self_test() -> bool {
    const SENTINELS: &[&[u8]] = &[
        b"omni-utility:op:1",
        b"omni-utility:op:2",
        b"omni-utility:key:alpha",
        b"omni-utility:key:beta",
    ];
    let mut filter = SplitBlockBloomFilter::new(SENTINELS.len(), 0.01);
    for key in SENTINELS {
        filter.insert_bytes(key);
    }
    SENTINELS.iter().all(|key| filter.contains_bytes(key))
}

fn check_adaptive_engine(cfg: &GapConfig) -> DoctorCheck {
    let hw = HardwareProfile::detect();
    let engine = &cfg.engine;
    let hw_summary = format!(
        "simd_tier={} cache_line_bytes={} logical_cores={} recommended_hot_shards={} recommended_bg_threads={} bloom_semi_join={} idempotency_shield={} quantized_vector_mode={} redactor_automaton={} cedar_bitset_eval={} slot_pool_ring={} unsafe_policy=forbid",
        simd_tier_label(hw.simd_tier),
        hw.cache_line_bytes,
        hw.logical_cores,
        hw.recommended_hot_shards,
        hw.recommended_bg_threads,
        engine.bloom_semi_join,
        engine.idempotency_shield,
        vector_quant_mode_label(engine.quantized_vector_mode),
        engine.redactor_automaton,
        engine.cedar_bitset_eval,
        engine.slot_pool_ring,
    );

    if let Err(err) = engine.validate() {
        return DoctorCheck::fail(
            "engine.adaptive",
            format!("invalid [engine] configuration: {err}; {hw_summary}"),
            "set engine.semi_join_selectivity_threshold in 0.0..=1.0, engine.bloom_fpr in 1e-6..=0.5, and engine.max_bloom_bytes in 1024..=4194304",
        );
    }

    if !negative_only_filter_self_test() {
        return DoctorCheck::fail(
            "engine.adaptive",
            format!(
                "negative-only SplitBlockBloomFilter self-test reported false negative; {hw_summary}"
            ),
            "inspect gap-core SplitBlockBloomFilter hashing and block indexing (OPT-001, OPT-002)",
        );
    }

    DoctorCheck::pass(
        "engine.adaptive",
        format!(
            "{hw_summary} semi_join_selectivity_threshold={} bloom_fpr={} max_bloom_bytes={} filter_self_test=ok",
            engine.semi_join_selectivity_threshold, engine.bloom_fpr, engine.max_bloom_bytes
        ),
    )
}

/// Runs read-only GAP v2.0.1 diagnostics against `config_path`.
pub fn run_doctor(config_path: &Path) -> DoctorReport {
    let mut checks = Vec::new();
    let cfg = match GapConfig::load_from_path_with_process_env(config_path) {
        Ok(cfg) => {
            checks.push(DoctorCheck::pass(
                "config.parse",
                format!(
                    "parsed and validated `{}` (profile={:?}, branches={})",
                    config_path.display(),
                    cfg.profile,
                    cfg.branches.len()
                ),
            ));
            cfg
        }
        Err(err) => {
            checks.push(DoctorCheck::fail(
                "config.parse",
                err.to_string(),
                "Fix TOML syntax or GAP v2.0.1 config validation error before starting the gateway.",
            ));
            checks.push(compiled_features_check());
            return DoctorReport::from_checks(config_path, checks);
        }
    };

    checks.push(check_cua_branches(&cfg));
    checks.push(check_peer_branches(&cfg));
    checks.push(check_runtime_profile(&cfg));
    checks.push(check_adaptive_engine(&cfg));
    checks.push(check_router_s1(&cfg));
    checks.push(check_transport_tls_and_storage(config_path, &cfg));
    checks.push(check_security_posture(config_path, &cfg));
    checks.push(compiled_features_check());

    DoctorReport::from_checks(config_path, checks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_configs_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("workspace root")
            .join("configs")
    }

    #[test]
    fn doctor_passes_repo_dev_and_prod_configs() {
        let dev = run_doctor(&repo_configs_dir().join("gap.toml"));
        assert!(dev.ok, "dev doctor failed: {dev:?}");
        assert_eq!(dev.gap_version, "2.0.1");
        assert_eq!(dev.failed, 0);
        assert_eq!(dev.checks.len(), 9);
        assert!(dev
            .checks
            .iter()
            .any(|c| c.id == "branches.cua" && c.status == CheckStatus::Pass));
        assert!(dev
            .checks
            .iter()
            .any(|c| c.id == "branches.peers" && c.status == CheckStatus::Pass));
        assert!(dev.checks.iter().any(|c| {
            c.id == "engine.adaptive"
                && c.status == CheckStatus::Pass
                && c.detail.contains("filter_self_test=ok")
        }));

        let prod = run_doctor(&repo_configs_dir().join("gap.prod.toml"));
        assert!(prod.ok, "prod doctor failed: {prod:?}");
        assert_eq!(prod.gap_version, "2.0.1");
        assert_eq!(prod.failed, 0);
        assert_eq!(prod.checks.len(), 9);
        assert!(prod
            .checks
            .iter()
            .any(|c| c.id == "branches.peers" && c.status == CheckStatus::Pass));
        assert!(prod.checks.iter().any(|c| {
            c.id == "engine.adaptive"
                && c.status == CheckStatus::Pass
                && c.detail.contains("filter_self_test=ok")
        }));
    }

    #[test]
    fn doctor_flags_cua_local_desktop_in_prod_and_denied_app() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let base_prod = std::fs::read_to_string(repo_configs_dir().join("gap.prod.toml")).unwrap();
        let bad_local_desktop = tmp.path().join("bad_local.toml");
        std::fs::write(
            &bad_local_desktop,
            format!(
                "{base_prod}\n[[branches]]\nid = \"cua_desk\"\nprotocol = \"computer\"\ntrust = \"T2\"\n[branches.computer]\nisolation = \"local_desktop\"\nallow_local_desktop = true\nallowed_apps = [\"com.infiniteagentlabs.desktop\"]\n"
            ),
        )
        .unwrap();
        let report_local = run_doctor(&bad_local_desktop);
        assert!(
            !report_local.ok,
            "prod local_desktop must fail doctor: {report_local:?}"
        );
        assert!(
            report_local
                .checks
                .iter()
                .any(|c| c.detail.contains("local_desktop")),
            "expected local_desktop reason in {report_local:?}"
        );

        let base_dev = std::fs::read_to_string(repo_configs_dir().join("gap.toml")).unwrap();
        let bad_app = tmp.path().join("bad_app.toml");
        std::fs::write(
            &bad_app,
            format!(
                "{base_dev}\n[[branches]]\nid = \"cua_desk\"\nprotocol = \"computer\"\ntrust = \"T2\"\n[branches.computer]\nisolation = \"sandboxed\"\ndriver = \"sandboxed\"\nallowed_apps = [\"bash\"]\n"
            ),
        )
        .unwrap();
        let report_app = run_doctor(&bad_app);
        assert!(
            !report_app.ok,
            "denied app `bash` must fail doctor: {report_app:?}"
        );
    }

    #[test]
    fn doctor_passes_sandboxed_cua_browser_and_computer_config() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let policies_dst = tmp.path().join("policies");
        std::fs::create_dir_all(&policies_dst).unwrap();
        for fname in ["omni-utility.cedar", "schema.cedarschema"] {
            std::fs::copy(
                repo_configs_dir().join("policies").join(fname),
                policies_dst.join(fname),
            )
            .unwrap();
        }
        let base_dev = std::fs::read_to_string(repo_configs_dir().join("gap.toml")).unwrap();
        let cfg_path = tmp.path().join("cua.toml");
        std::fs::write(
            &cfg_path,
            format!(
                "{base_dev}\n\
[[branches]]\n\
id = \"cua_browser\"\n\
protocol = \"browser\"\n\
trust = \"T2\"\n\
[branches.browser]\n\
cdp_endpoint = \"ws://127.0.0.1:9222/devtools/browser\"\n\
allowed_hosts = [\"example.com\"]\n\
allow_screenshots = false\n\
mask_sensitive_fields = true\n\
\n\
[[branches]]\n\
id = \"cua_computer\"\n\
protocol = \"computer\"\n\
trust = \"T2\"\n\
[branches.computer]\n\
isolation = \"sandboxed\"\n\
driver = \"sandboxed\"\n\
allowed_apps = [\"com.infiniteagentlabs.desktop\"]\n\
allow_screenshots = false\n\
mask_sensitive_fields = true\n"
            ),
        )
        .unwrap();
        let report = run_doctor(&cfg_path);
        assert!(report.ok, "sandboxed CUA config must pass: {report:?}");
        assert_eq!(report.failed, 0);
        let cua = report
            .checks
            .iter()
            .find(|c| c.id == "branches.cua")
            .expect("branches.cua check");
        assert_eq!(cua.status, CheckStatus::Pass, "{cua:?}");
        assert!(cua.detail.contains("2 CUA branch(es)"));
    }

    #[test]
    fn doctor_v151_flags_cleartext_cloud_s1_half_tls_and_sqlite_symlink() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let policies_dst = tmp.path().join("policies");
        std::fs::create_dir_all(&policies_dst).unwrap();
        for fname in ["omni-utility.cedar", "schema.cedarschema"] {
            std::fs::copy(
                repo_configs_dir().join("policies").join(fname),
                policies_dst.join(fname),
            )
            .unwrap();
        }
        let base_dev = std::fs::read_to_string(repo_configs_dir().join("gap.toml")).unwrap();

        // 1. Cleartext http:// on cloud S1 provider fails closed.
        let s1_cfg = tmp.path().join("cleartext_s1.toml");
        std::fs::write(
            &s1_cfg,
            format!(
                "{base_dev}\n[router]\nprovider = \"gemini_decisions\"\nendpoint = \"http://generativelanguage.googleapis.com\"\n"
            ),
        )
        .unwrap();
        let s1_report = run_doctor(&s1_cfg);
        assert!(
            !s1_report.ok,
            "cleartext cloud S1 must fail doctor: {s1_report:?}"
        );
        let s1_check = s1_report
            .checks
            .iter()
            .find(|c| c.id == "router.s1")
            .expect("router.s1 check");
        assert_eq!(s1_check.status, CheckStatus::Fail, "{s1_check:?}");

        // 2. Half-configured TLS (cert without key) fails closed.
        let half_tls_cfg = tmp.path().join("half_tls.toml");
        let half_tls_raw = base_dev.replace(
            "shutdown_grace_ms = 5000",
            "shutdown_grace_ms = 5000\ntls_cert_secret = \"file:///tmp/cert.pem\"",
        );
        std::fs::write(&half_tls_cfg, half_tls_raw).unwrap();
        let half_tls_report = run_doctor(&half_tls_cfg);
        assert!(
            !half_tls_report.ok,
            "half TLS config must fail doctor: {half_tls_report:?}"
        );

        // 3. Symlinked SQLite DB fails closed on Unix.
        #[cfg(unix)]
        {
            let real_db = tmp.path().join("real.db");
            std::fs::write(&real_db, b"").unwrap();
            let link_db = tmp.path().join("link.db");
            std::os::unix::fs::symlink(&real_db, &link_db).unwrap();
            let sym_cfg = tmp.path().join("symlink_db.toml");
            let sym_raw = base_dev.replace(
                "sqlite_path = \".gap/state.db\"",
                &format!("sqlite_path = \"{}\"", link_db.display()),
            );
            std::fs::write(&sym_cfg, sym_raw).unwrap();
            let sym_report = run_doctor(&sym_cfg);
            assert!(
                !sym_report.ok,
                "symlink SQLite DB must fail doctor: {sym_report:?}"
            );
            let st_check = sym_report
                .checks
                .iter()
                .find(|c| c.id == "transport.tls_and_storage")
                .expect("transport.tls_and_storage check");
            assert_eq!(st_check.status, CheckStatus::Fail, "{st_check:?}");
        }
    }

    #[test]
    fn doctor_v201_validates_engine_adaptive_and_flags_bad_engine_bounds() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let policies_dst = tmp.path().join("policies");
        std::fs::create_dir_all(&policies_dst).unwrap();
        for fname in ["omni-utility.cedar", "schema.cedarschema"] {
            std::fs::copy(
                repo_configs_dir().join("policies").join(fname),
                policies_dst.join(fname),
            )
            .unwrap();
        }
        let base_dev = std::fs::read_to_string(repo_configs_dir().join("gap.toml")).unwrap();

        let bad_fpr = tmp.path().join("bad_fpr.toml");
        std::fs::write(
            &bad_fpr,
            base_dev.replace("bloom_fpr = 0.01", "bloom_fpr = 0.9"),
        )
        .unwrap();
        let bad_fpr_rep = run_doctor(&bad_fpr);
        assert!(
            !bad_fpr_rep.ok,
            "invalid bloom_fpr must fail doctor: {bad_fpr_rep:?}"
        );

        let bad_bytes = tmp.path().join("bad_bytes.toml");
        std::fs::write(
            &bad_bytes,
            base_dev.replace("max_bloom_bytes = 262144", "max_bloom_bytes = 512"),
        )
        .unwrap();
        let bad_bytes_rep = run_doctor(&bad_bytes);
        assert!(
            !bad_bytes_rep.ok,
            "invalid max_bloom_bytes must fail doctor: {bad_bytes_rep:?}"
        );

        let custom_cfg = tmp.path().join("custom_engine.toml");
        std::fs::write(
            &custom_cfg,
            base_dev
                .replace(
                    "quantized_vector_mode = \"auto\"",
                    "quantized_vector_mode = \"sq8\"",
                )
                .replace("max_bloom_bytes = 262144", "max_bloom_bytes = 65536")
                .replace("bloom_fpr = 0.01", "bloom_fpr = 0.005"),
        )
        .unwrap();
        let custom_rep = run_doctor(&custom_cfg);
        assert!(
            custom_rep.ok,
            "valid customized [engine] must pass doctor: {custom_rep:?}"
        );
        assert_eq!(custom_rep.checks.len(), 9);
        let engine_check = custom_rep
            .checks
            .iter()
            .find(|c| c.id == "engine.adaptive")
            .expect("engine.adaptive check");
        assert_eq!(engine_check.status, CheckStatus::Pass, "{engine_check:?}");
        assert!(engine_check.detail.contains("quantized_vector_mode=sq8"));
        assert!(engine_check.detail.contains("max_bloom_bytes=65536"));
        assert!(engine_check.detail.contains("filter_self_test=ok"));
    }

    #[test]
    fn doctor_v201_validates_declarative_local_peers_and_flags_bad_unix_stdio_ssh() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let policies_dst = tmp.path().join("policies");
        std::fs::create_dir_all(&policies_dst).unwrap();
        for fname in ["omni-utility.cedar", "schema.cedarschema"] {
            std::fs::copy(
                repo_configs_dir().join("policies").join(fname),
                policies_dst.join(fname),
            )
            .unwrap();
        }
        let base_dev = std::fs::read_to_string(repo_configs_dir().join("gap.toml")).unwrap();

        // 1. Valid stdio:// peer with matching SHA-256 passes.
        let bin_path = tmp.path().join("dummy-peer.sh");
        let body = b"#!/bin/sh\nexit 0\n";
        std::fs::write(&bin_path, body).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&bin_path, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let mut hasher = <sha2::Sha256 as sha2::Digest>::new();
        sha2::Digest::update(&mut hasher, body);
        let sha_hex = format!("{:x}", sha2::Digest::finalize(hasher));

        let ok_stdio = tmp.path().join("ok_stdio.toml");
        std::fs::write(
            &ok_stdio,
            format!(
                "{base_dev}\n[[branches]]\nid = \"stdio_ok\"\nprotocol = \"peer\"\n[branches.peer]\ntransport = \"stdio\"\nendpoint = \"stdio://{}\"\nsha256 = \"{sha_hex}\"\n",
                bin_path.display()
            ),
        )
        .unwrap();
        let ok_rep = run_doctor(&ok_stdio);
        assert!(ok_rep.ok, "valid stdio peer must pass doctor: {ok_rep:?}");
        assert_eq!(ok_rep.checks.len(), 9);
        assert!(ok_rep
            .checks
            .iter()
            .any(|c| c.id == "branches.peers" && c.status == CheckStatus::Pass));

        // 2. stdio:// peer with mismatched SHA-256 fails closed.
        let bad_sha = "0".repeat(64);
        let bad_stdio = tmp.path().join("bad_stdio.toml");
        std::fs::write(
            &bad_stdio,
            format!(
                "{base_dev}\n[[branches]]\nid = \"stdio_bad\"\nprotocol = \"peer\"\n[branches.peer]\ntransport = \"stdio\"\nendpoint = \"stdio://{}\"\nsha256 = \"{bad_sha}\"\n",
                bin_path.display()
            ),
        )
        .unwrap();
        let bad_rep = run_doctor(&bad_stdio);
        assert!(
            !bad_rep.ok,
            "mismatched stdio sha256 must fail: {bad_rep:?}"
        );
        assert!(bad_rep
            .checks
            .iter()
            .any(|c| c.id == "branches.peers" && c.status == CheckStatus::Fail));

        #[cfg(unix)]
        {
            // 3. unix:// peer pointing to a symlink fails (FED-020).
            let target_file = tmp.path().join("target.sock");
            std::fs::write(&target_file, b"").unwrap();
            let sym_sock = tmp.path().join("link.sock");
            std::os::unix::fs::symlink(&target_file, &sym_sock).unwrap();
            let sym_cfg = tmp.path().join("sym_unix.toml");
            std::fs::write(
                &sym_cfg,
                format!(
                    "{base_dev}\n[[branches]]\nid = \"unix_sym\"\nprotocol = \"peer\"\n[branches.peer]\ntransport = \"unix\"\nendpoint = \"unix://{}\"\n",
                    sym_sock.display()
                ),
            )
            .unwrap();
            let sym_rep = run_doctor(&sym_cfg);
            assert!(!sym_rep.ok, "symlinked unix peer must fail: {sym_rep:?}");
            assert!(sym_rep
                .checks
                .iter()
                .any(|c| c.id == "branches.peers" && c.detail.contains("symlink")));

            // 4. unix:// peer pointing to a regular file fails (FED-020).
            let file_cfg = tmp.path().join("file_unix.toml");
            std::fs::write(
                &file_cfg,
                format!(
                    "{base_dev}\n[[branches]]\nid = \"unix_file\"\nprotocol = \"peer\"\n[branches.peer]\ntransport = \"unix\"\nendpoint = \"unix://{}\"\n",
                    target_file.display()
                ),
            )
            .unwrap();
            let file_rep = run_doctor(&file_cfg);
            assert!(
                !file_rep.ok,
                "regular-file unix peer must fail: {file_rep:?}"
            );
            assert!(
                file_rep
                    .checks
                    .iter()
                    .any(|c| c.id == "branches.peers"
                        && c.detail.contains("not a Unix domain socket"))
            );
        }

        // 5. unix:// peer pointing to a non-existent socket warns cleanly.
        let missing_sock = tmp.path().join("missing.sock");
        let missing_cfg = tmp.path().join("missing_unix.toml");
        std::fs::write(
            &missing_cfg,
            format!(
                "{base_dev}\n[[branches]]\nid = \"unix_missing\"\nprotocol = \"peer\"\n[branches.peer]\ntransport = \"unix\"\nendpoint = \"unix://{}\"\n",
                missing_sock.display()
            ),
        )
        .unwrap();
        let missing_rep = run_doctor(&missing_cfg);
        assert!(
            missing_rep.ok && missing_rep.warnings >= 1,
            "missing unix socket should warn (not fail): {missing_rep:?}"
        );
        assert!(missing_rep
            .checks
            .iter()
            .any(|c| c.id == "branches.peers" && c.status == CheckStatus::Warn));

        // 6. ssh:// peer with shell-injection args fails config.parse (FED-022/TM-08).
        let ssh_cfg = tmp.path().join("bad_ssh.toml");
        std::fs::write(
            &ssh_cfg,
            format!(
                "{base_dev}\n[[branches]]\nid = \"ssh_bad\"\nprotocol = \"peer\"\n[branches.peer]\ntransport = \"ssh\"\nendpoint = \"ssh://ops@peer.internal/usr/bin/gap\"\nargs = [\"gap;id\"]\n"
            ),
        )
        .unwrap();
        let ssh_rep = run_doctor(&ssh_cfg);
        assert!(
            !ssh_rep.ok,
            "ssh shell-injection arg must fail config.parse: {ssh_rep:?}"
        );
        assert!(ssh_rep
            .checks
            .iter()
            .any(|c| c.id == "config.parse" && c.status == CheckStatus::Fail));
    }
}
