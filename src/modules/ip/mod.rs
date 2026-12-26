use crate::models::{Entity, EntityKind, Finding, ScanOptions};
use crate::modules::OsintModule;
use async_trait::async_trait;
use std::time::Duration;

pub struct IpModule;

impl IpModule {
    pub fn new() -> Self {
        Self
    }
}

const DOH_URL: &str = "https://dns.google/resolve";
const USER_AGENT: &str = "PledgeTarget/0.2.0";

fn ip_regex() -> regex::Regex {
    regex::Regex::new(
        r"^(?:(?:25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)\.){3}(?:25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)$",
    ).unwrap()
}

fn ipv6_regex() -> regex::Regex {
    regex::Regex::new(r"^[0-9a-fA-F:]+$").unwrap()
}

async fn reverse_dns(
    client: &reqwest::Client,
    ip: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();

    let parts: Vec<&str> = ip.split('.').collect();
    let ptr_name = if parts.len() == 4 {
        format!("{}.{}.{}.{}.in-addr.arpa", parts[3], parts[2], parts[1], parts[0])
    } else {
        format!("{}.in-addr.arpa", ip)
    };

    let url = format!("{}?name={}&type=PTR", DOH_URL, ptr_name);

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
                        "ptrRecords": answers,
                    })),
                    Some(status_code),
                    None,
                )
            }
        }
        Err(e) => (false, None, None, Some(e.to_string())),
    };

    Finding {
        module: "ip".to_string(),
        source: "Reverse DNS".to_string(),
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

async fn ip_geolocation(
    client: &reqwest::Client,
    ip: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!("https://ipapi.co/{}/json/", ip);

    let resp = client.get(&url).header("User-Agent", USER_AGENT).send().await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let json: serde_json::Value = r.json().await.unwrap_or(serde_json::Value::Null);

            let has_error = json.get("error").is_some();
            if has_error {
                let reason = json.get("reason").and_then(|r| r.as_str()).unwrap_or("Unknown error");
                return Finding {
                    module: "ip".to_string(),
                    source: "Geolocation (ipapi.co)".to_string(),
                    entity: entity.value.clone(),
                    entity_kind: entity.kind,
                    found: false,
                    url: Some(url),
                    status_code: Some(status_code),
                    response_time_ms: Some(start.elapsed().as_millis() as u64),
                    data: None,
                    error: Some(reason.to_string()),
                };
            }

            let city = json.get("city").and_then(|c| c.as_str()).unwrap_or("");
            let region = json.get("region").and_then(|r| r.as_str()).unwrap_or("");
            let country = json.get("country_name").and_then(|c| c.as_str()).unwrap_or("");
            let country_code = json.get("country").and_then(|c| c.as_str()).unwrap_or("");
            let org = json.get("org").and_then(|o| o.as_str()).unwrap_or("");
            let asn = json.get("asn").and_then(|a| a.as_str()).unwrap_or("");
            let latitude = json.get("latitude").and_then(|l| l.as_f64());
            let longitude = json.get("longitude").and_then(|l| l.as_f64());
            let timezone = json.get("timezone").and_then(|t| t.as_str()).unwrap_or("");

            if city.is_empty() && country.is_empty() && org.is_empty() {
                (false, None, Some(status_code), None)
            } else {
                (
                    true,
                    Some(serde_json::json!({
                        "city": city,
                        "region": region,
                        "country": country,
                        "countryCode": country_code,
                        "organization": org,
                        "asn": asn,
                        "latitude": latitude,
                        "longitude": longitude,
                        "timezone": timezone,
                    })),
                    Some(status_code),
                    None,
                )
            }
        }
        Err(e) => (false, None, None, Some(e.to_string())),
    };

    Finding {
        module: "ip".to_string(),
        source: "Geolocation (ipapi.co)".to_string(),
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
impl OsintModule for IpModule {
    fn name(&self) -> &str {
        "ip"
    }

    fn description(&self) -> &str {
        "IP address intelligence — geolocation (ipapi.co), reverse DNS (PTR), \
         ASN/organization lookup"
    }

    fn entity_kinds(&self) -> &[EntityKind] {
        &[EntityKind::Ip]
    }

    async fn investigate(
        &self,
        entity: &Entity,
        options: &ScanOptions,
    ) -> anyhow::Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let ip = entity.value.trim();

        let is_ipv4 = ip_regex().is_match(ip);
        let is_ipv6 = ipv6_regex().is_match(ip) && ip.contains(':');

        if !is_ipv4 && !is_ipv6 {
            findings.push(Finding {
                data: Some(serde_json::json!({
                    "error": "Invalid IP address format",
                    "input": ip,
                })),
                ..Finding::new("ip", "validation", entity)
            });
            return Ok(findings);
        }

        findings.push(Finding {
            found: true,
            data: Some(serde_json::json!({
                "valid": true,
                "ip": ip,
                "version": if is_ipv4 { "IPv4" } else { "IPv6" },
            })),
            ..Finding::new("ip", "validation", entity)
        });

        let client = crate::net::proxy::build_client(
            options.proxy.as_deref(),
            Duration::from_secs(options.timeout),
            USER_AGENT,
        )?;

        if is_ipv4 {
            let rdns = reverse_dns(&client, ip, entity).await;
            findings.push(rdns);
        }

        let geo = ip_geolocation(&client, ip, entity).await;
        findings.push(geo);

        Ok(findings)
    }
}
