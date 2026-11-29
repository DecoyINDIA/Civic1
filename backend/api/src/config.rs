use civic1_domain::{BoundingBox, JurisdictionZones, SpecialCorridor};
use civic1_integrations::CapabilityLevel;
use std::{fs, path::PathBuf};

pub const MAX_OTP_ATTEMPTS: u32 = 5;
pub const OTP_TTL_SECONDS: i64 = 300;
pub const ACCESS_TOKEN_TTL_SECONDS: i64 = 900;
pub const REFRESH_TOKEN_TTL_DAYS: i64 = 30;
pub const OTP_RATE_WINDOW_SECONDS: i64 = 900;
pub const OTP_REQUEST_RATE_LIMIT_MAX: u32 = 5;
pub const OTP_VERIFY_FAIL_LOCKOUT_THRESHOLD: u32 = 5;
pub const OTP_LOCKOUT_SECONDS: i64 = 900;

pub fn is_dev_or_test_env() -> bool {
    if cfg!(not(debug_assertions)) {
        return false;
    }
    matches!(
        std::env::var("CIVIC1_ENV").as_deref(),
        Ok("development") | Ok("test")
    )
}

pub fn should_echo_dev_otp() -> bool {
    is_dev_or_test_env()
}

pub fn find_dataset_in(roots: &[PathBuf], rel_path: &str) -> Option<String> {
    for root in roots {
        let p = root.join(rel_path);
        if let Ok(content) = fs::read_to_string(p) {
            return Some(content);
        }
    }
    None
}

pub fn parse_capability(s: &str) -> CapabilityLevel {
    match s {
        "A" => CapabilityLevel::A,
        "B" => CapabilityLevel::B,
        "C" => CapabilityLevel::C,
        "D" => CapabilityLevel::D,
        _ => CapabilityLevel::E,
    }
}

pub fn default_zones() -> JurisdictionZones {
    JurisdictionZones {
        bmc_bounding_box: BoundingBox {
            min_lat: 20.195,
            max_lat: 20.38,
            min_lon: 85.755,
            max_lon: 85.915,
        },
        odisha_bounding_box: BoundingBox {
            min_lat: 17.78,
            max_lat: 22.57,
            min_lon: 81.37,
            max_lon: 87.53,
        },
        special_corridors: vec![
            SpecialCorridor {
                id: "NH16_BHUBANESWAR".to_string(),
                owner_authority_id: "IN-NAT-NHAI".to_string(),
                keywords: vec![
                    "nh-16".to_string(),
                    "nh16".to_string(),
                    "national highway 16".to_string(),
                ],
                polyline_waypoints: vec![[20.2569, 85.7792], [20.2961, 85.8245], [20.321, 85.881]],
                corridor_buffer_meters: 120.0,
            },
            SpecialCorridor {
                id: "PWD_ARTERIAL_BHUBANESWAR".to_string(),
                owner_authority_id: "IN-OD-WORKS-PWD".to_string(),
                keywords: vec![
                    "janpath".to_string(),
                    "sachivalaya marg".to_string(),
                    "pwd road".to_string(),
                ],
                polyline_waypoints: vec![[20.268, 85.843], [20.285, 85.844]],
                corridor_buffer_meters: 100.0,
            },
        ],
    }
}
