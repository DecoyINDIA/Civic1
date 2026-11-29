use async_trait::async_trait;
use chrono::Utc;
use hmac::{Hmac, Mac};
use reqwest::Client;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::{Component, Path, PathBuf},
    sync::Arc,
};
use thiserror::Error;
use tokio::{fs, sync::RwLock};

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone)]
pub struct StoredObject {
    pub bytes: Vec<u8>,
    pub content_type: String,
}

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("invalid object key: {0}")]
    InvalidKey(String),
    #[error("storage configuration error: {0}")]
    Config(String),
    #[error("storage io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("storage http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("object store returned error {status}: {body}")]
    Remote { status: u16, body: String },
}

#[async_trait]
pub trait EvidenceObjectStore: Send + Sync {
    fn backend_name(&self) -> &'static str;

    async fn put_object(
        &self,
        key: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Result<(), StorageError>;

    async fn get_object(&self, key: &str) -> Result<Option<StoredObject>, StorageError>;

    async fn delete_object(&self, key: &str) -> Result<(), StorageError>;
}

/// Validates that an object key is a safe relative path without traversal segments.
pub fn validate_object_key(key: &str) -> Result<(), StorageError> {
    if key.is_empty() || key.starts_with('/') || key.starts_with('\\') || key.contains('\\') {
        return Err(StorageError::InvalidKey(key.to_string()));
    }
    let path = Path::new(key);
    for comp in path.components() {
        match comp {
            Component::Normal(seg) if !seg.is_empty() => {}
            _ => return Err(StorageError::InvalidKey(key.to_string())),
        }
    }
    Ok(())
}

/// In-memory object store for unit and integration tests.
#[derive(Default)]
pub struct InMemoryObjectStore {
    objects: RwLock<HashMap<String, StoredObject>>,
}

impl InMemoryObjectStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl EvidenceObjectStore for InMemoryObjectStore {
    fn backend_name(&self) -> &'static str {
        "memory"
    }

    async fn put_object(
        &self,
        key: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Result<(), StorageError> {
        validate_object_key(key)?;
        let mut guard = self.objects.write().await;
        guard.insert(
            key.to_string(),
            StoredObject {
                bytes: bytes.to_vec(),
                content_type: content_type.to_string(),
            },
        );
        Ok(())
    }

    async fn get_object(&self, key: &str) -> Result<Option<StoredObject>, StorageError> {
        validate_object_key(key)?;
        let guard = self.objects.read().await;
        Ok(guard.get(key).cloned())
    }

    async fn delete_object(&self, key: &str) -> Result<(), StorageError> {
        validate_object_key(key)?;
        let mut guard = self.objects.write().await;
        guard.remove(key);
        Ok(())
    }
}

/// Local filesystem object store for development and local integration tests.
pub struct LocalFsObjectStore {
    root: PathBuf,
}

impl LocalFsObjectStore {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let root = root.into();
        std::fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    fn data_path(&self, key: &str) -> Result<PathBuf, StorageError> {
        validate_object_key(key)?;
        Ok(self.root.join(key))
    }

    fn meta_path(data_path: &Path) -> PathBuf {
        let mut os = data_path.as_os_str().to_os_string();
        os.push(".ct");
        PathBuf::from(os)
    }
}

#[async_trait]
impl EvidenceObjectStore for LocalFsObjectStore {
    fn backend_name(&self) -> &'static str {
        "local_fs"
    }

