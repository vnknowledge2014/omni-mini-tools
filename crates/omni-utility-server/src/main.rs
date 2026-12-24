use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use gap_core::runtime_profile::RuntimeTopology;
use gap_core::transport_mode::{HttpServerModeConfig, TransportModesConfig};
use gap_server::assemble::ServerFile;
use gap_server::run::{init_tracing_with_redactor, serve_stdio, Shutdown};
use gap_server::CancellationToken;
use gap_transport::{serve, serve_thread_per_core, serve_tls, ServeOptions};
#[cfg(feature = "http3")]
use gap_transport::{serve_http3, Http3ServeOptions, DEFAULT_HTTP3_MAX_BODY_BYTES};
#[cfg(unix)]
use omni_utility_gap::serve_ngc_uds_with_ready;
use omni_utility_gap::{
    build_ngc_connector_default, build_omni_utility_gateway, build_omni_utility_http_router,
    build_omni_utility_http_router_from_state, default_local_ipc_socket, default_ngc_uds_socket,
    serve_ngc_stdio, OmniUtilityArtifactStore,
};
use tokio::net::TcpListener;

const DEFAULT_CONFIG_PATH: &str = "configs/gap.toml";

#[derive(Debug)]
struct CliArgs {
    config: PathBuf,
    stdio: bool,
    ngc_stdio: bool,
    ngc_uds: Option<String>,
    ngc_module: Option<String>,
    local_ipc: Option<String>,
    http_addr: Option<String>,
    http3_addr: Option<String>,
    no_http: bool,
    lan: bool,
    topology: Option<RuntimeTopology>,
    shards: Option<usize>,
    help: bool,
}

fn parse_topology(raw: &str) -> Result<RuntimeTopology, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "work_stealing" | "work-stealing" => Ok(RuntimeTopology::WorkStealing),
        "thread_per_core" | "thread-per-core" => Ok(RuntimeTopology::ThreadPerCore),
        other => Err(format!(
            "topology không hợp lệ: `{other}` (chọn `work_stealing` hoặc `thread_per_core`)"
        )),
    }
}

fn parse_shards(raw: &str) -> Result<usize, String> {
    let n: usize = raw
        .trim()
        .parse()
        .map_err(|_| format!("giá trị `--shards` không phải số nguyên dương: `{raw}`"))?;
    if !(1..=1024).contains(&n) {
        return Err(format!(
            "giá trị `--shards` phải nằm trong 1..=1024 (nhận được {n})"
        ));
    }
    Ok(n)
}

