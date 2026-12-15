use async_trait::async_trait;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::RwLock;

use civic1_workers::{EmailError, EmailTransport, LettreSmtpTransport, OutboundEmail, SmtpConfig};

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

/// Delivers `email_otp` codes over SMTP (reusing the worker crate's `lettre` transport).
pub struct EmailOtpProvider {
    transport: Arc<dyn EmailTransport>,
}

impl EmailOtpProvider {
    pub fn new(transport: Arc<dyn EmailTransport>) -> Self {
        Self { transport }
    }

    /// Enabled only when `SMTP_HOST` and `SMTP_FROM_ADDRESS` are explicitly set.
    pub fn from_env() -> Result<Option<Self>, OtpDeliveryError> {
        let set = |k: &str| {
            std::env::var(k)
                .ok()
                .map(|v| !v.trim().is_empty())
                .unwrap_or(false)
        };
        match (set("SMTP_HOST"), set("SMTP_FROM_ADDRESS")) {
            (false, false) => Ok(None),
            (true, true) => {
                let config = SmtpConfig::from_env()
                    .map_err(|e| OtpDeliveryError::Misconfigured(e.to_string()))?;
                let transport = LettreSmtpTransport::from_config(&config)
                    .map_err(|e| OtpDeliveryError::Misconfigured(e.to_string()))?;
                Ok(Some(Self::new(Arc::new(transport))))
            }
            _ => Err(OtpDeliveryError::Misconfigured(
                "email OTP needs both SMTP_HOST and SMTP_FROM_ADDRESS".to_string(),
            )),
        }
    }
}

#[async_trait]
impl OtpProvider for EmailOtpProvider {
    fn provider_name(&self) -> &'static str {
        "smtp_email"
    }

    async fn send_otp(
        &self,
        identifier: &str,
        channel: &str,
        code: &str,
        expires_in_seconds: i64,
    ) -> Result<(), OtpDeliveryError> {
        if channel != "email_otp" {
            return Err(OtpDeliveryError::Unavailable(format!(
                "email provider cannot deliver channel '{channel}'"
            )));
        }
        let minutes = (expires_in_seconds / 60).max(1);
        let msg = OutboundEmail {
            to: identifier.trim().to_string(),
            subject: "Your Civic1 sign-in code".to_string(),
            body: format!(
                "Your Civic1 sign-in code is {code}\n\n\
                 It expires in {minutes} minutes. Never share this code with anyone; \
                 Civic1 staff will never ask for it.\n\n\
                 If you did not try to sign in to Civic1, you can ignore this email."
            ),
            idempotency_key: format!("otp-{}", uuid::Uuid::new_v4()),
        };
        self.transport.send_email(&msg).await.map_err(|e| match e {
            EmailError::Build(detail) => OtpDeliveryError::DeliveryFailed(detail),
            EmailError::Transport(detail) => OtpDeliveryError::Unavailable(detail),
        })?;
        eprintln!(
            "[otp] provider=smtp_email channel=email_otp target={}",
            mask_identifier(identifier)
        );
        Ok(())
    }
}

/// Routes each OTP channel to its configured provider; unconfigured channels fail closed.
pub struct ChannelOtpProvider {
    pub phone: Option<Arc<dyn OtpProvider>>,
    pub email: Option<Arc<dyn OtpProvider>>,
}

#[async_trait]
impl OtpProvider for ChannelOtpProvider {
    fn provider_name(&self) -> &'static str {
        "channel_router"
    }

    async fn send_otp(
        &self,
        identifier: &str,
        channel: &str,
        code: &str,
        expires_in_seconds: i64,
    ) -> Result<(), OtpDeliveryError> {
        let provider = match channel {
            "phone_otp" => self.phone.as_ref(),
            "email_otp" => self.email.as_ref(),
            _ => None,
        }
        .ok_or_else(|| {
            OtpDeliveryError::Unavailable(format!("no provider configured for channel '{channel}'"))
        })?;
        provider
            .send_otp(identifier, channel, code, expires_in_seconds)
            .await
    }
}

/// Selects the OTP provider from environment, failing closed in non-dev/release builds.
///
/// Outside development/test at least one real channel must be configured:
/// - phone: `CIVIC1_SMS_DLT_SENDER_ID` + `CIVIC1_SMS_API_KEY` (DLT SMS; live transport pending)
/// - email: `SMTP_HOST` + `SMTP_FROM_ADDRESS` (+ optional `SMTP_PORT`, `SMTP_TLS`,
///   `SMTP_USERNAME`, `SMTP_PASSWORD`)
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

    let sms_requested = ["CIVIC1_SMS_DLT_SENDER_ID", "CIVIC1_SMS_API_KEY"]
        .iter()
        .any(|k| {
            std::env::var(k)
                .map(|v| !v.trim().is_empty())
                .unwrap_or(false)
        });
    let phone: Option<Arc<dyn OtpProvider>> = if sms_requested {
        Some(Arc::new(SmsHttpOtpProvider::from_env()?))
    } else {
        None
    };
    let email: Option<Arc<dyn OtpProvider>> =
        EmailOtpProvider::from_env()?.map(|p| Arc::new(p) as Arc<dyn OtpProvider>);

    if phone.is_none() && email.is_none() {
        return Err(OtpDeliveryError::Misconfigured(
            "no OTP channel configured: set SMTP_HOST + SMTP_FROM_ADDRESS (email OTP) and/or \
             CIVIC1_SMS_DLT_SENDER_ID + CIVIC1_SMS_API_KEY (DLT SMS)"
                .to_string(),
        ));
    }
    Ok(Arc::new(ChannelOtpProvider { phone, email }))
}
