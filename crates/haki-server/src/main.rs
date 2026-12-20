mod api;
mod state;

use std::collections::HashMap;
use std::net::SocketAddr;

use haki_core::contract::TokenScope;
use state::{AppState, TokenGrant};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let bind = std::env::var("HAKI_BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let addr: SocketAddr = bind.parse()?;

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

    let app = api::router(AppState::new(tokens));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "haki server listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down haki server");
}