fn parse_args_from<I, S>(iter: I) -> Result<CliArgs, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let raw: Vec<String> = iter.into_iter().map(Into::into).collect();
    let mut args = raw.into_iter().peekable();
    let mut config: Option<PathBuf> = None;
    let mut stdio = false;
    let mut ngc_stdio = false;
    let mut ngc_uds: Option<String> = None;
    let mut ngc_module: Option<String> = None;
    let mut local_ipc: Option<String> = None;
    let mut http_addr: Option<String> = None;
    let mut http3_addr: Option<String> = None;
    let mut no_http = false;
    let mut lan = false;
    let mut topology: Option<RuntimeTopology> = None;
    let mut shards: Option<usize> = None;
    let mut help = false;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => help = true,
            "--stdio" => stdio = true,
            "--ngc-stdio" => ngc_stdio = true,
            "--ngc-uds" => {
                let next_is_val = args.peek().is_some_and(|next| !next.starts_with('-'));
                if next_is_val {
                    if let Some(val) = args.next() {
                        ngc_uds = Some(val);
                    }
                } else {
                    ngc_uds = Some(default_ngc_uds_socket().to_string_lossy().into_owned());
                }
            }
            "--ngc-module" => {
                let val = args.next().ok_or_else(|| {
                    "thiếu tên module sau `--ngc-module` (vd: all, text, meta, net)".to_string()
                })?;
                ngc_module = Some(val);
            }
            "--no-http" => no_http = true,
            "--lan" => lan = true,
            "--config" | "-c" => {
                let val = args
                    .next()
                    .ok_or_else(|| "thiếu đường dẫn sau `--config`".to_string())?;
                config = Some(PathBuf::from(val));
            }
            "--local-ipc" => {
                let next_is_val = args.peek().is_some_and(|next| !next.starts_with('-'));
                if next_is_val {
                    if let Some(val) = args.next() {
                        local_ipc = Some(val);
                    }
                } else {
                    local_ipc = Some(default_local_ipc_socket().to_string_lossy().into_owned());
                }
            }
            "--http" => {
                let val = args.next().ok_or_else(|| {
                    "thiếu địa chỉ sau `--http` (vd: 127.0.0.1:37712)".to_string()
                })?;
                http_addr = Some(val);
            }
            "--http3" => {
                let val = args.next().ok_or_else(|| {
                    "thiếu địa chỉ sau `--http3` (vd: 127.0.0.1:37715)".to_string()
                })?;
                http3_addr = Some(val);
            }
            "--topology" => {
                let val = args.next().ok_or_else(|| {
                    "thiếu giá trị sau `--topology` (chọn `work_stealing` hoặc `thread_per_core`)"
                        .to_string()
                })?;
                topology = Some(parse_topology(&val)?);
            }
            "--shards" => {
                let val = args
                    .next()
                    .ok_or_else(|| "thiếu số luồng sau `--shards` (1..=1024)".to_string())?;
                shards = Some(parse_shards(&val)?);
            }
            _ => {
                if let Some(v) = arg.strip_prefix("--config=") {
                    config = Some(PathBuf::from(v));
                } else if let Some(v) = arg.strip_prefix("--ngc-uds=") {
                    ngc_uds = Some(v.to_string());
                } else if let Some(v) = arg.strip_prefix("--ngc-module=") {
                    ngc_module = Some(v.to_string());
                } else if let Some(v) = arg.strip_prefix("--local-ipc=") {
                    local_ipc = Some(v.to_string());
                } else if let Some(v) = arg.strip_prefix("--http=") {
                    http_addr = Some(v.to_string());
                } else if let Some(v) = arg.strip_prefix("--http3=") {
                    http3_addr = Some(v.to_string());
                } else if let Some(v) = arg.strip_prefix("--topology=") {
                    topology = Some(parse_topology(v)?);
                } else if let Some(v) = arg.strip_prefix("--shards=") {
                    shards = Some(parse_shards(v)?);
                } else if arg.starts_with('-') {
                    return Err(format!("tùy chọn không hợp lệ: `{arg}`"));
                } else if config.is_none() {
                    config = Some(PathBuf::from(arg));
                } else {
                    return Err(format!("tham số dư thừa: `{arg}`"));
                }
            }
        }
    }

    if (http_addr.is_some() || http3_addr.is_some()) && no_http {
        return Err("không thể dùng đồng thời `--http`/`--http3` và `--no-http`".to_string());
    }
    if ngc_stdio && ngc_uds.is_some() {
        return Err("không thể dùng đồng thời `--ngc-stdio` và `--ngc-uds`".to_string());
    }
    if (ngc_stdio || ngc_uds.is_some())
        && (stdio || local_ipc.is_some() || http_addr.is_some() || http3_addr.is_some() || lan)
    {
        return Err(
            "chế độ `--ngc-stdio`/`--ngc-uds` không thể kết hợp với `--stdio`/`--local-ipc`/`--http`/`--http3`/`--lan`"
                .to_string(),
        );
    }

    Ok(CliArgs {
        config: config.unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG_PATH)),
        stdio,
        ngc_stdio,
        ngc_uds,
        ngc_module,
        local_ipc,
        http_addr,
        http3_addr,
        no_http,
        lan,
        topology,
        shards,
        help,
    })
}

fn parse_args() -> Result<CliArgs, String> {
    parse_args_from(std::env::args().skip(1))
}

fn print_usage() {
    eprintln!(
        "Omni Utility GAP v2.0.1 Gateway Server (522 công cụ + 5 meta-ops trên 12 nhánh + tùy chọn CUA T2)\n\
         \n\
         CÁCH DÙNG / USAGE:\n\
         \tomni-utility-server [OPTIONS] [CONFIG_PATH]\n\
         \n\
         TÙY CHỌN / OPTIONS:\n\
         \t-c, --config <PATH>            Đường dẫn file gap.toml (mặc định: {DEFAULT_CONFIG_PATH})\n\
         \t    --stdio                    Chạy phiên JSON-RPC/GAP-QL đơn trên stdin/stdout (logs ra stderr)\n\
         \t    --ngc-stdio                Chạy inbound NGC subgraph serverless NDJSON-RPC 2.0 trên stdin/stdout (FED-021)\n\
         \t    --ngc-uds [<SOCK>]         Chạy inbound NGC subgraph qua Unix Domain Socket 0600 + peer_cred (FED-020)\n\
         \t    --ngc-module <MOD>         Chọn module cho --ngc-stdio/--ngc-uds (mặc định: all = 527 ops)\n\
         \t    --local-ipc [<SOCK>]       Bật Unix Domain Socket IPC (hỗ trợ NDJSON + GAPB v1 binary)\n\
         \t    --http <ADDR>              Bật HTTP/gRPC/MCP/A2A/Artifacts trên <ADDR>\n\
         \t    --http3 <ADDR>             Bật dual-stack HTTP/3 (UDP) (cần build với --features http3 + TLS)\n\
         \t    --no-http                  Tắt HTTP server (chạy với --local-ipc hoặc --lan)\n\
         \t    --lan                      Bật offline hybrid-PQC LAN transport từ cấu hình\n\
         \t    --topology <MODE>          Chọn scheduler HTTP: work_stealing | thread_per_core (SO_REUSEPORT)\n\
         \t    --shards <N>               Số OS shard/thread cho thread_per_core (1..=1024)\n\
         \t-h, --help                     Hiển thị hướng dẫn này"
    );
}