    async fn put_object(
        &self,
        key: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Result<(), StorageError> {
        let path = self.data_path(key)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).await?;
        }
        fs::write(&path, bytes).await?;
        fs::write(Self::meta_path(&path), content_type.as_bytes()).await?;
        Ok(())
    }

    async fn get_object(&self, key: &str) -> Result<Option<StoredObject>, StorageError> {
        let path = self.data_path(key)?;
        match fs::read(&path).await {
            Ok(bytes) => {
                let content_type = fs::read_to_string(Self::meta_path(&path))
                    .await
                    .unwrap_or_else(|_| "application/octet-stream".to_string());
                Ok(Some(StoredObject {
                    bytes,
                    content_type,
                }))
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(StorageError::Io(err)),
        }
    }

    async fn delete_object(&self, key: &str) -> Result<(), StorageError> {
        let path = self.data_path(key)?;
        if let Err(err) = fs::remove_file(&path).await {
            if err.kind() != std::io::ErrorKind::NotFound {
                return Err(StorageError::Io(err));
            }
        }
        let _ = fs::remove_file(Self::meta_path(&path)).await;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct S3Config {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub access_key_id: String,
    pub secret_access_key: String,
}

impl S3Config {
    pub fn from_env() -> Result<Self, StorageError> {
        let required = |keys: &[&str]| -> Result<String, StorageError> {
            for k in keys {
                if let Ok(val) = std::env::var(k) {
                    let trimmed = val.trim();
                    if !trimmed.is_empty() {
                        return Ok(trimmed.to_string());
                    }
                }
            }
            Err(StorageError::Config(format!(
                "Missing required S3 configuration environment variable ({})",
                keys.join(" or ")
            )))
        };

        let endpoint = required(&["S3_ENDPOINT", "EVIDENCE_S3_ENDPOINT"])?;
        let bucket = required(&["S3_BUCKET_PRIVATE_EVIDENCE", "EVIDENCE_S3_BUCKET"])?;
        let access_key_id = required(&["S3_ACCESS_KEY_ID", "AWS_ACCESS_KEY_ID"])?;
        let secret_access_key = required(&["S3_SECRET_ACCESS_KEY", "AWS_SECRET_ACCESS_KEY"])?;
        let region = std::env::var("S3_REGION")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "us-east-1".to_string());

        Ok(Self {
            endpoint: endpoint.trim_end_matches('/').to_string(),
            bucket,
            region,
            access_key_id,
            secret_access_key,
        })
    }
}

/// S3-compatible object store client using AWS Signature Version 4 (path-style addressing).
pub struct S3ObjectStore {
    client: Client,
    cfg: S3Config,
    host_header: String,
}

impl S3ObjectStore {
    pub fn new(cfg: S3Config) -> Result<Self, StorageError> {
        let parsed = reqwest::Url::parse(&cfg.endpoint)
            .map_err(|e| StorageError::Config(format!("Invalid S3_ENDPOINT URL: {e}")))?;
        let host = parsed
            .host_str()
            .ok_or_else(|| StorageError::Config("S3_ENDPOINT missing host".to_string()))?;
        let host_header = match parsed.port() {
            Some(p) => format!("{host}:{p}"),
            None => host.to_string(),
        };
        Ok(Self {
            client: Client::new(),
            cfg,
            host_header,
        })
    }

    pub fn from_env() -> Result<Self, StorageError> {
        Self::new(S3Config::from_env()?)
    }

    fn sign_headers(
        &self,
        method: &str,
        canonical_uri: &str,
        payload: &[u8],
    ) -> (String, String, String) {
        let now = Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();
        let payload_hash = hex::encode(Sha256::digest(payload));

        let canonical_headers = format!(
            "host:{}\nx-amz-content-sha256:{}\nx-amz-date:{}\n",
            self.host_header, payload_hash, amz_date
        );
        let signed_headers = "host;x-amz-content-sha256;x-amz-date";
        let canonical_request = format!(
            "{method}\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
        );
        let scope = format!("{date_stamp}/{}/s3/aws4_request", self.cfg.region);
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
            hex::encode(Sha256::digest(canonical_request.as_bytes()))
        );

        let k_secret = format!("AWS4{}", self.cfg.secret_access_key);
        let k_date = hmac_sha256(k_secret.as_bytes(), date_stamp.as_bytes());
        let k_region = hmac_sha256(&k_date, self.cfg.region.as_bytes());
        let k_service = hmac_sha256(&k_region, b"s3");
        let k_signing = hmac_sha256(&k_service, b"aws4_request");
        let signature = hex::encode(hmac_sha256(&k_signing, string_to_sign.as_bytes()));

        let authorization = format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
            self.cfg.access_key_id
        );
        (amz_date, payload_hash, authorization)
    }

    fn object_url_and_uri(&self, key: &str) -> (String, String) {
        let canonical_uri = format!("/{}/{key}", self.cfg.bucket);
        let url = format!("{}{canonical_uri}", self.cfg.endpoint);
        (url, canonical_uri)
    }
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key size");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

