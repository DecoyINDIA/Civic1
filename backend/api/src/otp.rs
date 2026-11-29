use async_trait::async_trait;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::RwLock;

use crate::config::is_dev_or_test_env;

#[derive(Debug, Error)]
pub enum OtpDeliveryError {
    #[error("OTP provider misconfigured: {0}")]
    Misconfigured(String),
    #[error("OTP delivery failed: {0}")]
    DeliveryFailed(String),
    #[error("OTP provider unavailable: {0}")]
    Unavailable(String),
}

#[async_trait]
pub trait OtpProvider: Send + Sync {
    fn provider_name(&self) -> &'static str;
    async fn send_otp(
        &self,
        identifier: &str,
        channel: &str,
        code: &str,
        expires_in_seconds: i64,
    ) -> Result<(), OtpDeliveryError>;
}

#[derive(Debug, Clone)]
pub struct DevOtpRecord {
    pub masked_identifier: String,
    pub channel: String,
    pub code: String,
    pub expires_in_seconds: i64,
}

/// Development/test-only OTP provider that logs masked delivery metadata
/// and records dispatches in memory for test assertions.
#[derive(Debug, Default)]
pub struct LogOnlyDevOtpProvider {
    dispatched: Arc<RwLock<Vec<DevOtpRecord>>>,
}

impl LogOnlyDevOtpProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn dispatched_records(&self) -> Vec<DevOtpRecord> {
        self.dispatched.read().await.clone()
    }
}

fn mask_identifier(identifier: &str) -> String {
    let trimmed = identifier.trim();
    let len = trimmed.chars().count();
    if len <= 4 {
        return "****".to_string();
    }
    let tail: String = trimmed.chars().skip(len - 4).collect();
    format!("***{tail}")
}

#[async_trait]
impl OtpProvider for LogOnlyDevOtpProvider {
    fn provider_name(&self) -> &'static str {
        "log_only_dev"
    }

    async fn send_otp(
        &self,
        identifier: &str,
        channel: &str,
        code: &str,
        expires_in_seconds: i64,
    ) -> Result<(), OtpDeliveryError> {
        let masked = mask_identifier(identifier);
        eprintln!(
            "[dev-otp] provider=log_only_dev channel={channel} target={masked} expires_in={expires_in_seconds}s"
        );
        self.dispatched.write().await.push(DevOtpRecord {
            masked_identifier: masked,
            channel: channel.to_string(),
            code: code.to_string(),
            expires_in_seconds,
        });
        Ok(())
    }
}

/// Configuration for India DLT-compliant HTTP SMS OTP delivery.
#[derive(Debug, Clone)]
pub struct SmsHttpConfig {
    pub dlt_sender_id: String,
    pub api_key: String,
    pub endpoint_url: Option<String>,
    pub dlt_entity_id: Option<String>,
}

impl SmsHttpConfig {
    pub fn from_env() -> Result<Self, OtpDeliveryError> {
        let dlt_sender_id = std::env::var("CIVIC1_SMS_DLT_SENDER_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                OtpDeliveryError::Misconfigured(
                    "CIVIC1_SMS_DLT_SENDER_ID must be set for SmsHttpOtpProvider".to_string(),
                )
            })?;
        let api_key = std::env::var("CIVIC1_SMS_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                OtpDeliveryError::Misconfigured(
                    "CIVIC1_SMS_API_KEY must be set for SmsHttpOtpProvider".to_string(),
                )
            })?;
        let endpoint_url = std::env::var("CIVIC1_SMS_ENDPOINT_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let dlt_entity_id = std::env::var("CIVIC1_SMS_DLT_ENTITY_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        Ok(Self {
            dlt_sender_id,
            api_key,
            endpoint_url,
            dlt_entity_id,
        })
    }
}

/// Production SMS OTP provider stub/config.
/// Requires DLT sender ID and API key from environment and fails closed
/// when unconfigured or when live gateway transport is not enabled.
#[derive(Debug, Clone)]
pub struct SmsHttpOtpProvider {
    config: SmsHttpConfig,
}

impl SmsHttpOtpProvider {
    pub fn new(config: SmsHttpConfig) -> Self {
        Self { config }
    }

    pub fn from_env() -> Result<Self, OtpDeliveryError> {
        Ok(Self::new(SmsHttpConfig::from_env()?))
    }

    pub fn config(&self) -> &SmsHttpConfig {
        &self.config
    }
}

#[async_trait]
impl OtpProvider for SmsHttpOtpProvider {
    fn provider_name(&self) -> &'static str {
        "sms_http_dlt"
    }

    async fn send_otp(
        &self,
        _identifier: &str,
        _channel: &str,
        _code: &str,
        _expires_in_seconds: i64,
    ) -> Result<(), OtpDeliveryError> {
        // Never fabricate live SMS delivery: fail closed until a real DLT HTTP transport is wired.
        Err(OtpDeliveryError::Unavailable(format!(
            "Live DLT SMS transport is not enabled for sender '{}' (endpoint configured: {})",
            self.config.dlt_sender_id,
            self.config.endpoint_url.is_some()
        )))
    }
}

/// Selects the OTP provider from environment, failing closed in non-dev/release builds.
pub fn select_otp_provider_from_env() -> Result<Arc<dyn OtpProvider>, OtpDeliveryError> {
    if is_dev_or_test_env() {
        if matches!(
            std::env::var("CIVIC1_OTP_PROVIDER").as_deref(),
            Ok("sms_http")
        ) {
            return Ok(Arc::new(SmsHttpOtpProvider::from_env()?));
        }
        return Ok(Arc::new(LogOnlyDevOtpProvider::new()));
    }
    Ok(Arc::new(SmsHttpOtpProvider::from_env()?))
}