async fn resolve_socket_addr(raw: &str) -> std::io::Result<SocketAddr> {
    if let Ok(addr) = raw.parse::<SocketAddr>() {
        return Ok(addr);
    }
    tokio::net::lookup_host(raw)
        .await?
        .next()
        .ok_or_else(|| std::io::Error::other(format!("không phân giải được địa chỉ `{raw}`")))
}

fn resolve_blob_dir(base_dir: &Path, raw: &str) -> PathBuf {
    let p = Path::new(raw);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base_dir.join(p)
    }
}

fn strip_unix_prefix(raw: &str) -> PathBuf {
    PathBuf::from(raw.strip_prefix("unix://").unwrap_or(raw))
}

fn run_ngc_mode(cli: &CliArgs) -> ExitCode {
    let prefer_cwd = cli.ngc_stdio;
    let connector = match build_ngc_connector_default(cli.ngc_module.as_deref(), None, prefer_cwd) {
        Ok(c) => c,
        Err(err) => {
            eprintln!("omni-utility-server (ngc): {err}");
            return ExitCode::from(2);
        }
    };

    let rt_res = if cli.ngc_stdio {
        tokio::runtime::Builder::new_current_thread()
            .max_blocking_threads(4)
            .enable_all()
            .build()
    } else {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
    };
    let rt = match rt_res {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("omni-utility-server (ngc): không thể khởi tạo runtime: {err}");
            return ExitCode::from(1);
        }
    };

    let module_label = cli
        .ngc_module
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("all")
        .to_ascii_lowercase();
    let op_count = connector.description().operations.len();
    let branch_id = connector.branch_id().to_owned();

    let res = if cli.ngc_stdio {
        rt.block_on(async move {
            let cancel = CancellationToken::new();
            let draining = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let shutdown = Shutdown::os(draining)?;
            let cancel_for_sig = cancel.clone();
            shutdown
                .drive(|trigger| async move {
                    let sig = tokio::spawn(async move {
                        trigger.await;
                        cancel_for_sig.cancel();
                    });
                    let out = serve_ngc_stdio(connector, cancel).await;
                    sig.abort();
                    out
                })
                .await
        })
    } else {
        #[cfg(unix)]
        {
            let sock_raw = cli.ngc_uds.as_deref().expect("checked ngc_uds is Some");
            let sock_path = strip_unix_prefix(sock_raw);
            rt.block_on(async move {
                let cancel = CancellationToken::new();
                let draining = Arc::new(std::sync::atomic::AtomicBool::new(false));
                let shutdown = Shutdown::os(draining)?;
                let cancel_for_sig = cancel.clone();
                shutdown
                    .drive(|trigger| async move {
                        let sig = tokio::spawn(async move {
                            trigger.await;
                            cancel_for_sig.cancel();
                        });
                        let out = serve_ngc_uds_with_ready(&sock_path, connector, cancel, |p| {
                            use std::io::Write as _;
                            println!(
                                "{{\"status\":\"running\",\"protocol\":\"ngc-uds\",\"socket\":\"{}\",\"branch_id\":\"{}\",\"module\":\"{}\",\"operations\":{}}}",
                                p.display(),
                                branch_id,
                                module_label,
                                op_count
                            );
                            let _ = std::io::stdout().flush();
                        })
                        .await;
                        sig.abort();
                        out
                    })
                    .await
            })
        }
        #[cfg(not(unix))]
        {
            let _ = (op_count, branch_id, module_label);
            eprintln!("omni-utility-server: `--ngc-uds` chỉ hỗ trợ trên Unix");
            return ExitCode::from(2);
        }
    };

    if let Err(err) = res {
        eprintln!("omni-utility-server (ngc): lỗi thực thi: {err}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let cli = match parse_args() {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("omni-utility-server: {msg}");
            print_usage();
            return ExitCode::from(2);
        }
    };

    if cli.help {
        print_usage();
        return ExitCode::SUCCESS;
    }

    if cli.ngc_stdio || cli.ngc_uds.is_some() {
        return run_ngc_mode(&cli);
    }

    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("omni-utility-server: không thể khởi tạo Tokio runtime: {err}");
            return ExitCode::from(1);
        }
    };
    rt.block_on(run_gateway(cli))
}

