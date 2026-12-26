use crate::models::{Entity, EntityKind, Finding, ScanOptions};
use crate::modules::OsintModule;
use async_trait::async_trait;

pub struct BreachModule;

impl BreachModule {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl OsintModule for BreachModule {
    fn name(&self) -> &str {
        "breach"
    }

    fn description(&self) -> &str {
        "Breach data lookup — check if emails/usernames appear in known data breaches"
    }

    fn entity_kinds(&self) -> &[EntityKind] {
        &[EntityKind::Email, EntityKind::Username, EntityKind::Breach]
    }

    async fn investigate(
        &self,
        entity: &Entity,
        _options: &ScanOptions,
    ) -> anyhow::Result<Vec<Finding>> {
        let mut findings = Vec::new();

        let placeholder = Finding::new("breach", "placeholder", entity);
        findings.push(Finding {
            data: Some(serde_json::json!({
                "note": "Breach module is not yet implemented",
                "entity": entity.value,
                "entity_kind": entity.kind.to_string(),
                "planned_features": [
                    "HaveIBeenPwned API integration",
                    "Dehashed search",
                    "Breach compilation lookup",
                    "Paste site monitoring",
                ],
            })),
            ..placeholder
        });

        Ok(findings)
    }
}
