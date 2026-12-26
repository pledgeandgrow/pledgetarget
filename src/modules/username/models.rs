use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
pub struct PlatformConfig {
    pub platform: PlatformMeta,
    pub check: CheckConfig,
    #[serde(default)]
    pub scrape: Option<ScrapeConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlatformMeta {
    pub name: String,
    pub url: String,
    #[serde(default = "default_method")]
    pub method: String,
    #[serde(default = "default_rate_limit")]
    pub rate_limit: u32,
    #[serde(default)]
    pub requires_auth: bool,
    #[serde(default)]
    pub headers: Option<HashMap<String, String>>,
    #[serde(default = "default_max_retries")]
    pub max_retries: u32,
    #[serde(default = "default_max_body_size")]
    pub max_body_size_mb: u64,
}

fn default_method() -> String {
    "GET".to_string()
}

fn default_rate_limit() -> u32 {
    10
}

fn default_max_retries() -> u32 {
    3
}

fn default_max_body_size() -> u64 {
    10
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type")]
pub enum CheckConfig {
    #[serde(rename = "status_code")]
    StatusCode { expect: u16 },
    #[serde(rename = "regex")]
    Regex {
        pattern: String,
        #[serde(default)]
        negate: bool,
    },
    #[serde(rename = "redirect")]
    Redirect {
        contains: String,
        #[serde(default)]
        negate: bool,
    },
    #[serde(rename = "all")]
    All { checks: Vec<CheckConfig> },
    #[serde(rename = "any")]
    Any { checks: Vec<CheckConfig> },
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScrapeConfig {
    #[serde(default)]
    pub name_selector: Option<String>,
    #[serde(default)]
    pub bio_selector: Option<String>,
    #[serde(default)]
    pub avatar_selector: Option<String>,
    #[serde(default)]
    pub extra_selectors: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanResult {
    pub platform: String,
    pub username: String,
    pub url: String,
    pub found: bool,
    pub status_code: Option<u16>,
    pub response_time_ms: Option<u64>,
    pub profile_data: Option<crate::models::ProfileData>,
    pub error: Option<String>,
}
