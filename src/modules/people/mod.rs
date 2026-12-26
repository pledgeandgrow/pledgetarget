use crate::models::{Entity, EntityKind, Finding, ScanOptions};
use crate::modules::OsintModule;
use async_trait::async_trait;
use std::time::Duration;

pub struct PeopleModule;

impl PeopleModule {
    pub fn new() -> Self {
        Self
    }
}

const USER_AGENT: &str = "PledgeTarget/0.2.0";

async fn wikipedia_search(
    client: &reqwest::Client,
    query: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!(
        "https://en.wikipedia.org/w/api.php?action=query&list=search&srsearch={}&format=json&srlimit=5",
        urlencoding::encode(query)
    );

    let resp = client
        .get(&url)
        .header("User-Agent", USER_AGENT)
        .send()
        .await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let json: serde_json::Value = r.json().await.unwrap_or(serde_json::Value::Null);

            let results: Vec<serde_json::Value> = json
                .get("query")
                .and_then(|q| q.get("search"))
                .and_then(|s| s.as_array())
                .map(|arr| {
                    arr.iter()
                        .map(|item| {
                            serde_json::json!({
                                "title": item.get("title").and_then(|t| t.as_str()),
                                "snippet": item.get("snippet").and_then(|s| s.as_str()),
                                "pageId": item.get("pageid").and_then(|p| p.as_u64()),
                                "url": item.get("title").and_then(|t| t.as_str()).map(|t| {
                                    format!("https://en.wikipedia.org/wiki/{}", t.replace(' ', "_"))
                                }),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            let count = results.len();
            if count > 0 {
                (
                    true,
                    Some(serde_json::json!({
                        "results": results,
                        "count": count,
                    })),
                    Some(status_code),
                    None,
                )
            } else {
                (false, None, Some(status_code), None)
            }
        }
        Err(e) => (false, None, None, Some(e.to_string())),
    };

    Finding {
        module: "people".to_string(),
        source: "Wikipedia".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(url),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

async fn opencorporates_search(
    client: &reqwest::Client,
    query: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!(
        "https://api.opencorporates.com/v0.4/companies/search?q={}",
        urlencoding::encode(query)
    );

    let resp = client
        .get(&url)
        .header("User-Agent", USER_AGENT)
        .send()
        .await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let json: serde_json::Value = r.json().await.unwrap_or(serde_json::Value::Null);

            let results: Vec<serde_json::Value> = json
                .get("results")
                .and_then(|r| r.get("companies"))
                .and_then(|c| c.as_array())
                .map(|arr| {
                    arr.iter()
                        .take(10)
                        .filter_map(|c| {
                            let company = c.get("company")?;
                            Some(serde_json::json!({
                                "name": company.get("name").and_then(|n| n.as_str()),
                                "companyNumber": company.get("company_number").and_then(|n| n.as_str()),
                                "jurisdiction": company.get("jurisdiction_code").and_then(|j| j.as_str()),
                                "incorporationDate": company.get("incorporation_date").and_then(|d| d.as_str()),
                                "companyType": company.get("company_type").and_then(|t| t.as_str()),
                                "status": company.get("current_status").and_then(|s| s.as_str()),
                                "address": company.get("registered_address_in_full").and_then(|a| a.as_str()),
                                "opencorporatesUrl": company.get("opencorporates_url").and_then(|u| u.as_str()),
                            }))
                        })
                        .collect()
                })
                .unwrap_or_default();

            let count = results.len();
            if count > 0 {
                (
                    true,
                    Some(serde_json::json!({
                        "companies": results,
                        "count": count,
                    })),
                    Some(status_code),
                    None,
                )
            } else {
                (false, None, Some(status_code), None)
            }
        }
        Err(e) => (false, None, None, Some(e.to_string())),
    };

    Finding {
        module: "people".to_string(),
        source: "OpenCorporates".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(url),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

async fn username_identity_correlation(
    client: &reqwest::Client,
    query: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let search_query = format!("\"{}\" site:github.com OR site:linkedin.com/in OR site:twitter.com OR site:x.com OR site:reddit.com/user OR site:instagram.com OR site:facebook.com", query);
    let url = format!(
        "https://www.google.com/search?q={}&num=20",
        urlencoding::encode(&search_query)
    );

    let resp = client
        .get(&url)
        .header("User-Agent", USER_AGENT)
        .send()
        .await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let text = r.text().await.unwrap_or_default();

            let mut identities: std::collections::BTreeMap<String, Vec<String>> =
                std::collections::BTreeMap::new();

            let github_re = regex::Regex::new(r"github\.com/([a-zA-Z0-9_-]+)/?").unwrap();
            let linkedin_re = regex::Regex::new(r"linkedin\.com/in/([a-zA-Z0-9_-]+)/?").unwrap();
            let twitter_re = regex::Regex::new(r"(?:twitter|x)\.com/([a-zA-Z0-9_]+)/?").unwrap();
            let reddit_re = regex::Regex::new(r"reddit\.com/user/([a-zA-Z0-9_-]+)/?").unwrap();
            let instagram_re = regex::Regex::new(r"instagram\.com/([a-zA-Z0-9_.]+)/?").unwrap();
            let facebook_re = regex::Regex::new(r"facebook\.com/([a-zA-Z0-9.]+)/?").unwrap();

            for mat in github_re.captures_iter(&text) {
                if let Some(u) = mat.get(1) {
                    let username = u.as_str().to_string();
                    if username != "search" && username != "about" && username != "blog" {
                        identities
                            .entry("GitHub".to_string())
                            .or_default()
                            .push(username);
                    }
                }
            }
            for mat in linkedin_re.captures_iter(&text) {
                if let Some(u) = mat.get(1) {
                    identities
                        .entry("LinkedIn".to_string())
                        .or_default()
                        .push(u.as_str().to_string());
                }
            }
            for mat in twitter_re.captures_iter(&text) {
                if let Some(u) = mat.get(1) {
                    let username = u.as_str().to_string();
                    if username != "search" && username != "home" {
                        identities
                            .entry("Twitter/X".to_string())
                            .or_default()
                            .push(username);
                    }
                }
            }
            for mat in reddit_re.captures_iter(&text) {
                if let Some(u) = mat.get(1) {
                    identities
                        .entry("Reddit".to_string())
                        .or_default()
                        .push(u.as_str().to_string());
                }
            }
            for mat in instagram_re.captures_iter(&text) {
                if let Some(u) = mat.get(1) {
                    let username = u.as_str().to_string();
                    if username != "explore" && username != "accounts" {
                        identities
                            .entry("Instagram".to_string())
                            .or_default()
                            .push(username);
                    }
                }
            }
            for mat in facebook_re.captures_iter(&text) {
                if let Some(u) = mat.get(1) {
                    let username = u.as_str().to_string();
                    if username != "search" && username != "pages" {
                        identities
                            .entry("Facebook".to_string())
                            .or_default()
                            .push(username);
                    }
                }
            }

            let deduped: std::collections::BTreeMap<String, Vec<String>> = identities
                .into_iter()
                .map(|(k, v)| {
                    let unique: Vec<String> = v
                        .into_iter()
                        .collect::<std::collections::BTreeSet<_>>()
                        .into_iter()
                        .collect();
                    (k, unique)
                })
                .collect();

            let total_identities: usize = deduped.values().map(|v| v.len()).sum();
            let found = total_identities > 0;

            (
                found,
                Some(serde_json::json!({
                    "identities": deduped,
                    "totalAccounts": total_identities,
                    "searchQuery": query,
                })),
                Some(status_code),
                None,
            )
        }
        Err(e) => (false, None, None, Some(e.to_string())),
    };

    Finding {
        module: "people".to_string(),
        source: "Username Correlation".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(url),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

#[async_trait]
impl OsintModule for PeopleModule {
    fn name(&self) -> &str {
        "people"
    }

    fn description(&self) -> &str {
        "People search aggregator — Wikipedia profiles, OpenCorporates company/officer lookup, \
         cross-reference names across public data sources"
    }

    fn entity_kinds(&self) -> &[EntityKind] {
        &[EntityKind::Person, EntityKind::Company]
    }

    async fn investigate(
        &self,
        entity: &Entity,
        options: &ScanOptions,
    ) -> anyhow::Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let query = entity.value.trim();

        if query.is_empty() {
            findings.push(Finding {
                data: Some(serde_json::json!({
                    "error": "Empty search query",
                })),
                ..Finding::new("people", "validation", entity)
            });
            return Ok(findings);
        }

        let client = crate::net::proxy::build_client(
            options.proxy.as_deref(),
            Duration::from_secs(options.timeout),
            USER_AGENT,
        )?;

        let wiki = wikipedia_search(&client, query, entity).await;
        findings.push(wiki);

        let corp = opencorporates_search(&client, query, entity).await;
        findings.push(corp);

        let identity = username_identity_correlation(&client, query, entity).await;
        findings.push(identity);

        Ok(findings)
    }
}
