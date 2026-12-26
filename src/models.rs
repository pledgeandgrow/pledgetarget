use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntityKind {
    Username,
    Email,
    Domain,
    Phone,
    Ip,
    Url,
    Breach,
    Person,
    Company,
}

impl std::fmt::Display for EntityKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EntityKind::Username => write!(f, "username"),
            EntityKind::Email => write!(f, "email"),
            EntityKind::Domain => write!(f, "domain"),
            EntityKind::Phone => write!(f, "phone"),
            EntityKind::Ip => write!(f, "ip"),
            EntityKind::Url => write!(f, "url"),
            EntityKind::Breach => write!(f, "breach"),
            EntityKind::Person => write!(f, "person"),
            EntityKind::Company => write!(f, "company"),
        }
    }
}

impl std::str::FromStr for EntityKind {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "username" | "user" => Ok(EntityKind::Username),
            "email" | "mail" => Ok(EntityKind::Email),
            "domain" | "host" => Ok(EntityKind::Domain),
            "phone" | "tel" => Ok(EntityKind::Phone),
            "ip" => Ok(EntityKind::Ip),
            "url" => Ok(EntityKind::Url),
            "breach" => Ok(EntityKind::Breach),
            "person" | "name" => Ok(EntityKind::Person),
            "company" | "org" | "organization" => Ok(EntityKind::Company),
            _ => Err(format!("Unknown entity kind: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entity {
    pub kind: EntityKind,
    pub value: String,
}

impl Entity {
    pub fn new(kind: EntityKind, value: impl Into<String>) -> Self {
        Self {
            kind,
            value: value.into(),
        }
    }

    pub fn username(value: impl Into<String>) -> Self {
        Self::new(EntityKind::Username, value)
    }

    pub fn email(value: impl Into<String>) -> Self {
        Self::new(EntityKind::Email, value)
    }

    pub fn domain(value: impl Into<String>) -> Self {
        Self::new(EntityKind::Domain, value)
    }

    #[allow(dead_code)]
    pub fn phone(value: impl Into<String>) -> Self {
        Self::new(EntityKind::Phone, value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ScanMode {
    #[value(name = "check")]
    Check,
    #[value(name = "full")]
    Full,
}

impl std::fmt::Display for ScanMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScanMode::Check => write!(f, "check"),
            ScanMode::Full => write!(f, "full"),
        }
    }
}

impl std::str::FromStr for ScanMode {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "check" | "quick" => Ok(ScanMode::Check),
            "full" | "deep" => Ok(ScanMode::Full),
            _ => Err(format!("Unknown scan mode: {}", s)),
        }
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ScanOptions {
    pub proxy: Option<String>,
    pub proxy_list: Option<PathBuf>,
    pub tor_control: Option<String>,
    pub tor_rotate_every: usize,
    pub timeout: u64,
    pub concurrent: usize,
    pub verbose: bool,
    pub mode: ScanMode,
    pub output: OutputFormat,
    pub output_file: Option<PathBuf>,
    pub found_only: bool,
    pub auth_file: Option<PathBuf>,
    pub auth_headers: HashMap<String, HashMap<String, String>>,
    pub use_reader: bool,
    pub plugin_dir: PathBuf,
    pub platforms: Option<Vec<String>>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            proxy: None,
            proxy_list: None,
            tor_control: None,
            tor_rotate_every: 10,
            timeout: 30,
            concurrent: 50,
            verbose: false,
            mode: ScanMode::Check,
            output: OutputFormat::Text,
            output_file: None,
            found_only: false,
            auth_file: None,
            auth_headers: HashMap::new(),
            use_reader: false,
            plugin_dir: PathBuf::from("plugins/username"),
            platforms: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Text,
    Json,
    Csv,
    Html,
}

impl std::fmt::Display for OutputFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutputFormat::Text => write!(f, "text"),
            OutputFormat::Json => write!(f, "json"),
            OutputFormat::Csv => write!(f, "csv"),
            OutputFormat::Html => write!(f, "html"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub module: String,
    pub source: String,
    pub entity: String,
    pub entity_kind: EntityKind,
    pub found: bool,
    pub url: Option<String>,
    pub status_code: Option<u16>,
    pub response_time_ms: Option<u64>,
    pub data: Option<serde_json::Value>,
    pub error: Option<String>,
}

impl Finding {
    pub fn new(module: &str, source: &str, entity: &Entity) -> Self {
        Self {
            module: module.to_string(),
            source: source.to_string(),
            entity: entity.value.clone(),
            entity_kind: entity.kind,
            found: false,
            url: None,
            status_code: None,
            response_time_ms: None,
            data: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileData {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra: Option<HashMap<String, String>>,
}
