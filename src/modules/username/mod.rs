pub mod engine;
pub mod models;
pub mod plugin;

use crate::models::{Entity, EntityKind, Finding, ScanOptions};
use crate::modules::OsintModule;
use async_trait::async_trait;

pub struct UsernameModule;

impl UsernameModule {
    pub fn new() -> Self {
        Self
    }
}

fn cross_reference_findings(findings: &[Finding], entity: &Entity) -> Finding {
    let found_platforms: Vec<&Finding> = findings.iter().filter(|f| f.found).collect();
    let platform_count = found_platforms.len();

    let mut profile_names: Vec<String> = Vec::new();
    let mut profile_bios: Vec<String> = Vec::new();
    let mut avatar_urls: Vec<String> = Vec::new();
    let mut extra_fields: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();

    for f in &found_platforms {
        if let Some(data) = &f.data {
            if let Some(name) = data.get("name").and_then(|n| n.as_str()) {
                if !name.is_empty() {
                    profile_names.push(format!("{}: {}", f.source, name));
                }
            }
            if let Some(bio) = data.get("bio").and_then(|b| b.as_str()) {
                if !bio.is_empty() {
                    profile_bios.push(format!("{}: {}", f.source, bio));
                }
            }
            if let Some(avatar) = data.get("avatar_url").and_then(|a| a.as_str()) {
                if !avatar.is_empty() {
                    avatar_urls.push(avatar.to_string());
                }
            }
            if let Some(extra) = data.get("extra").and_then(|e| e.as_object()) {
                for (key, val) in extra {
                    if let Some(s) = val.as_str() {
                        if !s.is_empty() {
                            extra_fields
                                .entry(key.clone())
                                .or_default()
                                .push(format!("{}: {}", f.source, s));
                        }
                    }
                }
            }
        }
    }

    let unique_names: std::collections::BTreeSet<String> =
        profile_names.iter().cloned().collect();
    let name_variants: Vec<String> = unique_names.into_iter().collect();

    let cross_ref_data = serde_json::json!({
        "platformsFound": platform_count,
        "platforms": found_platforms.iter().map(|f| f.source.clone()).collect::<Vec<_>>(),
        "nameVariants": name_variants,
        "bios": profile_bios,
        "avatars": avatar_urls,
        "extraFields": extra_fields,
        "username": entity.value,
    });

    Finding {
        module: "username".to_string(),
        source: "Cross-Reference".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found: platform_count > 0,
        url: None,
        status_code: None,
        response_time_ms: None,
        data: Some(cross_ref_data),
        error: None,
    }
}

#[async_trait]
impl OsintModule for UsernameModule {
    fn name(&self) -> &str {
        "username"
    }

    fn description(&self) -> &str {
        "Username enumeration across social media platforms and websites (Sherlock-style), \
         cross-reference analysis of found profiles"
    }

    fn entity_kinds(&self) -> &[EntityKind] {
        &[EntityKind::Username]
    }

    async fn investigate(
        &self,
        entity: &Entity,
        options: &ScanOptions,
    ) -> anyhow::Result<Vec<Finding>> {
        let configs = plugin::load_plugins(&options.plugin_dir, options.verbose)?;

        let configs: Vec<_> = if let Some(platforms) = &options.platforms {
            let platforms_lower: Vec<String> =
                platforms.iter().map(|p| p.to_lowercase()).collect();
            configs
                .into_iter()
                .filter(|c| platforms_lower.contains(&c.platform.name.to_lowercase()))
                .collect()
        } else {
            configs
        };

        if configs.is_empty() {
            anyhow::bail!(
                "No plugins found in {} matching your criteria",
                options.plugin_dir.display()
            );
        }

        if options.verbose {
            eprintln!("Loaded {} plugins", configs.len());
        }

        let mut engine = engine::ScanEngine::new(
            options.proxy.as_deref(),
            options.timeout,
            options.concurrent,
        )?;

        if options.use_reader {
            engine = engine.with_reader();
        }

        if !options.auth_headers.is_empty() {
            engine = engine.with_auth_headers(options.auth_headers.clone());
        }

        let results = engine
            .scan(&configs, &entity.value, options.mode, options.verbose)
            .await?;

        let mut findings: Vec<Finding> = results
            .into_iter()
            .map(|r| Finding {
                module: "username".to_string(),
                source: r.platform,
                entity: r.username,
                entity_kind: EntityKind::Username,
                found: r.found,
                url: Some(r.url),
                status_code: r.status_code,
                response_time_ms: r.response_time_ms,
                data: r
                    .profile_data
                    .map(|p| serde_json::to_value(p).unwrap_or(serde_json::Value::Null)),
                error: r.error,
            })
            .collect();

        let cross_ref = cross_reference_findings(&findings, entity);
        findings.push(cross_ref);

        Ok(findings)
    }
}
