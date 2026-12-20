mod api;
mod db;
mod media;
mod plex;
mod state;
mod ui;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;

use db::Database;
use haki_core::contract::TokenScope;
use plex::PlexClient;
use state::{AppState, TokenGrant};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let bind = std::env::var("HAKI_BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let addr: SocketAddr = bind.parse()?;

    let data_dir = std::env::var("HAKI_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join(".local/share/haki")
        });
    std::fs::create_dir_all(&data_dir)?;

    let db_path = data_dir.join("haki.db");
    let db = Database::open(&db_path)?;

    let mut tokens = HashMap::new();
    if let Ok(tok) = std::env::var("HAKI_ADMIN_TOKEN")
        && !tok.trim().is_empty()
    {
        tokens.insert(
            tok,
            TokenGrant {
                scopes: vec![TokenScope::Admin],
            },
        );
    }
    if let Ok(tok) = std::env::var("HAKI_WORKER_TOKEN")
        && !tok.trim().is_empty()
    {
        tokens.insert(
            tok,
            TokenGrant {
                scopes: vec![TokenScope::ChunksWork, TokenScope::JobsRead],
            },
        );
    }

    let trust_loopback_ui = std::env::var("HAKI_TRUST_LOOPBACK_UI")
        .map(|v| v != "0" && v.to_lowercase() != "false")
        .unwrap_or(true);

    let plex = PlexClient::from_env();
    let plex_host = plex
        .as_ref()
        .map(PlexClient::host_label)
        .unwrap_or_else(|| "unconfigured".to_string());

    let state = AppState::new(db, plex, data_dir.clone(), tokens, trust_loopback_ui);
    let app = api::router(state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(
        %addr,
        data_dir = %data_dir.display(),
        plex = %plex_host,
        "haki server listening"
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down haki server");
}
