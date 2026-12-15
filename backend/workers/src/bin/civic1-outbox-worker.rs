//! Level B official-email outbox worker.
//!
//! Drains `outbox_items` rows queued by `civic1-api` on citizen-confirmed submission,
//! sends them over SMTP with bounded retries and per-authority circuit breaking, and
//! moves each grievance to `delivered_but_unacknowledged` (or `submission_failed`)
//! only after the email outcome is known.
//!
//! Environment:
//! - `DATABASE_URL` (required) — same database as `civic1-api` (migrations are owned by the API).
//! - `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD`, `SMTP_FROM_ADDRESS`,
//!   `SMTP_TLS`, `SMTP_TIMEOUT_SECS` — see `SmtpConfig::from_env`. `SMTP_HOST` and
//!   `SMTP_FROM_ADDRESS` must be set explicitly outside `CIVIC1_ENV=development|test`.
//! - `OUTBOX_POLL_INTERVAL_SECS` (default `15`), `OUTBOX_BATCH_SIZE` (default `25`).

use std::{sync::Arc, time::Duration};

use chrono::Utc;
use civic1_workers::{
    LettreSmtpTransport, OutboxWorker, PostgresOutboxStore, SmtpConfig, WorkerConfig,
};
use sqlx::postgres::PgPoolOptions;
use tracing::{error, info};

fn env_trimmed(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn env_u64(key: &str, default: u64) -> Result<u64, String> {
    match env_trimmed(key) {
        None => Ok(default),
        Some(raw) => raw
            .parse::<u64>()
            .ok()
            .filter(|v| *v > 0)
            .ok_or_else(|| format!("{key} must be a positive integer, got '{raw}'")),
    }
}

fn is_dev_or_test() -> bool {
    matches!(
        env_trimmed("CIVIC1_ENV").as_deref(),
        Some("development") | Some("test")
    )
}

async fn run() -> Result<(), String> {
    let database_url = env_trimmed("DATABASE_URL")
        .ok_or_else(|| "DATABASE_URL must be set to start civic1-outbox-worker".to_string())?;

    if !is_dev_or_test() {
        for key in ["SMTP_HOST", "SMTP_FROM_ADDRESS"] {
            if env_trimmed(key).is_none() {
                return Err(format!(
                    "{key} must be set outside development/test (refusing to fall back to a local mail catcher)"
                ));
            }
        }
    }

    let smtp = SmtpConfig::from_env().map_err(|e| e.to_string())?;
    let transport =
        LettreSmtpTransport::from_config(&smtp).map_err(|e| format!("SMTP setup failed: {e}"))?;

    let poll_secs = env_u64("OUTBOX_POLL_INTERVAL_SECS", 15)?;
    let config = WorkerConfig {
        batch_size: env_u64("OUTBOX_BATCH_SIZE", 25)? as usize,
        ..WorkerConfig::default()
    };

    let pool = PgPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&database_url)
        .await
        .map_err(|e| format!("Failed to connect to Postgres: {e}"))?;

    let worker = OutboxWorker::new(
        Arc::new(PostgresOutboxStore::new(pool)),
        Arc::new(transport),
        config,
    );

    info!(
        smtp_host = %smtp.host,
        smtp_port = smtp.port,
        poll_secs,
        "civic1-outbox-worker started"
    );

    let mut ticker = tokio::time::interval(Duration::from_secs(poll_secs));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let shutdown = shutdown_signal();
    tokio::pin!(shutdown);

    loop {
        tokio::select! {
            _ = &mut shutdown => {
                info!("shutdown signal received; stopping outbox worker");
                return Ok(());
            }
            _ = ticker.tick() => {
                match worker.run_once(Utc::now()).await {
                    Ok(report) if report.claimed > 0 => info!(
                        claimed = report.claimed,
                        delivered = report.delivered,
                        retried = report.retried,
                        deferred = report.deferred_circuit_open,
                        dead_lettered = report.dead_lettered,
                        "outbox drain cycle complete"
                    ),
                    Ok(_) => {}
                    Err(err) => error!("outbox drain cycle failed: {err}"),
                }
            }
        }
    }
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = term.recv() => {}
                }
            }
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().with_target(false).init();
    if let Err(err) = run().await {
        eprintln!("Fatal civic1-outbox-worker error: {err}");
        std::process::exit(1);
    }
}
