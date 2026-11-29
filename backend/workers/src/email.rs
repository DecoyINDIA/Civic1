use async_trait::async_trait;
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::time::Duration;
use thiserror::Error;

use crate::config::SmtpConfig;

/// Outbound Level B official email message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundEmail {
    pub to: String,
    pub subject: String,
    pub body: String,
    pub idempotency_key: String,
}

/// Errors produced when building or sending an outbound email.
#[derive(Debug, Error)]
pub enum EmailError {
    #[error("invalid email address or message build failure: {0}")]
    Build(String),
    #[error("smtp transport error: {0}")]
    Transport(String),
}

/// Abstraction over email delivery for Level B official email outbox items.
#[async_trait]
pub trait EmailTransport: Send + Sync {
    async fn send_email(&self, msg: &OutboundEmail) -> Result<(), EmailError>;
}

/// Production SMTP transport backed by `lettre` and `tokio`.
pub struct LettreSmtpTransport {
    from_address: String,
    transport: AsyncSmtpTransport<Tokio1Executor>,
}

impl LettreSmtpTransport {
    /// Builds a `LettreSmtpTransport` from `SmtpConfig`.
    pub fn from_config(config: &SmtpConfig) -> Result<Self, EmailError> {
        let mut builder = if config.use_tls {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)
                .map_err(|e| EmailError::Transport(e.to_string()))?
                .port(config.port)
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host).port(config.port)
        };

        builder = builder.timeout(Some(Duration::from_secs(config.timeout_secs.max(1))));

        if let (Some(user), Some(pass)) = (&config.username, &config.password) {
            builder = builder.credentials(Credentials::new(user.clone(), pass.clone()));
        }

        Ok(Self {
            from_address: config.from_address.clone(),
            transport: builder.build(),
        })
    }
}

#[async_trait]
impl EmailTransport for LettreSmtpTransport {
    async fn send_email(&self, msg: &OutboundEmail) -> Result<(), EmailError> {
        let from = self
            .from_address
            .parse()
            .map_err(|e| EmailError::Build(format!("invalid from address: {e}")))?;
        let to = msg
            .to
            .parse()
            .map_err(|e| EmailError::Build(format!("invalid recipient address: {e}")))?;

        let email = Message::builder()
            .from(from)
            .to(to)
            .subject(&msg.subject)
            .header(ContentType::TEXT_PLAIN)
            .body(msg.body.clone())
            .map_err(|e| EmailError::Build(e.to_string()))?;

        self.transport
            .send(email)
            .await
            .map_err(|e| EmailError::Transport(e.to_string()))?;

        Ok(())
    }
}
