pub mod breach;
pub mod domain;
pub mod email;
pub mod ip;
pub mod news;
pub mod people;
pub mod phone;
pub mod records;
pub mod url;
pub mod username;

use crate::models::{Entity, EntityKind, Finding, ScanOptions};
use async_trait::async_trait;
use std::collections::HashMap;

#[async_trait]
pub trait OsintModule: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn entity_kinds(&self) -> &[EntityKind];
    async fn investigate(
        &self,
        entity: &Entity,
        options: &ScanOptions,
    ) -> anyhow::Result<Vec<Finding>>;
}

pub fn registry() -> HashMap<String, Box<dyn OsintModule>> {
    let mut modules: HashMap<String, Box<dyn OsintModule>> = HashMap::new();
    modules.insert("username".to_string(), Box::new(username::UsernameModule::new()));
    modules.insert("email".to_string(), Box::new(email::EmailModule::new()));
    modules.insert("domain".to_string(), Box::new(domain::DomainModule::new()));
    modules.insert("phone".to_string(), Box::new(phone::PhoneModule::new()));
    modules.insert("breach".to_string(), Box::new(breach::BreachModule::new()));
    modules.insert("ip".to_string(), Box::new(ip::IpModule::new()));
    modules.insert("people".to_string(), Box::new(people::PeopleModule::new()));
    modules.insert("records".to_string(), Box::new(records::RecordsModule::new()));
    modules.insert("news".to_string(), Box::new(news::NewsModule::new()));
    modules.insert("url".to_string(), Box::new(url::UrlModule::new()));
    modules
}

pub fn modules_for_entity(kind: EntityKind) -> Vec<Box<dyn OsintModule>> {
    let registry = registry();
    registry
        .into_values()
        .filter(|m| m.entity_kinds().contains(&kind))
        .collect()
}
