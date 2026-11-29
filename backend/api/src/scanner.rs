use async_trait::async_trait;
use std::{sync::Arc, time::Duration};
use thiserror::Error;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

/// Standard EICAR antivirus test signature (harmless test string recognized by AV scanners).
pub const EICAR_SIGNATURE: &[u8] =
    b"X5O!P%@AP[4\\PZX54(P^)7CC)7}$EICAR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanVerdict {
    Clean,
    Infected { signature: String },
}

#[derive(Debug, Error)]
pub enum ScanError {
    #[error("scanner configuration error: {0}")]
    Config(String),
    #[error("scanner io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("scanner timeout")]
    Timeout,
    #[error("unexpected clamd response: {0}")]
    Protocol(String),
}

#[async_trait]
pub trait MalwareScanner: Send + Sync {
    async fn scan(&self, bytes: &[u8]) -> Result<ScanVerdict, ScanError>;
}

/// ClamAV `clamd` TCP `INSTREAM` protocol client.
#[derive(Debug, Clone)]
pub struct ClamAvScanner {
    pub addr: String,
    pub timeout_secs: u64,
}

impl ClamAvScanner {
    pub fn new(addr: impl Into<String>) -> Self {
        Self {
            addr: addr.into(),
            timeout_secs: 15,
        }
    }

    pub fn from_env() -> Result<Self, ScanError> {
        let host = std::env::var("CLAMAV_HOST")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                ScanError::Config("CLAMAV_HOST must be set in production".to_string())
            })?;
        let port = std::env::var("CLAMAV_PORT")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "3310".to_string());
        Ok(Self::new(format!("{host}:{port}")))
    }

    async fn scan_inner(&self, bytes: &[u8]) -> Result<ScanVerdict, ScanError> {
        let mut stream = TcpStream::connect(&self.addr).await?;
        stream.write_all(b"zINSTREAM\0").await?;

        const CHUNK_SIZE: usize = 64 * 1024;
        for chunk in bytes.chunks(CHUNK_SIZE) {
            let len_be = (chunk.len() as u32).to_be_bytes();
            stream.write_all(&len_be).await?;
            stream.write_all(chunk).await?;
        }
        stream.write_all(&0u32.to_be_bytes()).await?;
        stream.flush().await?;

        let mut buf = Vec::with_capacity(256);
        stream.read_to_end(&mut buf).await?;
        parse_clamd_response(&buf)
    }
}

pub fn parse_clamd_response(raw: &[u8]) -> Result<ScanVerdict, ScanError> {
    let text = String::from_utf8_lossy(raw)
        .trim_end_matches(['\0', '\r', '\n', ' '])
        .to_string();
    if text == "stream: OK" {
        return Ok(ScanVerdict::Clean);
    }
    if let Some(rest) = text.strip_prefix("stream: ") {
        if let Some(sig) = rest.strip_suffix(" FOUND") {
            return Ok(ScanVerdict::Infected {
                signature: sig.trim().to_string(),
            });
        }
    }
    Err(ScanError::Protocol(text))
}

#[async_trait]
impl MalwareScanner for ClamAvScanner {
    async fn scan(&self, bytes: &[u8]) -> Result<ScanVerdict, ScanError> {
        timeout(
            Duration::from_secs(self.timeout_secs),
            self.scan_inner(bytes),
        )
        .await
        .map_err(|_| ScanError::Timeout)?
    }
}

/// Deterministic EICAR scanner for tests and local development without clamd.
#[derive(Default)]
pub struct EicarTestScanner;

#[async_trait]
impl MalwareScanner for EicarTestScanner {
    async fn scan(&self, bytes: &[u8]) -> Result<ScanVerdict, ScanError> {
        if bytes
            .windows(EICAR_SIGNATURE.len())
            .any(|w| w == EICAR_SIGNATURE)
        {
            Ok(ScanVerdict::Infected {
                signature: "Eicar-Signature".to_string(),
            })
        } else {
            Ok(ScanVerdict::Clean)
        }
    }
}

/// Builds the malware scanner from environment variables.
/// Fails closed if `CLAMAV_HOST` is missing when not in `development`/`test`.
pub fn malware_scanner_from_env() -> Result<Arc<dyn MalwareScanner>, String> {
    let is_dev_or_test = matches!(
        std::env::var("CIVIC1_ENV").as_deref(),
        Ok("development") | Ok("test")
    );

    match ClamAvScanner::from_env() {
        Ok(clam) => Ok(Arc::new(clam)),
        Err(_) if is_dev_or_test => Ok(Arc::new(EicarTestScanner)),
        Err(e) => Err(format!(
            "Malware scanner misconfigured (fail-closed in production): {e}"
        )),
    }
}
