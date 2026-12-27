//! The server: what it checks before it starts, what it serves, and how it
//! stops.
//!
//! In the library rather than the binary, so `main.rs` is only an entry point.

pub mod art;
mod cache;
pub mod diagnosis;
pub mod github;
mod logging;
mod routes;
mod shutdown;
pub mod visitor;

use std::process::ExitCode;

use leptos::config::get_configuration;
use tokio::net::TcpListener;
use tracing::{error, info, warn};

use diagnosis::Health;

/// Brings the server up and serves until a signal arrives.
///
/// Everything that can go wrong here is a startup problem, and each one says
/// what it was before this returns a failing status.
pub async fn run() -> ExitCode {
    // First, so every failure below has somewhere to go.
    if let Err(error) = logging::init_tracing() {
        warn!(%error, "keeping the tracing subscriber already installed");
    }
    logging::init_panic_logging();

    // Pins the start before anything can ask for the uptime.
    let _ = crate::clock::uptime_secs();

    let conf = match get_configuration(None) {
        Ok(conf) => conf,
        Err(error) => {
            error!(%error, "could not load the leptos configuration");
            return ExitCode::FAILURE;
        }
    };
    let leptos_options = conf.leptos_options;
    let addr = leptos_options.site_addr;

    check_assets(&leptos_options);
    github::keep_counting();

    let shutdown = match shutdown::on_signal() {
        Ok(shutdown) => shutdown,
        Err(error) => {
            error!(%error, "could not install the signal handlers");
            return ExitCode::FAILURE;
        }
    };

    let listener = match TcpListener::bind(addr).await {
        Ok(listener) => listener,
        Err(error) => {
            error!(address = %addr, %error, "could not bind the listener");
            return ExitCode::FAILURE;
        }
    };
    info!(
        // The socket's own address, which is not the configured one when that
        // asked for port 0 or an unspecified host.
        address = %listener.local_addr().unwrap_or(addr),
        build = crate::BUILD,
        site_root = %leptos_options.site_root,
        site_pkg_root = %leptos_options.site_pkg_path().display(),
        "listening",
    );

    if let Err(error) = axum::serve(listener, routes::router(leptos_options))
        .with_graceful_shutdown(shutdown)
        .await
    {
        error!(%error, "server stopped");
        return ExitCode::FAILURE;
    }

    info!("shutdown complete");
    ExitCode::SUCCESS
}

/// Says at startup what the status page would, for the release's own files.
///
/// Logged rather than fatal. The files are read lazily, on the first render,
/// so refusing to start would only move the same failure earlier; the point of
/// saying it here is to put a cause next to what the visitor sees.
fn check_assets(options: &leptos::config::LeptosOptions) {
    for finding in diagnosis::assets(options) {
        // Naming the path is the point: without it, a missing file looks the
        // same as one that is simply somewhere else.
        let path = finding.path.unwrap_or_default();
        let path = path.display();
        match finding.health {
            Health::Ok => {}
            Health::Degraded => warn!(check = finding.name, %path, "{}", finding.detail),
            Health::Down => error!(check = finding.name, %path, "{}", finding.detail),
        }
    }
}
