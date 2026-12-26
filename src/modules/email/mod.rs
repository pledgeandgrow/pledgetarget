use crate::models::{Entity, EntityKind, Finding, ScanOptions};
use crate::modules::OsintModule;
use async_trait::async_trait;
use md5::{Digest, Md5};
use std::time::Duration;

pub struct EmailModule;

impl EmailModule {
    pub fn new() -> Self {
        Self
    }
}

const USER_AGENT: &str = "PledgeTarget/0.2.0";

fn email_hash(email: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(email.trim().to_lowercase().as_bytes());
    format!("{:x}", hasher.finalize())
}

struct SiteCheck {
    name: &'static str,
    url: &'static str,
    method: &'static str,
    body: Option<&'static str>,
    found_indicator: &'static str,
    not_found_indicator: &'static str,
}

const HOLEHE_SITES: &[SiteCheck] = &[
    SiteCheck {
        name: "Spotify",
        url: "https://spclient.wg.spotify.com/signup/public/v1/account",
        method: "GET",
        body: None,
        found_indicator: "\"status\":200",
        not_found_indicator: "\"status\":320",
    },
    SiteCheck {
        name: "Adobe",
        url: "https://idp.adobe.com/ims/check/v1/email",
        method: "GET",
        body: None,
        found_indicator: "\"existingAccount\":true",
        not_found_indicator: "\"existingAccount\":false",
    },
    SiteCheck {
        name: "Twitter/X",
        url: "https://api.twitter.com/i/users/email_available.json",
        method: "GET",
        body: None,
        found_indicator: "\"available\":false",
        not_found_indicator: "\"available\":true",
    },
    SiteCheck {
        name: "Pinterest",
        url: "https://www.pinterest.com/_ng/api/v1/users/exists/",
        method: "GET",
        body: None,
        found_indicator: "\"exists\":true",
        not_found_indicator: "\"exists\":false",
    },
    SiteCheck {
        name: "GitHub",
        url: "https://github.com/account/email_available",
        method: "GET",
        body: None,
        found_indicator: "\"available\":false",
        not_found_indicator: "\"available\":true",
    },
    SiteCheck {
        name: "Firefox/Mozilla",
        url: "https://api.accounts.firefox.com/v1/account/status",
        method: "POST",
        body: Some("{\"email\":\"{email}\"}"),
        found_indicator: "\"exists\":true",
        not_found_indicator: "\"exists\":false",
    },
    SiteCheck {
        name: "Imgur",
        url: "https://imgur.com/account/email_available",
        method: "GET",
        body: None,
        found_indicator: "\"available\":false",
        not_found_indicator: "\"available\":true",
    },
    SiteCheck {
        name: "Discord",
        url: "https://discord.com/api/v9/auth/register",
        method: "POST",
        body: Some("{\"email\":\"{email}\"}"),
        found_indicator: "\"email\"",
        not_found_indicator: "\"taken\":false",
    },
];

async fn holehe_check(
    client: &reqwest::Client,
    email: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let mut registered: Vec<String> = Vec::new();
    let mut not_registered: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    for site in HOLEHE_SITES {
        let url = if site.url.contains("{email}") {
            site.url.replace("{email}", &urlencoding::encode(email))
        } else if site.url.contains("?") {
            format!("{}&email={}", site.url, urlencoding::encode(email))
        } else {
            format!("{}?email={}", site.url, urlencoding::encode(email))
        };

        let body = site.body.map(|b| b.replace("{email}", email));

        let resp = match site.method {
            "POST" => client.post(&url).header("User-Agent", USER_AGENT).header("Content-Type", "application/json").body(body.unwrap_or_default()).send().await,
            _ => client.get(&url).header("User-Agent", USER_AGENT).send().await,
        };

        match resp {
            Ok(r) => {
                let text = r.text().await.unwrap_or_default();
                if text.contains(site.found_indicator) {
                    registered.push(site.name.to_string());
                } else if text.contains(site.not_found_indicator) {
                    not_registered.push(site.name.to_string());
                } else {
                    errors.push(format!("{}: unexpected response", site.name));
                }
            }
            Err(e) => {
                errors.push(format!("{}: {}", site.name, e));
            }
        }
    }

    let found = !registered.is_empty();

    Finding {
        module: "email".to_string(),
        source: "Site Registration (holehe)".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: None,
        status_code: None,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data: Some(serde_json::json!({
            "registered": registered,
            "notRegistered": not_registered,
            "errors": errors,
            "registeredCount": registered.len(),
        })),
        error: None,
    }
}

