use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CapabilityLevel {
    A, // Authorized API
    B, // Official Email
    C, // Assisted Portal
    D, // Manual Procedure
    E, // Unsupported
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterCapabilities {
    pub authority_id: String,
    pub capability_level: CapabilityLevel,
    pub supports_direct_api: bool,
    pub supports_official_email: bool,
    pub supports_assisted_portal: bool,
    pub supports_status_sync: bool,
}