#[derive(Debug, Clone)]
struct AgentStartupTelemetry {
    s1_compiled: bool,
    s1_router: String,
    a2a_llm_enabled: bool,
    primary_provider: String,
    primary_model: String,
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn read_agent_startup_telemetry() -> AgentStartupTelemetry {
    let s1_compiled = cfg!(feature = "s1");
    let s1_router =
        non_empty_env("OMNI_UTILITY_S1_DECISION_PROVIDER").unwrap_or_else(|| "disabled".to_owned());
    let a2a_llm_enabled = non_empty_env("OMNI_UTILITY_A2A_LLM").is_some_and(|v| v == "1");
    let (primary_provider, primary_model) =
        match omni_utility_agent::resolve_provider_chain(None, None, None, &[]) {
            Ok(chain) => match chain.into_iter().next() {
                Some(primary) => {
                    let kind = primary
                        .provider_kind()
                        .map_or(primary.kind, |k| k.canonical_name().to_owned());
                    let model = if primary.model.trim().is_empty() {
                        "default".to_owned()
                    } else {
                        primary.model
                    };
                    (kind, model)
                }
                None => ("ollama".to_owned(), "gemma4:31b-cloud".to_owned()),
            },
            Err(_) => {
                let fallback_provider = non_empty_env("OMNI_UTILITY_LLM_PROVIDER")
                    .unwrap_or_else(|| "invalid".to_owned());
                (fallback_provider, "unresolved".to_owned())
            }
        };
    AgentStartupTelemetry {
        s1_compiled,
        s1_router,
        a2a_llm_enabled,
        primary_provider,
        primary_model,
    }
}

async fn run_gateway(cli: CliArgs) -> ExitCode {
    let server_file = match ServerFile::load(&cli.config) {
        Ok(sf) => sf,
        Err(err) => {
            eprintln!(
                "omni-utility-server: không thể nạp cấu hình `{}`: {err}",
                cli.config.display()
            );
            return ExitCode::from(2);
        }
    };

    init_tracing_with_redactor(
        &server_file.config().telemetry,
        Arc::clone(server_file.secret_redactor()),
    );

    let blob_dir = resolve_blob_dir(
        server_file.base_dir(),
        &server_file.config().storage.blob_dir,
    );
    let artifact_store = match OmniUtilityArtifactStore::new(&blob_dir) {
        Ok(store) => Arc::new(store),
        Err(err) => {
            eprintln!(
                "omni-utility-server: không thể khởi tạo artifact store tại `{}`: {err}",
                blob_dir.display()
            );
            return ExitCode::from(1);
        }
    };

    let gw = match build_omni_utility_gateway(server_file, Arc::clone(&artifact_store)).await {
        Ok(gw) => gw,
        Err(err) => {
            eprintln!("omni-utility-server: khởi tạo GAP gateway thất bại: {err}");
            return ExitCode::from(1);
        }
    };

    if cli.stdio {
        if let Err(err) = serve_stdio(gw.assembled()).await {
            eprintln!("omni-utility-server (--stdio): lỗi thực thi: {err}");
            return ExitCode::from(1);
        }
        return ExitCode::SUCCESS;
    }

    let mut modes = gw.assembled().config.transport_modes.clone();
    if let Some(sock) = cli.local_ipc {
        modes.local_ipc.enabled = true;
        modes.local_ipc.unix_socket = Some(sock);
    }
    if cli.lan {
        modes.offline_lan.enabled = true;
    }

    let http_enabled = if cli.no_http {
        false
    } else if cli.http_addr.is_some() {
        true
    } else {
        modes.http_server.enabled
    };
    let http_listen = cli
        .http_addr
        .or_else(|| modes.http_server.listen_override.clone())
        .unwrap_or_else(|| gw.assembled().config.server.listen.clone());

    // Disable TransportModeController's built-in HTTP listener because we bind
    // `build_omni_utility_http_router` directly so `/artifacts/{id}/{filename}` is mounted.
    let mut controller_modes = modes;
    controller_modes.http_server = HttpServerModeConfig {
        enabled: false,
        listen_override: None,
    };

    if controller_modes.local_ipc.enabled || controller_modes.offline_lan.enabled {
        if let Err(err) = gw.set_transport_modes(controller_modes.clone()).await {
            eprintln!("omni-utility-server: không thể bật local_ipc/offline_lan: {err}");
            return ExitCode::from(1);
        }
    }

    let shutdown = match Shutdown::os(Arc::clone(&gw.assembled().draining)) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("omni-utility-server: không thể đăng ký signal handler: {err}");
            return ExitCode::from(1);
        }
    };

    let generation = gw.assembled().snapshot_handle.generation();
    let branch_count = gw.assembled().snapshot_handle.pin().branches.len();
    let snapshot_cache = gw.snapshot_cache_status().clone();
    let cua_adapters = cfg!(feature = "cua");
    let hw = &gw.assembled().app_state.hardware_profile;
    let eng = &gw.assembled().app_state.engine_config;
    let agent_telemetry = read_agent_startup_telemetry();

    let run_res = if http_enabled {
        let rt_cfg = gw.assembled().config.server.runtime.clone();
        let fp_cfg = gw.assembled().config.gateway.fast_path.clone();
        let h3_listen = cli
            .http3_addr
            .or_else(|| gw.assembled().config.server.http3_listen.clone());

        #[cfg(not(feature = "http3"))]
        if let Some(ref h3_addr) = h3_listen {
            eprintln!(
                "omni-utility-server: HTTP/3 (`{h3_addr}` / `server.http3_listen`) yêu cầu build với `--features http3`"
            );
            let _ = gw.set_transport_modes(disabled_modes()).await;
            return ExitCode::from(2);
        }

        #[cfg_attr(not(feature = "http3"), allow(unused_mut))]
        let mut serve_opts = ServeOptions {
            shutdown_grace: Duration::from_millis(gw.assembled().config.server.shutdown_grace_ms),
            tcp_nodelay: rt_cfg.tcp_nodelay,
            listen_backlog: i32::try_from(rt_cfg.listen_backlog)
                .unwrap_or_else(|_| ServeOptions::default().listen_backlog),
            ..ServeOptions::default()
        };

        #[cfg(feature = "http3")]
        let h3_pair = if let Some(ref h3_raw) = h3_listen {
            let h3_addr = match resolve_socket_addr(h3_raw).await {
                Ok(a) => a,
                Err(err) => {
                    eprintln!(
                        "omni-utility-server: không thể phân giải địa chỉ HTTP/3 `{h3_raw}`: {err}"
                    );
                    let _ = gw.set_transport_modes(disabled_modes()).await;
                    return ExitCode::from(1);
                }
            };
            let Some(tls) = gw.assembled().http3_tls().cloned() else {
                eprintln!(
                    "omni-utility-server: HTTP/3 (`{h3_raw}`) yêu cầu cấu hình TLS (`tls_cert_secret` + `tls_key_secret`)"
                );
                let _ = gw.set_transport_modes(disabled_modes()).await;
                return ExitCode::from(2);
            };
            let udp_socket = match std::net::UdpSocket::bind(h3_addr) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("omni-utility-server: không thể bind UDP HTTP/3 `{h3_addr}`: {err}");
                    let _ = gw.set_transport_modes(disabled_modes()).await;
                    return ExitCode::from(1);
                }
            };
            let h3_port = match udp_socket.local_addr() {
                Ok(a) => a.port(),
                Err(err) => {
                    eprintln!("omni-utility-server: không thể đọc local_addr UDP HTTP/3: {err}");
                    let _ = gw.set_transport_modes(disabled_modes()).await;
                    return ExitCode::from(1);
                }
            };
            serve_opts.alt_svc_h3_port = Some(h3_port);
            let max_body = usize::try_from(gw.assembled().config.limits.max_request_body_bytes)
                .unwrap_or(DEFAULT_HTTP3_MAX_BODY_BYTES);
            let h3_options = Http3ServeOptions {
                serve: serve_opts,
                max_request_body_bytes: max_body,
            };
            Some((udp_socket, tls, h3_port, h3_options))
        } else {
            None
        };

        let effective_topology = cli.topology.unwrap_or(rt_cfg.topology);
        let effective_shards = cli.shards.unwrap_or_else(|| rt_cfg.effective_shards());
        let tcp_tls = gw.assembled().tcp_tls().cloned();

        match effective_topology {
            RuntimeTopology::ThreadPerCore => {
                let addr = match resolve_socket_addr(&http_listen).await {
                    Ok(a) => a,
                    Err(err) => {
                        eprintln!(
                            "omni-utility-server: không thể phân giải địa chỉ `{http_listen}`: {err}"
                        );
                        let _ = gw.set_transport_modes(disabled_modes()).await;
                        return ExitCode::from(1);
                    }
                };
                let cancel = CancellationToken::new();
                let app_state = Arc::clone(&gw.assembled().app_state);
                let store_for_factory = Arc::clone(&artifact_store);
                let (bound_addr, tpc_handle) = match serve_thread_per_core(
                    addr,
                    effective_shards,
                    move || {
                        build_omni_utility_http_router_from_state(
                            Arc::clone(&app_state),
                            Arc::clone(&store_for_factory),
                        )
                    },
                    cancel.clone(),
                    serve_opts,
                    tcp_tls,
                ) {
                    Ok(pair) => pair,
                    Err(err) => {
                        eprintln!(
                            "omni-utility-server: không thể khởi tạo Thread-per-Core `{http_listen}` ({effective_shards} shards): {err}"
                        );
                        let _ = gw.set_transport_modes(disabled_modes()).await;
                        return ExitCode::from(1);
                    }
                };
                #[cfg(feature = "http3")]
                let h3_port_log = h3_pair.as_ref().map(|p| p.2);
                #[cfg(not(feature = "http3"))]
                let h3_port_log: Option<u16> = None;
                tracing::info!(
                    listen = %bound_addr,
                    http3_port = h3_port_log,
                    generation,
                    branch_count,
                    snapshot_cache = ?snapshot_cache,
                    cua_adapters,
                    topology = "thread_per_core",
                    shards = effective_shards,
                    wait_strategy = ?rt_cfg.wait_strategy,
                    tcp_nodelay = serve_opts.tcp_nodelay,
                    listen_backlog = serve_opts.listen_backlog,
                    operation_cache = fp_cfg.operation_cache_enabled,
                    pre_parse_cache = fp_cfg.pre_parse_response_cache,
                    router_provider = ?gw.assembled().config.router.provider,
                    s1_compiled = agent_telemetry.s1_compiled,
                    s1_router = %agent_telemetry.s1_router,
                    a2a_llm_enabled = agent_telemetry.a2a_llm_enabled,
                    primary_provider = %agent_telemetry.primary_provider,
                    primary_model = %agent_telemetry.primary_model,
                    local_ipc = ?controller_modes.local_ipc.unix_socket.as_deref().filter(|_| controller_modes.local_ipc.enabled),
                    offline_lan = controller_modes.offline_lan.enabled,
                    simd_tier = ?hw.simd_tier,
                    cache_line_bytes = hw.cache_line_bytes,
                    recommended_hot_shards = hw.recommended_hot_shards,
                    quantized_vector_mode = ?eng.quantized_vector_mode,
                    redactor_automaton = eng.redactor_automaton,
                    cedar_bitset_eval = eng.cedar_bitset_eval,
                    bloom_semi_join = eng.bloom_semi_join,
                    idempotency_shield = eng.idempotency_shield,
                    "Omni Utility GAP v2.0.1 Thread-per-Core server đang lắng nghe"
                );
                #[cfg(feature = "http3")]
                let h3_state = Arc::clone(&gw.assembled().app_state);
                #[cfg(feature = "http3")]
                let h3_store = Arc::clone(&artifact_store);
                shutdown
                    .drive(|trigger| async move {
                        let signal_relay = {
                            let stop = cancel.clone();
                            async move {
                                trigger.await;
                                stop.cancel();
                                Ok::<(), std::io::Error>(())
                            }
                        };
                        #[cfg(feature = "http3")]
                        match h3_pair {
                            Some((udp_socket, tls, _port, h3_options)) => {
                                let h3_app =
                                    build_omni_utility_http_router_from_state(h3_state, h3_store);
                                let h3_cancel = cancel.child_token();
                                tokio::try_join!(
                                    signal_relay,
                                    tpc_handle.join_async(),
                                    serve_http3(
                                        udp_socket,
                                        tls,
                                        h3_app,
                                        async move { h3_cancel.cancelled().await },
                                        h3_options,
                                    ),
                                )?;
                            }
                            None => {
                                tokio::try_join!(signal_relay, tpc_handle.join_async())?;
                            }
                        }
                        #[cfg(not(feature = "http3"))]
                        tokio::try_join!(signal_relay, tpc_handle.join_async())?;
                        Ok(())
                    })
                    .await
            }
            RuntimeTopology::WorkStealing => {
                let listener = match TcpListener::bind(&http_listen).await {
                    Ok(l) => l,
                    Err(err) => {
                        eprintln!(
                            "omni-utility-server: không thể bind HTTP `{http_listen}`: {err}"
                        );
                        let _ = gw.set_transport_modes(disabled_modes()).await;
                        return ExitCode::from(1);
                    }
                };
                let bound_addr = listener
                    .local_addr()
                    .map_or(http_listen.clone(), |a| a.to_string());
                #[cfg(feature = "http3")]
                let h3_port_log = h3_pair.as_ref().map(|p| p.2);
                #[cfg(not(feature = "http3"))]
                let h3_port_log: Option<u16> = None;
                tracing::info!(
                    listen = %bound_addr,
                    http3_port = h3_port_log,
                    generation,
                    branch_count,
                    snapshot_cache = ?snapshot_cache,
                    cua_adapters,
                    topology = "work_stealing",
                    wait_strategy = ?rt_cfg.wait_strategy,
                    tcp_nodelay = serve_opts.tcp_nodelay,
                    listen_backlog = serve_opts.listen_backlog,
                    operation_cache = fp_cfg.operation_cache_enabled,
                    pre_parse_cache = fp_cfg.pre_parse_response_cache,
                    router_provider = ?gw.assembled().config.router.provider,
                    s1_compiled = agent_telemetry.s1_compiled,
                    s1_router = %agent_telemetry.s1_router,
                    a2a_llm_enabled = agent_telemetry.a2a_llm_enabled,
                    primary_provider = %agent_telemetry.primary_provider,
                    primary_model = %agent_telemetry.primary_model,
                    local_ipc = ?controller_modes.local_ipc.unix_socket.as_deref().filter(|_| controller_modes.local_ipc.enabled),
                    offline_lan = controller_modes.offline_lan.enabled,
                    simd_tier = ?hw.simd_tier,
                    cache_line_bytes = hw.cache_line_bytes,
                    recommended_hot_shards = hw.recommended_hot_shards,
                    quantized_vector_mode = ?eng.quantized_vector_mode,
                    redactor_automaton = eng.redactor_automaton,
                    cedar_bitset_eval = eng.cedar_bitset_eval,
                    bloom_semi_join = eng.bloom_semi_join,
                    idempotency_shield = eng.idempotency_shield,
                    "Omni Utility GAP v2.0.1 server đang lắng nghe"
                );

                let app = build_omni_utility_http_router(&gw, Arc::clone(&artifact_store));
                shutdown
                    .drive(|trigger| async move {
                        #[cfg(feature = "http3")]
                        if let Some((udp_socket, tls, _port, h3_options)) = h3_pair {
                            let h3_app = app.clone();
                            let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
                            let mut tcp_rx = stop_rx.clone();
                            let mut h3_rx = stop_rx;
                            let tcp_stop = async move {
                                let _ = tcp_rx.wait_for(|&stopped| stopped).await;
                            };
                            let h3_stop = async move {
                                let _ = h3_rx.wait_for(|&stopped| stopped).await;
                            };
                            let signal_relay = async move {
                                trigger.await;
                                let _ = stop_tx.send(true);
                                Ok::<(), std::io::Error>(())
                            };
                            match tcp_tls {
                                Some(t) => {
                                    tokio::try_join!(
                                        signal_relay,
                                        serve_tls(listener, app, tcp_stop, serve_opts, t),
                                        serve_http3(udp_socket, tls, h3_app, h3_stop, h3_options),
                                    )?;
                                }
                                None => {
                                    tokio::try_join!(
                                        signal_relay,
                                        serve(listener, app, tcp_stop, serve_opts),
                                        serve_http3(udp_socket, tls, h3_app, h3_stop, h3_options),
                                    )?;
                                }
                            }
                            return Ok(());
                        }
                        match tcp_tls {
                            Some(tls) => serve_tls(listener, app, trigger, serve_opts, tls).await,
                            None => serve(listener, app, trigger, serve_opts).await,
                        }
                    })
                    .await
            }
        }
    } else if controller_modes.local_ipc.enabled || controller_modes.offline_lan.enabled {
        tracing::info!(
            generation,
            branch_count,
            snapshot_cache = ?snapshot_cache,
            cua_adapters,
            router_provider = ?gw.assembled().config.router.provider,
            s1_compiled = agent_telemetry.s1_compiled,
            s1_router = %agent_telemetry.s1_router,
            a2a_llm_enabled = agent_telemetry.a2a_llm_enabled,
            primary_provider = %agent_telemetry.primary_provider,
            primary_model = %agent_telemetry.primary_model,
            local_ipc = ?controller_modes.local_ipc.unix_socket.as_deref().filter(|_| controller_modes.local_ipc.enabled),
            offline_lan = controller_modes.offline_lan.enabled,
            simd_tier = ?hw.simd_tier,
            cache_line_bytes = hw.cache_line_bytes,
            recommended_hot_shards = hw.recommended_hot_shards,
            quantized_vector_mode = ?eng.quantized_vector_mode,
            redactor_automaton = eng.redactor_automaton,
            cedar_bitset_eval = eng.cedar_bitset_eval,
            bloom_semi_join = eng.bloom_semi_join,
            idempotency_shield = eng.idempotency_shield,
            "Omni Utility GAP v2.0.1 server đang chạy ở chế độ no-http"
        );
        shutdown
            .drive(|trigger| async move {
                trigger.await;
                Ok(())
            })
            .await
    } else {
        eprintln!(
            "omni-utility-server: không có transport nào được bật (dùng --http, --local-ipc, --lan hoặc --stdio)"
        );
        return ExitCode::from(2);
    };

    let _ = gw.set_transport_modes(disabled_modes()).await;

    if let Err(err) = run_res {
        eprintln!("omni-utility-server: lỗi khi chạy server: {err}");
        return ExitCode::from(1);
    }

    ExitCode::SUCCESS
}