#[async_trait]
impl EvidenceObjectStore for S3ObjectStore {
    fn backend_name(&self) -> &'static str {
        "s3"
    }

    async fn put_object(
        &self,
        key: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Result<(), StorageError> {
        validate_object_key(key)?;
        let (url, canonical_uri) = self.object_url_and_uri(key);
        let (amz_date, payload_hash, auth) = self.sign_headers("PUT", &canonical_uri, bytes);
        let resp = self
            .client
            .put(url)
            .header("host", &self.host_header)
            .header("x-amz-date", amz_date)
            .header("x-amz-content-sha256", payload_hash)
            .header("authorization", auth)
            .header("content-type", content_type)
            .body(bytes.to_vec())
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(StorageError::Remote {
                status: status.as_u16(),
                body,
            });
        }
        Ok(())
    }

    async fn get_object(&self, key: &str) -> Result<Option<StoredObject>, StorageError> {
        validate_object_key(key)?;
        let (url, canonical_uri) = self.object_url_and_uri(key);
        let (amz_date, payload_hash, auth) = self.sign_headers("GET", &canonical_uri, &[]);
        let resp = self
            .client
            .get(url)
            .header("host", &self.host_header)
            .header("x-amz-date", amz_date)
            .header("x-amz-content-sha256", payload_hash)
            .header("authorization", auth)
            .send()
            .await?;
        let status = resp.status();
        if status.as_u16() == 404 {
            return Ok(None);
        }
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(StorageError::Remote {
                status: status.as_u16(),
                body,
            });
        }
        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_string();
        let bytes = resp.bytes().await?.to_vec();
        Ok(Some(StoredObject {
            bytes,
            content_type,
        }))
    }

    async fn delete_object(&self, key: &str) -> Result<(), StorageError> {
        validate_object_key(key)?;
        let (url, canonical_uri) = self.object_url_and_uri(key);
        let (amz_date, payload_hash, auth) = self.sign_headers("DELETE", &canonical_uri, &[]);
        let resp = self
            .client
            .delete(url)
            .header("host", &self.host_header)
            .header("x-amz-date", amz_date)
            .header("x-amz-content-sha256", payload_hash)
            .header("authorization", auth)
            .send()
            .await?;
        let status = resp.status();
        if status.as_u16() == 404 || status.is_success() {
            return Ok(());
        }
        let body = resp.text().await.unwrap_or_default();
        Err(StorageError::Remote {
            status: status.as_u16(),
            body,
        })
    }
}

/// Builds the production object store from environment variables.
/// Fails closed if S3 configuration is missing when not in `development`/`test`.
pub fn object_store_from_env() -> Result<Arc<dyn EvidenceObjectStore>, String> {
    let is_dev_or_test = matches!(
        std::env::var("CIVIC1_ENV").as_deref(),
        Ok("development") | Ok("test")
    );

    if let Ok(local_dir) = std::env::var("EVIDENCE_LOCAL_DIR") {
        let trimmed = local_dir.trim();
        if !trimmed.is_empty() && is_dev_or_test {
            let store = LocalFsObjectStore::new(trimmed)
                .map_err(|e| format!("Failed to initialize local evidence store: {e}"))?;
            return Ok(Arc::new(store));
        }
    }

    let s3 = S3ObjectStore::from_env().map_err(|e| {
        format!("Evidence object store misconfigured (fail-closed in production): {e}")
    })?;
    Ok(Arc::new(s3))
}
