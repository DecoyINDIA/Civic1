use civic1_domain::{CategoryDef, JurisdictionZones};
use civic1_integrations::AuthorityRecord;
use serde_json::{json, Value};
use std::{collections::HashMap, path::PathBuf, sync::Arc};

use crate::{
    auth::JwtKeyRing,
    config::{default_zones, find_dataset_in, parse_capability},
    otp::{select_otp_provider_from_env, LogOnlyDevOtpProvider, OtpProvider},
    repo::{AuthoritySeed, CategorySeed, InMemoryRepository, PostgresRepository, Repository},
    scanner::{malware_scanner_from_env, EicarTestScanner, MalwareScanner},
    storage::{object_store_from_env, EvidenceObjectStore, InMemoryObjectStore},
};

pub struct ReferenceData {
    pub categories_raw: Value,
    pub categories: Vec<CategoryDef>,
    pub category_seeds: Vec<CategorySeed>,
    pub authorities_raw: Value,
    pub authorities: HashMap<String, AuthorityRecord>,
    pub authority_seeds: Vec<AuthoritySeed>,
    pub zones: JurisdictionZones,
}

impl ReferenceData {
    pub fn load_default() -> Result<Self, String> {
        let roots = [
            PathBuf::from("."),
            PathBuf::from(".."),
            PathBuf::from("../.."),
        ];
        Self::load_in(&roots)
    }

    pub fn load_in(roots: &[PathBuf]) -> Result<Self, String> {
        let categories_raw: Value =
            find_dataset_in(roots, "datasets/categories/grievance_categories.json")
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(|| json!({ "categories": [] }));
        let categories: Vec<CategoryDef> = categories_raw
            .get("categories")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();

        let mut category_seeds = Vec::new();
        if let Some(cat_arr) = categories_raw.get("categories").and_then(|v| v.as_array()) {
            for item in cat_arr {
                if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                    let default_visibility = item
                        .get("default_visibility")
                        .and_then(|v| v.as_str())
                        .unwrap_or("private")
                        .to_string();
                    let emergency_flag = item
                        .get("emergency_flag")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let pilot_supported = item
                        .get("pilot_supported")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                    let name_json = item
                        .get("name")
                        .cloned()
                        .unwrap_or_else(|| json!({ "en": id }));
                    category_seeds.push(CategorySeed {
                        id: id.to_string(),
                        name_json,
                        default_visibility,
                        emergency_flag,
                        pilot_supported,
                    });
                }
            }
        }

        let authorities_text = find_dataset_in(
            roots,
            "datasets/authorities/bhubaneswar_odisha_authorities.json",
        )
        .ok_or_else(|| {
            "Failed to locate authorities dataset: datasets/authorities/bhubaneswar_odisha_authorities.json".to_string()
        })?;

        let authorities_raw: Value = serde_json::from_str(&authorities_text)
            .map_err(|err| format!("Failed to parse authorities dataset: {err}"))?;

        let mut authorities = HashMap::new();
        let mut authority_seeds = Vec::new();
        let arr = authorities_raw
            .get("authorities")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "Authorities dataset is missing 'authorities' array".to_string())?;

        for item in arr {
            if let (Some(id), Some(name), Some(level)) = (
                item.get("id").and_then(|v| v.as_str()),
                item.get("official_name").and_then(|v| v.as_str()),
                item.get("submission_capability_level")
                    .and_then(|v| v.as_str()),
            ) {
                let email = item
                    .get("verified_contacts")
                    .and_then(|c| c.get("email"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let portal = item
                    .get("official_grievance_portal")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let record = AuthorityRecord {
                    id: id.to_string(),
                    official_name: name.to_string(),
                    submission_capability_level: parse_capability(level),
                    verified_email: email,
                    official_grievance_portal: portal,
                };
                authorities.insert(id.to_string(), record.clone());
                authority_seeds.push(AuthoritySeed {
                    record,
                    government_level: item
                        .get("government_level")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown")
                        .to_string(),
                    state: item
                        .get("state")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Odisha")
                        .to_string(),
                    district: item
                        .get("district")
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                    municipality: item
                        .get("municipality")
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                    verification_source: item
                        .get("verification_source")
                        .and_then(|v| v.as_str())
                        .unwrap_or("civic1_pilot_dataset")
                        .to_string(),
                });
            }
        }
        if authorities.is_empty() {
            return Err("Authorities dataset contains no valid authority records".to_string());
        }

        let zones: JurisdictionZones =
            find_dataset_in(roots, "datasets/jurisdictions/bhubaneswar_zones.json")
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(default_zones);

        Ok(Self {
            categories_raw,
            categories,
            category_seeds,
            authorities_raw,
            authorities,
            authority_seeds,
            zones,
        })
    }
}