fn disabled_modes() -> TransportModesConfig {
    let mut modes = TransportModesConfig::default();
    modes.http_server.enabled = false;
    modes.local_ipc.enabled = false;
    modes.offline_lan.enabled = false;
    modes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_multimode_flags_and_rejects_conflicts() {
        let def = parse_args_from(Vec::<&str>::new()).unwrap();
        assert_eq!(def.config, PathBuf::from(DEFAULT_CONFIG_PATH));
        assert!(!def.stdio);
        assert!(!def.no_http);
        assert!(def.local_ipc.is_none());
        assert!(def.topology.is_none());
        assert!(def.shards.is_none());

        let ipc_def = parse_args_from(["--local-ipc", "--no-http", "--lan"]).unwrap();
        assert!(ipc_def.no_http);
        assert!(ipc_def.lan);
        assert!(ipc_def.local_ipc.as_deref().unwrap().ends_with("hub.sock"));

        let custom = parse_args_from([
            "--config",
            "configs/gap.prod.toml",
            "--http",
            "127.0.0.1:4000",
            "--http3",
            "127.0.0.1:4001",
            "--local-ipc=/tmp/custom.sock",
            "--topology",
            "thread_per_core",
            "--shards",
            "4",
        ])
        .unwrap();
        assert_eq!(custom.config, PathBuf::from("configs/gap.prod.toml"));
        assert_eq!(custom.http_addr.as_deref(), Some("127.0.0.1:4000"));
        assert_eq!(custom.http3_addr.as_deref(), Some("127.0.0.1:4001"));
        assert_eq!(custom.local_ipc.as_deref(), Some("/tmp/custom.sock"));
        assert_eq!(custom.topology, Some(RuntimeTopology::ThreadPerCore));
        assert_eq!(custom.shards, Some(4));

        let eq_style = parse_args_from([
            "--topology=work_stealing",
            "--shards=2",
            "--http3=127.0.0.1:4002",
        ])
        .unwrap();
        assert_eq!(eq_style.topology, Some(RuntimeTopology::WorkStealing));
        assert_eq!(eq_style.shards, Some(2));
        assert_eq!(eq_style.http3_addr.as_deref(), Some("127.0.0.1:4002"));

        let kebab = parse_args_from(["--topology", "thread-per-core"]).unwrap();
        assert_eq!(kebab.topology, Some(RuntimeTopology::ThreadPerCore));

        assert!(parse_args_from(["--http3"]).is_err());
        assert!(parse_args_from(["--http3", "127.0.0.1:4001", "--no-http"]).is_err());

        assert!(parse_args_from(["--topology", "invalid"]).is_err());
        assert!(parse_args_from(["--topology"]).is_err());
        assert!(parse_args_from(["--shards", "0"]).is_err());
        assert!(parse_args_from(["--shards", "1025"]).is_err());
        assert!(parse_args_from(["--shards", "abc"]).is_err());
        assert!(parse_args_from(["--shards"]).is_err());

        let conflict = parse_args_from(["--http", "127.0.0.1:3000", "--no-http"]);
        assert!(conflict.is_err());

        let stdio = parse_args_from(["--stdio", "custom.toml"]).unwrap();
        assert!(stdio.stdio);
        assert_eq!(stdio.config, PathBuf::from("custom.toml"));

        let ngc_stdio = parse_args_from(["--ngc-stdio", "--ngc-module", "text"]).unwrap();
        assert!(ngc_stdio.ngc_stdio);
        assert!(ngc_stdio.ngc_uds.is_none());
        assert_eq!(ngc_stdio.ngc_module.as_deref(), Some("text"));

        let ngc_uds_def = parse_args_from(["--ngc-uds"]).unwrap();
        assert!(ngc_uds_def
            .ngc_uds
            .as_deref()
            .unwrap()
            .ends_with("ngc.sock"));

        let ngc_uds_custom =
            parse_args_from(["--ngc-uds=/tmp/omni-ngc.sock", "--ngc-module=meta"]).unwrap();
        assert_eq!(
            ngc_uds_custom.ngc_uds.as_deref(),
            Some("/tmp/omni-ngc.sock")
        );
        assert_eq!(ngc_uds_custom.ngc_module.as_deref(), Some("meta"));

        assert!(parse_args_from(["--ngc-stdio", "--ngc-uds"]).is_err());
        assert!(parse_args_from(["--ngc-stdio", "--http", "127.0.0.1:3000"]).is_err());
        assert!(parse_args_from(["--ngc-uds", "--stdio"]).is_err());
        assert!(parse_args_from(["--ngc-module"]).is_err());
    }
}
