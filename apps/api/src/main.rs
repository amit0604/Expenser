use std::{net::SocketAddr, time::Duration};

use anyhow::{Context, Result};
use expenser_api::{AppState, MIGRATOR, app, bank_sync::encryption, config::Config};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("expenser_api=debug,tower_http=debug"));

    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env()?;

    // Fail closed: never fall back to an all-zero encryption key.
    let bank_key = encryption::load_key_from_env("BANK_TOKEN_KEY").map_err(|e| {
        anyhow::anyhow!(
            "{e}. Set BANK_TOKEN_KEY to 64 hex chars (32 bytes). Generate with: openssl rand -hex 32"
        )
    })?;
    if bank_key == [0u8; 32] {
        anyhow::bail!("BANK_TOKEN_KEY must not be an all-zero key");
    }

    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .context(
            "failed to connect to PostgreSQL; check DATABASE_URL and make sure the database is running",
        )?;

    MIGRATOR
        .run(&db)
        .await
        .context("failed to run database migrations")?;

    tracing::info!("database migrations are up to date");

    let listener = TcpListener::bind(config.bind_addr)
        .await
        .with_context(|| format!("failed to bind {}", config.bind_addr))?;
    let address = listener.local_addr()?;

    tracing::info!(
        %address,
        app_origin = %config.app_origin,
        cookie_secure = config.cookie_secure,
        environment = ?config.environment,
        trusted_proxies = config.trusted_proxy_cidrs.len(),
        "Expenser API listening"
    );

    axum::serve(
        listener,
        app(AppState::new(db, config, bank_key))
            .into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("API server failed")?;

    Ok(())
}

async fn shutdown_signal() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "failed to listen for shutdown signal");
    }
}