#[derive(Clone)]
pub struct AppState {
    pub repo: Arc<dyn Repository>,
    pub refs: Arc<ReferenceData>,
    pub jwt_keys: Arc<JwtKeyRing>,
    pub otp_provider: Arc<dyn OtpProvider>,
    pub object_store: Arc<dyn EvidenceObjectStore>,
    pub malware_scanner: Arc<dyn MalwareScanner>,
}

impl AppState {
    /// Production startup: requires `DATABASE_URL` and initializes `PostgresRepository`,
    /// runs SQL migrations, verifies schema parity, and seeds reference datasets.
    pub async fn from_env() -> Result<Self, String> {
        let database_url = std::env::var("DATABASE_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                "DATABASE_URL must be set to start civic1-api (in-memory store is disabled in production)"
                    .to_string()
            })?;

        let jwt_keys = Arc::new(JwtKeyRing::from_env()?);
        let otp_provider = select_otp_provider_from_env()
            .map_err(|e| format!("OTP provider configuration error: {e}"))?;
        let object_store = object_store_from_env()?;
        let malware_scanner = malware_scanner_from_env()?;

        let refs = Arc::new(ReferenceData::load_default()?);
        let pg = PostgresRepository::connect(&database_url)
            .await
            .map_err(|e| format!("Failed to connect to Postgres: {e}"))?;
        pg.run_migrations()
            .await
            .map_err(|e| format!("Failed to run migrations: {e}"))?;
        pg.verify_schema_parity()
            .await
            .map_err(|e| format!("Schema parity check failed: {e}"))?;
        pg.seed_reference_data(&refs.category_seeds, &refs.authority_seeds)
            .await
            .map_err(|e| format!("Failed to seed reference data: {e}"))?;

        Ok(Self {
            repo: Arc::new(pg),
            refs,
            jwt_keys,
            otp_provider,
            object_store,
            malware_scanner,
        })
    }

    pub async fn try_new_with_repo(
        repo: Arc<dyn Repository>,
        roots: &[PathBuf],
    ) -> Result<Self, String> {
        let refs = Arc::new(ReferenceData::load_in(roots)?);
        repo.seed_reference_data(&refs.category_seeds, &refs.authority_seeds)
            .await
            .map_err(|e| format!("Failed to seed reference data: {e}"))?;
        Ok(Self {
            repo,
            refs,
            jwt_keys: Arc::new(JwtKeyRing::dev_default()),
            otp_provider: Arc::new(LogOnlyDevOtpProvider::new()),
            object_store: Arc::new(InMemoryObjectStore::new()),
            malware_scanner: Arc::new(EicarTestScanner),
        })
    }

    pub async fn try_new_in_memory_with_auth(
        jwt_keys: JwtKeyRing,
        otp_provider: Arc<dyn OtpProvider>,
    ) -> Result<Self, String> {
        let roots = [
            PathBuf::from("."),
            PathBuf::from(".."),
            PathBuf::from("../.."),
        ];
        let refs = Arc::new(ReferenceData::load_in(&roots)?);
        let repo: Arc<dyn Repository> = Arc::new(InMemoryRepository::new());
        repo.seed_reference_data(&refs.category_seeds, &refs.authority_seeds)
            .await
            .map_err(|e| format!("Failed to seed reference data: {e}"))?;
        Ok(Self {
            repo,
            refs,
            jwt_keys: Arc::new(jwt_keys),
            otp_provider,
            object_store: Arc::new(InMemoryObjectStore::new()),
            malware_scanner: Arc::new(EicarTestScanner),
        })
    }

    pub async fn try_new_in_memory_with_evidence(
        object_store: Arc<dyn EvidenceObjectStore>,
        malware_scanner: Arc<dyn MalwareScanner>,
    ) -> Result<Self, String> {
        let mut st = Self::try_new_in_memory().await?;
        st.object_store = object_store;
        st.malware_scanner = malware_scanner;
        Ok(st)
    }

    /// Explicit test helper using `InMemoryRepository`.
    pub async fn try_new_in_memory() -> Result<Self, String> {
        let roots = [
            PathBuf::from("."),
            PathBuf::from(".."),
            PathBuf::from("../.."),
        ];
        Self::try_new_in_memory_in(&roots).await
    }

    pub async fn try_new_in_memory_in(roots: &[PathBuf]) -> Result<Self, String> {
        let repo: Arc<dyn Repository> = Arc::new(InMemoryRepository::new());
        Self::try_new_with_repo(repo, roots).await
    }
}
