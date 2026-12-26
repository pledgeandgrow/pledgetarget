use crate::models::{Entity, EntityKind, Finding, ScanOptions};
use crate::modules::OsintModule;
use async_trait::async_trait;
use std::time::Duration;

pub struct DomainModule;

impl DomainModule {
    pub fn new() -> Self {
        Self
    }
}

const DOH_URL: &str = "https://dns.google/resolve";
const USER_AGENT: &str = "PledgeTarget/0.2.0";

async fn dns_lookup(
    client: &reqwest::Client,
    domain: &str,
    record_type: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!("{}?name={}&type={}", DOH_URL, domain, record_type);

    let resp = client.get(&url).send().await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let json: serde_json::Value = r.json().await.unwrap_or(serde_json::Value::Null);
            let answers: Vec<String> = json
                .get("Answer")
                .and_then(|a| a.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|ans| ans.get("data").and_then(|d| d.as_str()).map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();

            if answers.is_empty() {
                (false, None, Some(status_code), None)
            } else {
                (
                    true,
                    Some(serde_json::json!({
                        "records": answers,
                        "type": record_type,
                    })),
                    Some(status_code),
                    None,
                )
            }
        }
        Err(e) => (false, None, None, Some(e.to_string())),
    };

    Finding {
        module: "domain".to_string(),
        source: format!("DNS {}", record_type),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: None,
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

async fn subdomain_enum_crtsh(
    client: &reqwest::Client,
    domain: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!("https://crt.sh/?q=%25.{}&output=json", domain);

    let resp = client.get(&url).send().await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let text = r.text().await.unwrap_or_default();

            if text.trim().is_empty() || text.contains("[]") {
                return Finding {
                    module: "domain".to_string(),
                    source: "crt.sh Subdomains".to_string(),
                    entity: entity.value.clone(),
                    entity_kind: entity.kind,
                    found: false,
                    url: Some(url),
                    status_code: Some(status_code),
                    response_time_ms: Some(start.elapsed().as_millis() as u64),
                    data: None,
                    error: None,
                };
            }

            let json: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
            let subdomains: std::collections::BTreeSet<String> = json
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|entry| {
                            entry
                                .get("name_value")
                                .and_then(|n| n.as_str())
                                .map(|s| s.to_string())
                        })
                        .flat_map(|s| {
                            s.split('\n')
                                .filter(|d| !d.starts_with("*."))
                                .map(|d| d.trim().to_string())
                                .collect::<Vec<_>>()
                        })
                        .collect()
                })
                .unwrap_or_default();

            let count = subdomains.len();
            if count > 0 {
                (
                    true,
                    Some(serde_json::json!({
                        "subdomains": subdomains.iter().take(200).collect::<Vec<_>>(),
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
        module: "domain".to_string(),
        source: "crt.sh Subdomains".to_string(),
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

async fn whois_rdap(
    client: &reqwest::Client,
    domain: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let rdap_url = format!("https://rdap.org/domain/{}", domain);

    let resp = client.get(&rdap_url).send().await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            if status_code == 404 {
                return Finding {
                    module: "domain".to_string(),
                    source: "WHOIS (RDAP)".to_string(),
                    entity: entity.value.clone(),
                    entity_kind: entity.kind,
                    found: false,
                    url: Some(rdap_url),
                    status_code: Some(404),
                    response_time_ms: Some(start.elapsed().as_millis() as u64),
                    data: None,
                    error: None,
                };
            }

            let json: serde_json::Value = r.json().await.unwrap_or(serde_json::Value::Null);

            let registrar = json
                .get("entities")
                .and_then(|e| e.as_array())
                .and_then(|arr| {
                    arr.iter().find(|ent| {
                        ent.get("roles")
                            .and_then(|r| r.as_array())
                            .map(|roles| roles.iter().any(|r| r.as_str() == Some("registrar")))
                            .unwrap_or(false)
                    })
                })
                .and_then(|reg| reg.get("vcardArray"))
                .and_then(|va| va.as_array())
                .and_then(|arr| arr.get(1))
                .and_then(|items| items.as_array())
                .and_then(|items| {
                    items.iter().find_map(|item| {
                        item.as_array().and_then(|fields| {
                            if fields.first().and_then(|t| t.as_str()) == Some("fn") {
                                fields.get(3).and_then(|v| v.as_str()).map(|s| s.to_string())
                            } else {
                                None
                            }
                        })
                    })
                });

            let events: Vec<(String, String)> = json
                .get("events")
                .and_then(|e| e.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|ev| {
                            let action = ev.get("eventAction").and_then(|a| a.as_str()).unwrap_or("");
                            let date = ev.get("eventDate").and_then(|d| d.as_str()).unwrap_or("");
                            Some((action.to_string(), date.to_string()))
                        })
                        .collect()
                })
                .unwrap_or_default();

            let nameservers: Vec<String> = json
                .get("nameservers")
                .and_then(|ns| ns.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|ns| {
                            ns.get("ldhName")
                                .and_then(|n| n.as_str())
                                .map(|s| s.to_string())
                        })
                        .collect()
                })
                .unwrap_or_default();

            let status_list: Vec<String> = json
                .get("status")
                .and_then(|s| s.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|s| s.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();

            (
                true,
                Some(serde_json::json!({
                    "registrar": registrar,
                    "events": events,
                    "nameservers": nameservers,
                    "status": status_list,
                })),
                Some(status_code),
                None,
            )
        }
        Err(e) => (false, None, None, Some(e.to_string())),
    };

    Finding {
        module: "domain".to_string(),
        source: "WHOIS (RDAP)".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(rdap_url),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

async fn tech_fingerprint(
    client: &reqwest::Client,
    domain: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!("https://{}", domain);

    let resp = client.get(&url).send().await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let headers = r.headers().clone();
            let body = r.text().await.unwrap_or_default();

            let server = headers
                .get("server")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            let powered_by = headers
                .get("x-powered-by")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            let content_type = headers
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            let via = headers
                .get("via")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");

            let mut technologies = Vec::new();

            if !server.is_empty() {
                technologies.push(format!("Server: {}", server));
            }
            if !powered_by.is_empty() {
                technologies.push(format!("X-Powered-By: {}", powered_by));
            }
            if !via.is_empty() {
                technologies.push(format!("Via: {}", via));
            }

            if body.contains("wp-content") || body.contains("wp-includes") {
                technologies.push("WordPress".to_string());
            }
            if body.contains("cdn-cgi/challenge-platform") {
                technologies.push("Cloudflare".to_string());
            }
            if body.contains("cloudfront") || headers.get("x-amz-cf-id").is_some() {
                technologies.push("AWS CloudFront".to_string());
            }
            if body.contains("akamai") {
                technologies.push("Akamai".to_string());
            }
            if body.contains("Shopify") {
                technologies.push("Shopify".to_string());
            }
            if body.contains("jquery") {
                technologies.push("jQuery".to_string());
            }
            if body.contains("react") {
                technologies.push("React".to_string());
            }
            if body.contains("vue") {
                technologies.push("Vue.js".to_string());
            }
            if body.contains("angular") {
                technologies.push("Angular".to_string());
            }
            if body.contains("next.js") || body.contains("__next") {
                technologies.push("Next.js".to_string());
            }
            if body.contains("sentry") {
                technologies.push("Sentry".to_string());
            }
            if body.contains("google-analytics") || body.contains("googletagmanager") {
                technologies.push("Google Analytics".to_string());
            }

            (
                true,
                Some(serde_json::json!({
                    "technologies": technologies,
                    "server": server,
                    "xPoweredBy": powered_by,
                    "contentType": content_type,
                    "via": via,
                })),
                Some(status_code),
                None,
            )
        }
        Err(e) => (false, None, None, Some(e.to_string())),
    };

    Finding {
        module: "domain".to_string(),
        source: "Tech Fingerprint".to_string(),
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

async fn wayback_snapshots(
    client: &reqwest::Client,
    domain: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!(
        "https://web.archive.org/cdx/search/cdx?url={}/*&output=json&limit=50&collapse=urlkey",
        domain
    );

    let resp = client.get(&url).send().await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let json: serde_json::Value = r.json().await.unwrap_or(serde_json::Value::Null);

            let snapshots: Vec<serde_json::Value> = json
                .as_array()
                .map(|arr| {
                    if arr.len() <= 1 {
                        return vec![];
                    }
                    arr.iter().skip(1).take(50).cloned().collect()
                })
                .unwrap_or_default();

            let count = snapshots.len();
            if count > 0 {
                (
                    true,
                    Some(serde_json::json!({
                        "snapshots": snapshots,
                        "count": count,
                        "archiveUrl": format!("https://web.archive.org/web/*/{}", domain),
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
        module: "domain".to_string(),
        source: "Wayback Machine".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(format!("https://web.archive.org/web/*/{}", domain)),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

async fn github_recon(
    client: &reqwest::Client,
    domain: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!(
        "https://api.github.com/search/code?q={}&per_page=10",
        urlencoding::encode(&format!("\"{}\"", domain))
    );

    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github.v3+json")
        .send()
        .await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let json: serde_json::Value = r.json().await.unwrap_or(serde_json::Value::Null);

            let total_count = json
                .get("total_count")
                .and_then(|t| t.as_u64())
                .unwrap_or(0);

            let items: Vec<serde_json::Value> = json
                .get("items")
                .and_then(|i| i.as_array())
                .map(|arr| {
                    arr.iter()
                        .take(10)
                        .map(|item| {
                            serde_json::json!({
                                "repo": item.get("repository").and_then(|r| r.get("full_name")).and_then(|n| n.as_str()),
                                "path": item.get("path").and_then(|p| p.as_str()),
                                "htmlUrl": item.get("html_url").and_then(|u| u.as_str()),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            if total_count > 0 {
                (
                    true,
                    Some(serde_json::json!({
                        "totalCount": total_count,
                        "results": items,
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
        module: "domain".to_string(),
        source: "GitHub Recon".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(format!("https://github.com/search?q={}&type=code", urlencoding::encode(&format!("\"{}\"", domain)))),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

async fn ct_log_history(
    client: &reqwest::Client,
    domain: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!(
        "https://crt.sh/?q={}&output=json&exclude=expired",
        urlencoding::encode(domain)
    );

    let resp = client.get(&url).header("User-Agent", USER_AGENT).send().await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let text = r.text().await.unwrap_or_default();

            if text.trim().is_empty() {
                return Finding {
                    module: "domain".to_string(),
                    source: "Certificate Transparency".to_string(),
                    entity: entity.value.clone(),
                    entity_kind: entity.kind,
                    found: false,
                    url: Some(url),
                    status_code: Some(status_code),
                    response_time_ms: Some(start.elapsed().as_millis() as u64),
                    data: None,
                    error: None,
                };
            }

            let json: serde_json::Value =
                serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);

            let certs: Vec<serde_json::Value> = json
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .take(50)
                        .filter_map(|entry| {
                            let issuer = entry
                                .get("issuer_name")
                                .and_then(|i| i.as_str())
                                .unwrap_or("");
                            let not_before = entry
                                .get("not_before")
                                .and_then(|n| n.as_str())
                                .unwrap_or("");
                            let not_after = entry
                                .get("not_after")
                                .and_then(|n| n.as_str())
                                .unwrap_or("");
                            let common_name = entry
                                .get("common_name")
                                .and_then(|c| c.as_str())
                                .unwrap_or("");
                            let name_value = entry
                                .get("name_value")
                                .and_then(|n| n.as_str())
                                .unwrap_or("");

                            Some(serde_json::json!({
                                "issuer": issuer,
                                "commonName": common_name,
                                "nameValue": name_value,
                                "notBefore": not_before,
                                "notAfter": not_after,
                            }))
                        })
                        .collect()
                })
                .unwrap_or_default();

            let count = certs.len();
            if count > 0 {
                (
                    true,
                    Some(serde_json::json!({
                        "certificates": certs,
                        "count": count,
                        "searchUrl": format!("https://crt.sh/?q={}", domain),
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
        module: "domain".to_string(),
        source: "Certificate Transparency".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(format!("https://crt.sh/?q={}", domain)),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

async fn email_harvest(
    client: &reqwest::Client,
    domain: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let query = format!("site:{} intext:@", domain);
    let url = format!(
        "https://www.google.com/search?q={}&num=50",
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

            let email_re = regex::Regex::new(
                r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}",
            )
            .unwrap();

            let mut emails: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
            for mat in email_re.find_iter(&text) {
                let email = mat.as_str().to_lowercase();
                if email.ends_with(&format!("@{}", domain.to_lowercase()))
                    || email.contains(&format!(".{}.", domain.to_lowercase()))
                    || email.contains(&format!("@{}", domain.to_lowercase()))
                {
                    emails.insert(email);
                }
            }

            let email_list: Vec<String> = emails.into_iter().collect();
            let count = email_list.len();

            if count > 0 {
                (
                    true,
                    Some(serde_json::json!({
                        "emails": email_list,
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
        module: "domain".to_string(),
        source: "Email Harvesting".to_string(),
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

async fn cloud_storage_check(
    client: &reqwest::Client,
    domain: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let bucket_name = domain.split('.').next().unwrap_or(domain);
    let s3_url = format!("https://{}.s3.amazonaws.com/", bucket_name);
    let s3_url_alt = format!("https://s3.amazonaws.com/{}/", bucket_name);

    let resp = client.get(&s3_url).send().await;
    let resp_alt = client.get(&s3_url_alt).send().await;

    let (found, data, status, error, reported_url) = match (resp, resp_alt) {
        (Ok(r), _) if r.status().as_u16() == 200 => {
            let body = r.text().await.unwrap_or_default();
            let bucket_exists = body.contains("<ListBucketResult");
            (
                bucket_exists,
                Some(serde_json::json!({
                    "bucket": bucket_name,
                    "url": s3_url,
                    "exposed": bucket_exists,
                    "type": "AWS S3",
                })),
                Some(200),
                None,
                s3_url.clone(),
            )
        }
        (_, Ok(r)) if r.status().as_u16() == 200 => {
            let body = r.text().await.unwrap_or_default();
            let bucket_exists = body.contains("<ListBucketResult");
            (
                bucket_exists,
                Some(serde_json::json!({
                    "bucket": bucket_name,
                    "url": s3_url_alt,
                    "exposed": bucket_exists,
                    "type": "AWS S3",
                })),
                Some(200),
                None,
                s3_url_alt.clone(),
            )
        }
        (Ok(r), _) => (false, None, Some(r.status().as_u16()), None, s3_url.clone()),
        (_, Ok(r)) => (false, None, Some(r.status().as_u16()), None, s3_url_alt.clone()),
        (Err(e), _) => (false, None, None, Some(e.to_string()), s3_url.clone()),
    };

    Finding {
        module: "domain".to_string(),
        source: "Cloud Storage (S3)".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(reported_url),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

#[async_trait]
impl OsintModule for DomainModule {
    fn name(&self) -> &str {
        "domain"
    }

    fn description(&self) -> &str {
        "Domain reconnaissance — DNS records, subdomain enumeration (crt.sh), \
         WHOIS (RDAP), technology fingerprinting, Wayback Machine, GitHub recon, \
         certificate transparency logs, email harvesting, cloud storage discovery"
    }

    fn entity_kinds(&self) -> &[EntityKind] {
        &[EntityKind::Domain]
    }

    async fn investigate(
        &self,
        entity: &Entity,
        options: &ScanOptions,
    ) -> anyhow::Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let domain = entity.value.trim();

        let domain_re = regex::Regex::new(
            r"^([a-zA-Z0-9]([a-zA-Z0-9-]*[a-zA-Z0-9])?\.)+[a-zA-Z]{2,}$",
        ).unwrap();

        if !domain_re.is_match(domain) {
            findings.push(Finding {
                data: Some(serde_json::json!({
                    "error": "Invalid domain format",
                    "input": domain,
                })),
                ..Finding::new("domain", "validation", entity)
            });
            return Ok(findings);
        }

        findings.push(Finding {
            found: true,
            data: Some(serde_json::json!({
                "valid": true,
                "domain": domain,
            })),
            ..Finding::new("domain", "validation", entity)
        });

        let client = crate::net::proxy::build_client(
            options.proxy.as_deref(),
            Duration::from_secs(options.timeout),
            USER_AGENT,
        )?;

        let record_types = ["A", "AAAA", "MX", "TXT", "NS", "CNAME", "SOA"];

        for rt in record_types {
            let finding = dns_lookup(&client, domain, rt, entity).await;
            findings.push(finding);
        }

        let subdomains = subdomain_enum_crtsh(&client, domain, entity).await;
        findings.push(subdomains);

        let whois = whois_rdap(&client, domain, entity).await;
        findings.push(whois);

        let tech = tech_fingerprint(&client, domain, entity).await;
        findings.push(tech);

        let wayback = wayback_snapshots(&client, domain, entity).await;
        findings.push(wayback);

        let github = github_recon(&client, domain, entity).await;
        findings.push(github);

        let ct_logs = ct_log_history(&client, domain, entity).await;
        findings.push(ct_logs);

        let harvest = email_harvest(&client, domain, entity).await;
        findings.push(harvest);

        let cloud = cloud_storage_check(&client, domain, entity).await;
        findings.push(cloud);

        Ok(findings)
    }
}
