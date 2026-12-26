use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Deserialize, Default)]
#[allow(dead_code)]
pub struct Config {
    #[serde(default)]
    pub defaults: Defaults,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize, Default)]
pub struct Defaults {
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub output: Option<String>,
    #[serde(default)]
    pub plugin_dir: Option<String>,
    #[serde(default)]
    pub proxy: Option<String>,
    #[serde(default)]
    pub timeout: Option<u64>,
    #[serde(default)]
    pub concurrent: Option<usize>,
}

#[allow(dead_code)]
pub fn load_config(path: &Path) -> Option<Config> {
    if !path.exists() {
        return None;
    }
    let content = std::fs::read_to_string(path).ok()?;
    match toml::from_str::<Config>(&content) {
        Ok(config) => Some(config),
        Err(e) => {
            eprintln!("Warning: Failed to parse config file {}: {}", path.display(), e);
            None
        }
    }
}
