use thiserror::Error;

use crate::MAX_SUBMISSION_RETRIES;

/// Errors returned when loading SMTP or worker configuration from environment variables.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("invalid {var} value: {reason}")]
    InvalidEnv { var: &'static str, reason: String },
}

/// SMTP transport configuration loaded from environment variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub from_address: String,
    pub use_tls: bool,
    pub timeout_secs: u64,
}

impl Default for SmtpConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 1025,
            username: None,
            password: None,
            from_address: "grievances@civic1.local".to_string(),
            use_tls: false,
            timeout_secs: 10,
        }
    }
}

impl SmtpConfig {
    /// Loads SMTP configuration from environment variables:
    /// - `SMTP_HOST` (default: `127.0.0.1`)
    /// - `SMTP_PORT` (default: `1025`)
    /// - `SMTP_USERNAME` (optional)
    /// - `SMTP_PASSWORD` (optional)
    /// - `SMTP_FROM_ADDRESS` (default: `grievances@civic1.local`)
    /// - `SMTP_TLS` (`true`/`1` enables STARTTLS, default: `false`)
    /// - `SMTP_TIMEOUT_SECS` (default: `10`)
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Loads SMTP configuration using a custom environment lookup function (useful for tests).
    pub fn from_lookup<F>(lookup: F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let defaults = Self::default();

        let host = lookup("SMTP_HOST")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(defaults.host);

        let port = match lookup("SMTP_PORT") {
            Some(raw) if !raw.trim().is_empty() => {
                raw.trim()
                    .parse::<u16>()
                    .map_err(|e| ConfigError::InvalidEnv {
                        var: "SMTP_PORT",
                        reason: e.to_string(),
                    })?
            }
            _ => defaults.port,
        };

        let username = lookup("SMTP_USERNAME")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let password = lookup("SMTP_PASSWORD").filter(|s| !s.is_empty());

        let from_address = lookup("SMTP_FROM_ADDRESS")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(defaults.from_address);

        if !from_address.contains('@') {
            return Err(ConfigError::InvalidEnv {
                var: "SMTP_FROM_ADDRESS",
                reason: "must be a valid email address".to_string(),
            });
        }

        let use_tls = match lookup("SMTP_TLS") {
            Some(raw) => matches!(
                raw.trim().to_ascii_lowercase().as_str(),
                "true" | "1" | "yes"
            ),
            None => defaults.use_tls,
        };

        let timeout_secs = match lookup("SMTP_TIMEOUT_SECS") {
            Some(raw) if !raw.trim().is_empty() => {
                raw.trim()
                    .parse::<u64>()
                    .map_err(|e| ConfigError::InvalidEnv {
                        var: "SMTP_TIMEOUT_SECS",
                        reason: e.to_string(),
                    })?
            }
            _ => defaults.timeout_secs,
        };

        Ok(Self {
            host,
            port,
            username,
            password,
            from_address,
            use_tls,
            timeout_secs,
        })
    }
}

/// Outbox worker tuning parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerConfig {
    pub batch_size: usize,
    pub max_attempts: u32,
    pub circuit_failure_threshold: u32,
    pub circuit_cooldown_secs: u64,
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            batch_size: 25,
            max_attempts: MAX_SUBMISSION_RETRIES,
            circuit_failure_threshold: 3,
            circuit_cooldown_secs: 60,
        }
    }
}
