use ae::config::Config;
use ae::infrastructure;
use dotenv::dotenv;
use sentry::integrations::tracing::{BreadcrumbLayer, ErrorLayer, LogLayer, SpanLayer};
use sqlx::ConnectOptions;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpListener;
use tracing::{Level, info};
use tracing_subscriber::filter::{LevelFilter, filter_fn};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::prelude::*;
use tracing_subscriber::util::SubscriberInitExt;

fn main() -> Result<(), sqlx::Error> {
    dotenv().ok();

    let env_filter =
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    tracing_subscriber::Registry::default()
        .with(tracing_subscriber::fmt::layer().with_filter(env_filter))
        .with(SpanLayer::new().with_filter(LevelFilter::INFO))
        .with(BreadcrumbLayer::new().with_filter(filter_fn(|metadata| {
            matches!(*metadata.level(), Level::WARN | Level::INFO)
        })))
        .with(ErrorLayer::new().with_filter(LevelFilter::ERROR))
        .with(LogLayer::new().with_filter(LevelFilter::INFO))
        .init();

    let _guard = sentry::init((
        "https://a9de037d8a32f68ba3a9b2fa13ab576f@o4511529669033984.ingest.de.sentry.io/4511529672507472",
        sentry::ClientOptions::new()
            .maybe_release(sentry::release_name!())
            .traces_sample_rate(1.0)
            // Capture user IPs and potentially sensitive headers when using HTTP server integrations
            // see https://docs.sentry.io/platforms/rust/data-management/data-collected for more info
            .send_default_pii(true),
    ));

    let config = Config::from_env();

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let connect_options = config
                .database_url
                .parse::<PgConnectOptions>()
                .expect("Invalid database URL !")
                .log_slow_statements(log::LevelFilter::Warn, Duration::from_secs(5));

            let pool = PgPoolOptions::new()
                .max_connections(config.database_max_connections)
                .connect_with(connect_options)
                .await
                .expect("Failed to create database connection pool !");

            info!("Database connection pool started.");

            sqlx::migrate!("./migrations")
                .run(&pool)
                .await
                .expect("Failed to migrate schema !");

            info!("Database schema migration done.");

            let infra = infrastructure::create_infra(pool, &config).await;

            let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
            let listener = TcpListener::bind(addr)
                .await
                .expect("Failed to bind to address !");

            info!("Listening on {}.", addr);

            axum::serve(listener, infra.into_make_service())
                .await
                .unwrap();
        });

    Ok(())
}
