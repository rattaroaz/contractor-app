//! Server configuration: CLI flags override environment, which overrides TOML.

use std::net::SocketAddr;
use std::path::PathBuf;

use clap::Parser;
use serde::Deserialize;

/// CLI flags.
#[derive(Parser, Debug, Clone)]
#[command(name = "ca-server", version)]
pub struct Cli {
    /// Optional TOML config path.
    #[arg(long)]
    pub config: Option<PathBuf>,
    /// Listen address.
    #[arg(long, env = "CA_LISTEN")]
    pub listen: Option<String>,
    /// Backend: sqlite or postgres.
    #[arg(long, env = "CA_BACKEND")]
    pub backend: Option<String>,
    /// SQLite path or Postgres URL.
    #[arg(long, env = "CA_DATABASE")]
    pub database: Option<String>,
    /// Data directory for blobs and backups.
    #[arg(long, env = "CA_DATA_DIR")]
    pub data_dir: Option<PathBuf>,
    /// TLS certificate PEM.
    #[arg(long, env = "CA_TLS_CERT")]
    pub tls_cert: Option<PathBuf>,
    /// TLS key PEM.
    #[arg(long, env = "CA_TLS_KEY")]
    pub tls_key: Option<PathBuf>,
    /// Allow plain HTTP on LAN addresses.
    #[arg(long, env = "CA_ALLOW_PLAIN_HTTP_LAN")]
    pub allow_plain_http_lan: bool,
    /// LAN-only mode.
    #[arg(long, env = "CA_LAN_ONLY")]
    pub lan_only: bool,
    /// Log level.
    #[arg(long, env = "CA_LOG_LEVEL")]
    pub log_level: Option<String>,
    /// Subcommand.
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Server subcommands.
#[derive(Parser, Debug, Clone)]
pub enum Command {
    /// Run the HTTP server.
    Serve,
    /// Create the initial admin. Never uses a default password.
    Bootstrap {
        /// Admin email.
        #[arg(long)]
        email: String,
        /// Admin password.
        #[arg(long)]
        password: String,
        /// Display name.
        #[arg(long, default_value = "Admin")]
        name: String,
    },
    /// Verify the audit hash chain.
    VerifyAudit,
    /// Online backup.
    Backup,
    /// Export SQLite and import into PostgreSQL.
    MigrateToPg {
        /// Destination Postgres URL.
        #[arg(long)]
        postgres_url: String,
    },
    /// Import a desktop backup file into the server company.
    ImportBackup {
        /// Backup sqlite path.
        #[arg(long)]
        backup: String,
    },
}

#[derive(Debug, Default, Deserialize)]
struct FileConfig {
    listen: Option<String>,
    backend: Option<String>,
    database: Option<String>,
    data_dir: Option<PathBuf>,
    tls_cert: Option<PathBuf>,
    tls_key: Option<PathBuf>,
    allow_plain_http_lan: Option<bool>,
    lan_only: Option<bool>,
    log_level: Option<String>,
    backup_retain_daily: Option<u32>,
}

/// Resolved configuration.
#[derive(Clone, Debug)]
pub struct Config {
    /// Listen address.
    pub listen: SocketAddr,
    /// sqlite or postgres.
    pub backend: String,
    /// Path or URL.
    pub database: String,
    /// Data dir.
    pub data_dir: PathBuf,
    /// TLS cert.
    pub tls_cert: Option<PathBuf>,
    /// TLS key.
    pub tls_key: Option<PathBuf>,
    /// Allow plain HTTP on LAN.
    pub allow_plain_http_lan: bool,
    /// LAN-only.
    pub lan_only: bool,
    /// Log level.
    pub log_level: String,
    /// Daily backup retention.
    pub backup_retain_daily: u32,
}

impl Config {
    /// Load TOML, then env/CLI overrides. Precedence: CLI > env > TOML > defaults.
    pub fn load(cli: &Cli) -> Result<Self, String> {
        let file = if let Some(path) = &cli.config {
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            toml::from_str(&text).map_err(|e| e.to_string())?
        } else {
            FileConfig::default()
        };
        let listen = cli
            .listen
            .clone()
            .or(file.listen)
            .unwrap_or_else(|| "127.0.0.1:8742".into());
        let listen: SocketAddr = listen.parse().map_err(|e| format!("listen: {e}"))?;
        let backend = cli.backend.clone().or(file.backend).unwrap_or_else(|| "sqlite".into());
        let data_dir = cli
            .data_dir
            .clone()
            .or(file.data_dir)
            .unwrap_or_else(|| PathBuf::from("./ca-server-data"));
        let database = cli
            .database
            .clone()
            .or(file.database)
            .unwrap_or_else(|| data_dir.join("server.sqlite").to_string_lossy().into_owned());
        Ok(Self {
            listen,
            backend,
            database,
            data_dir,
            tls_cert: cli.tls_cert.clone().or(file.tls_cert),
            tls_key: cli.tls_key.clone().or(file.tls_key),
            allow_plain_http_lan: cli.allow_plain_http_lan || file.allow_plain_http_lan.unwrap_or(false),
            lan_only: cli.lan_only || file.lan_only.unwrap_or(false),
            log_level: cli
                .log_level
                .clone()
                .or(file.log_level)
                .unwrap_or_else(|| "info".into()),
            backup_retain_daily: file.backup_retain_daily.unwrap_or(7),
        })
    }

    /// True when the bind address is loopback.
    pub fn is_loopback(&self) -> bool {
        self.listen.ip().is_loopback()
    }
}