async fn google_account_search(
    client: &reqwest::Client,
    email: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let query = format!("\"{}\"", email);
    let url = format!(
        "https://www.google.com/search?q={}&num=10",
        urlencoding::encode(&query)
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

            let mut results: Vec<serde_json::Value> = Vec::new();

            let email_re = regex::Regex::new(
                r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}",
            ).unwrap();

            for mat in email_re.find_iter(&text) {
                let found_email = mat.as_str();
                if found_email.eq_ignore_ascii_case(email) {
                    continue;
                }
                results.push(serde_json::json!({
                    "email": found_email,
                }));
            }

            let has_google = text.contains("google.com/maps/contrib")
                || text.contains("google.com/maps")
                || text.contains("plus.google.com")
                || text.contains("google.com/profiles");

            let has_linkedin = text.contains("linkedin.com/in/")
                || text.contains("linkedin.com/pub/");

            let has_github = text.contains("github.com/");

            let has_gravatar = text.contains("gravatar.com");

            let mut mentions: Vec<String> = Vec::new();
            if text.contains("review") || text.contains("Review") {
                mentions.push("reviews".to_string());
            }
            if text.contains("profile") || text.contains("Profile") {
                mentions.push("profiles".to_string());
            }

            let count = results.len();
            let found = count > 0 || has_google || has_linkedin || has_github || has_gravatar;

            (
                found,
                Some(serde_json::json!({
                    "associatedEmails": results.into_iter().take(10).collect::<Vec<_>>(),
                    "googleAccount": has_google,
                    "linkedin": has_linkedin,
                    "github": has_github,
                    "gravatar": has_gravatar,
                    "mentionTypes": mentions,
                })),
                Some(status_code),
                None,
            )
        }
        Err(e) => (false, None, None, Some(e.to_string())),
    };

    Finding {
        module: "email".to_string(),
        source: "Google Search".to_string(),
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

async fn check_gravatar(
    client: &reqwest::Client,
    email: &str,
    entity: &Entity,
) -> Finding {
    let hash = email_hash(email);
    let avatar_url = format!("https://www.gravatar.com/avatar/{}?d=404&s=80", hash);
    let profile_url = format!("https://www.gravatar.com/{}.json", hash);

    let start = std::time::Instant::now();

    let avatar_resp = client.get(&avatar_url).send().await;
    let avatar_found = matches!(avatar_resp, Ok(r) if r.status().as_u16() == 200);

    let (profile_data, profile_found) = if avatar_found {
        let profile_resp = client.get(&profile_url).send().await;
        match profile_resp {
            Ok(r) if r.status().as_u16() == 200 => {
                let json: serde_json::Value = r.json().await.unwrap_or(serde_json::Value::Null);
                if let Some(entry) = json.get("entry").and_then(|e| e.get(0)) {
                    let name = entry
                        .get("displayName")
                        .and_then(|d| d.as_str())
                        .unwrap_or("");
                    let username = entry
                        .get("preferredUsername")
                        .and_then(|d| d.as_str())
                        .unwrap_or("");
                    let about = entry
                        .get("aboutMe")
                        .and_then(|d| d.as_str())
                        .unwrap_or("");
                    let accounts: Vec<String> = entry
                        .get("accounts")
                        .and_then(|a| a.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|acc| {
                                    acc.get("shortname")
                                        .and_then(|s| s.as_str())
                                        .map(|s| s.to_string())
                                })
                                .collect()
                        })
                        .unwrap_or_default();

                    (
                        Some(serde_json::json!({
                            "displayName": name,
                            "username": username,
                            "aboutMe": about,
                            "linkedAccounts": accounts,
                            "avatarUrl": format!("https://www.gravatar.com/avatar/{}?s=80", hash),
                            "profileUrl": format!("https://www.gravatar.com/{}", hash),
                        })),
                        true,
                    )
                } else {
                    (None, false)
                }
            }
            _ => (None, false),
        }
    } else {
        (None, false)
    };

    let elapsed = start.elapsed().as_millis() as u64;

    Finding {
        module: "email".to_string(),
        source: "Gravatar".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found: profile_found,
        url: Some(format!("https://www.gravatar.com/{}", hash)),
        status_code: if avatar_found { Some(200) } else { Some(404) },
        response_time_ms: Some(elapsed),
        data: profile_data,
        error: None,
    }
}

#[async_trait]
impl OsintModule for EmailModule {
    fn name(&self) -> &str {
        "email"
    }

    fn description(&self) -> &str {
        "Email investigation — Gravatar profile lookup, site registration checks (holehe-style), \
         Google account search, linked account discovery"
    }

    fn entity_kinds(&self) -> &[EntityKind] {
        &[EntityKind::Email]
    }

    async fn investigate(
        &self,
        entity: &Entity,
        options: &ScanOptions,
    ) -> anyhow::Result<Vec<Finding>> {
        let mut findings = Vec::new();

        let email = &entity.value;
        let email_regex = regex::Regex::new(r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$").unwrap();

        if !email_regex.is_match(email) {
            findings.push(Finding {
                data: Some(serde_json::json!({
                    "error": "Invalid email format",
                    "email": email,
                })),
                ..Finding::new("email", "validation", entity)
            });
            return Ok(findings);
        }

        findings.push(Finding {
            found: true,
            data: Some(serde_json::json!({
                "valid": true,
                "email": email,
                "domain": email.split('@').nth(1),
            })),
            ..Finding::new("email", "validation", entity)
        });

        let client = crate::net::proxy::build_client(
            options.proxy.as_deref(),
            Duration::from_secs(options.timeout),
            "PledgeTarget/0.2.0",
        )?;

        let gravatar = check_gravatar(&client, email, entity).await;
        findings.push(gravatar);

        let holehe = holehe_check(&client, email, entity).await;
        findings.push(holehe);

        let google = google_account_search(&client, email, entity).await;
        findings.push(google);

        Ok(findings)
    }
}
