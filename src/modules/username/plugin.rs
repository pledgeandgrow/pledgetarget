use crate::modules::username::models::{CheckConfig, PlatformConfig, ScrapeConfig};
use regex::Regex;
use scraper::Selector;
use std::path::Path;

pub fn load_plugins(dir: &Path, verbose: bool) -> anyhow::Result<Vec<PlatformConfig>> {
    let mut configs = Vec::new();

    if !dir.exists() {
        anyhow::bail!("Plugin directory not found: {}", dir.display());
    }

    let entries = std::fs::read_dir(dir)?;

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        if path.extension().and_then(|e| e.to_str()) == Some("toml") {
            let content = std::fs::read_to_string(&path)?;
            match toml::from_str::<PlatformConfig>(&content) {
                Ok(config) => {
                    if let Err(err) = validate_plugin(&config) {
                        eprintln!("  Invalid plugin {}: {}", path.display(), err);
                        continue;
                    }
                    if verbose {
                        eprintln!("  Loaded plugin: {} ({})", config.platform.name, path.display());
                    }
                    configs.push(config);
                }
                Err(e) => {
                    eprintln!("  Failed to parse plugin {}: {}", path.display(), e);
                }
            }
        }
    }

    configs.sort_by(|a, b| a.platform.name.cmp(&b.platform.name));

    Ok(configs)
}

pub fn validate_plugin(config: &PlatformConfig) -> Result<(), String> {
    if !config.platform.url.contains("{username}") {
        return Err(format!(
            "platform.url must contain '{{username}}' placeholder (got: {})",
            config.platform.url
        ));
    }

    validate_check(&config.check)?;

    if let Some(scrape) = &config.scrape {
        validate_scrape(scrape)?;
    }

    Ok(())
}

pub fn validate_check(check: &CheckConfig) -> Result<(), String> {
    match check {
        CheckConfig::StatusCode { expect } => {
            if *expect < 100 || *expect > 599 {
                return Err(format!("Invalid status code: {} (must be 100-599)", expect));
            }
        }
        CheckConfig::Regex { pattern, .. } => {
            Regex::new(pattern)
                .map_err(|e| format!("Invalid regex pattern '{}': {}", pattern, e))?;
        }
        CheckConfig::Redirect { contains, .. } => {
            if contains.is_empty() {
                return Err("redirect.contains must not be empty".to_string());
            }
        }
        CheckConfig::All { checks } | CheckConfig::Any { checks } => {
            if checks.is_empty() {
                return Err("combined check must have at least one sub-check".to_string());
            }
            for sub_check in checks {
                validate_check(sub_check)?;
            }
        }
    }
    Ok(())
}

fn validate_scrape(scrape: &ScrapeConfig) -> Result<(), String> {
    if let Some(selector) = &scrape.name_selector {
        Selector::parse(selector)
            .map_err(|e| format!("Invalid name_selector '{}': {}", selector, e))?;
    }
    if let Some(selector) = &scrape.bio_selector {
        Selector::parse(selector)
            .map_err(|e| format!("Invalid bio_selector '{}': {}", selector, e))?;
    }
    if let Some(selector) = &scrape.avatar_selector {
        Selector::parse(selector)
            .map_err(|e| format!("Invalid avatar_selector '{}': {}", selector, e))?;
    }
    if let Some(extra) = &scrape.extra_selectors {
        for (key, selector) in extra {
            Selector::parse(selector)
                .map_err(|e| format!("Invalid extra_selector '{}' for '{}': {}", selector, key, e))?;
        }
    }
    Ok(())
}
