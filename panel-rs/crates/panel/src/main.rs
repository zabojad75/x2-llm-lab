//! llmnpu-panel — Rust port of panel/panel.py (Phase B of the plan).
//!
//! M2 scaffold + M3 gateway slice:
//!   * `/panel`           — serves the existing panel/index.html unchanged
//!   * `/healthz`         — liveness probe (new)
//!   * `/api/*`           — panel-owned routes (host-guarded, write-guarded)
//!   * `/ws/{*path}`      — websocket bridge to Open WebUI :3000
//!   * everything else    — streaming reverse proxy to Open WebUI :3000
//!
//! Binds 127.0.0.1 only, same security model as panel.py.

mod api;
mod catalog;
mod config;
mod estimate;
mod guard;
mod jobs;
mod process;
mod proxy;
mod runtime;
mod util;

use axum::Router;
use axum::middleware;
use axum::routing::{any, get};
use config::Config;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub http: reqwest::Client,
    pub runtime: Arc<runtime::Runtime>,
    pub jobs: Arc<jobs::JobRegistry>,
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cfg = Arc::new(Config::from_env());
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(600))
        .connect_timeout(std::time::Duration::from_secs(5))
        .pool_idle_timeout(std::time::Duration::from_secs(30))
        .build()?;
    let state = AppState {
        cfg: cfg.clone(),
        http,
        runtime: Arc::new(runtime::Runtime::default()),
        jobs: Arc::new(jobs::JobRegistry::new()),
    };
    runtime::spawn_poller(state.clone());

    // Panel-owned /api routes. `route_layer` applies the DNS-rebinding host
    // guard ONLY to these matched routes — unmatched /api/* paths are Open
    // WebUI's own API and fall through to the unguarded proxy, like panel.py.
    let api_routes = Router::new()
        .route("/api/status", get(api::status))
        .route("/api/ctx/estimate", get(api::ctx_estimate))
        .route("/api/jobs", get(api::jobs))
        .route("/api/jobs/history", get(api::jobs_history))
        // any() so non-POST methods fall through to the WebUI proxy (FastAPI catch-all parity)
        .route("/api/jobs/{jid}/cancel", any(api::job_cancel))
        .route("/api/gpu/start", any(api::gpu_start))
        .route("/api/gpu/stop", any(api::gpu_stop))
        .route("/api/gpu/restart", any(api::gpu_restart))
        .route("/api/cpu/start", any(api::cpu_start))
        .route("/api/cpu/stop", any(api::cpu_stop))
        .route("/api/cpu/restart", any(api::cpu_restart))
        .route("/api/models/delete", any(api::model_delete))
        .route("/api/decide/start", any(api::decide_start))
        .route("/api/npu/start", any(api::npu_start))
        .route("/api/npu/stop", any(api::npu_stop))
        .route("/api/npu/restart", any(api::npu_restart))
        .route("/api/stt/start", any(api::stt_start))
        .route("/api/stt/stop", any(api::stt_stop))
        .route("/api/stt/restart", any(api::stt_restart))
        .route("/api/download", any(api::download))
        .route("/api/quantize", any(api::quantize))
        .route("/api/npu/pull", any(api::npu_pull))
        .route("/api/logs/{which}", get(api::logs))
        .route("/api/quantize/targets", get(api::quantize_targets))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            guard::guard_host,
        ));

    let app = Router::new()
        .route("/panel", get(api::panel_page))
        .route("/healthz", get(api::healthz))
        .route("/ws/{*path}", get(proxy::ws_bridge))
        .merge(api_routes)
        .fallback(proxy::webui_proxy)
        .with_state(state);

    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], cfg.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    eprintln!(
        "llmnpu-panel-rs on http://localhost:{}/panel  (webui :{}, root {}, win_root {})",
        cfg.port,
        cfg.webui_port,
        cfg.root.display(),
        cfg.win_root.display()
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests;
