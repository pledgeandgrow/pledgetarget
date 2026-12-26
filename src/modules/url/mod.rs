use crate::models::{Entity, EntityKind, Finding, ScanOptions};
use crate::modules::OsintModule;
use async_trait::async_trait;
use std::time::Duration;

pub struct UrlModule;

impl UrlModule {
    pub fn new() -> Self {
        Self
    }
}

const USER_AGENT: &str = "PledgeTarget/0.2.0";

fn is_valid_url(input: &str) -> bool {
    input.starts_with("http://") || input.starts_with("https://")
}

fn normalize_url(input: &str) -> String {
    if input.starts_with("http://") || input.starts_with("https://") {
        input.to_string()
    } else {
        format!("https://{}", input)
    }
}

async fn wayback_snapshots(
    client: &reqwest::Client,
    url: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let api_url = format!(
        "https://web.archive.org/cdx/search/cdx?url={}&output=json&limit=100&collapse=timestamp:8",
        urlencoding::encode(url)
    );

    let resp = client
        .get(&api_url)
        .header("User-Agent", USER_AGENT)
        .send()
        .await;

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
                    let header = &arr[0];
                    arr.iter()
                        .skip(1)
                        .take(100)
                        .filter_map(|row| {
                            row.as_array().map(|fields| {
                                let mut obj = serde_json::Map::new();
                                for (i, val) in fields.iter().enumerate() {
                                    if let Some(key) = header.get(i).and_then(|k| k.as_str()) {
                                        obj.insert(key.to_string(), val.clone());
                                    }
                                }
                                if let Some(ts) = obj.get("timestamp").and_then(|t| t.as_str()) {
                                    let archive_url = format!(
                                        "https://web.archive.org/web/{}/{}",
                                        ts, url
                                    );
                                    obj.insert("archiveUrl".to_string(), serde_json::json!(archive_url));
                                }
                                serde_json::Value::Object(obj)
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            let count = snapshots.len();
            if count > 0 {
                let first_date = snapshots
                    .first()
                    .and_then(|s| s.get("timestamp"))
                    .and_then(|t| t.as_str())
                    .map(|ts| format!("{}-{}-{}", &ts[0..4], &ts[4..6], &ts[6..8]));
                let last_date = snapshots
                    .last()
                    .and_then(|s| s.get("timestamp"))
                    .and_then(|t| t.as_str())
                    .map(|ts| format!("{}-{}-{}", &ts[0..4], &ts[4..6], &ts[6..8]));

                (
                    true,
                    Some(serde_json::json!({
                        "snapshots": snapshots,
                        "count": count,
                        "firstSnapshot": first_date,
                        "lastSnapshot": last_date,
                        "calendarUrl": format!("https://web.archive.org/web/*/{}", url),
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
        module: "url".to_string(),
        source: "Wayback Machine".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(format!("https://web.archive.org/web/*/{}", url)),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

async fn wayback_latest(
    client: &reqwest::Client,
    url: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let api_url = format!("https://archive.org/wayback/available?url={}", urlencoding::encode(url));

    let resp = client
        .get(&api_url)
        .header("User-Agent", USER_AGENT)
        .send()
        .await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let json: serde_json::Value = r.json().await.unwrap_or(serde_json::Value::Null);

            let snapshot = json
                .get("archived_snapshots")
                .and_then(|s| s.get("closest"))
                .and_then(|c| c.get("available"))
                .and_then(|a| a.as_bool())
                .unwrap_or(false);

            if snapshot {
                let closest = json
                    .get("archived_snapshots")
                    .and_then(|s| s.get("closest"));

                if closest.is_none() {
                    return Finding {
                        module: "url".to_string(),
                        source: "Wayback Latest".to_string(),
                        entity: entity.value.clone(),
                        entity_kind: entity.kind,
                        found: false,
                        url: Some(api_url),
                        status_code: Some(status_code),
                        response_time_ms: Some(start.elapsed().as_millis() as u64),
                        data: None,
                        error: Some("Snapshot marked available but closest field missing".to_string()),
                    };
                }

                let closest = closest.unwrap();

                let archive_url = closest
                    .get("url")
                    .and_then(|u| u.as_str())
                    .unwrap_or("");
                let timestamp = closest
                    .get("timestamp")
                    .and_then(|t| t.as_str())
                    .unwrap_or("");
                let status_snap = closest
                    .get("status")
                    .and_then(|s| s.as_str())
                    .unwrap_or("");

                let formatted_date = if timestamp.len() >= 8 {
                    format!("{}-{}-{}", &timestamp[0..4], &timestamp[4..6], &timestamp[6..8])
                } else {
                    timestamp.to_string()
                };

                (
                    true,
                    Some(serde_json::json!({
                        "archiveUrl": archive_url,
                        "timestamp": timestamp,
                        "date": formatted_date,
                        "httpStatus": status_snap,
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
        module: "url".to_string(),
        source: "Wayback Latest".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(api_url),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

async fn url_content_fetch(
    client: &reqwest::Client,
    url: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();

    let resp = client
        .get(url)
        .header("User-Agent", USER_AGENT)
        .send()
        .await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let headers = r.headers().clone();
            let body = r.text().await.unwrap_or_default();

            let title = {
                let body_lower = body.to_lowercase();
                if let Some(start_idx) = body_lower.find("<title") {
                    if let Some(content_start) = body_lower[start_idx..].find('>') {
                        let cs = start_idx + content_start + 1;
                        if let Some(end) = body_lower[cs..].find("</title>") {
                            Some(body[cs..cs + end].trim().to_string())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            };

            let content_type = headers
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string();
            let server = headers
                .get("server")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string();
            let content_length = headers
                .get("content-length")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok());

            let body_size = body.len();
            let meta_description = {
                let body_lower = body.to_lowercase();
                if let Some(idx) = body_lower.find("name=\"description\"") {
                    let after = &body_lower[idx..];
                    if let Some(content_idx) = after.find("content=\"") {
                        let cs = idx + content_idx + 9;
                        let rest = &body[cs..];
                        if let Some(end) = rest.find('"') {
                            Some(rest[..end].to_string())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            };

            (
                true,
                Some(serde_json::json!({
                    "title": title,
                    "metaDescription": meta_description,
                    "contentType": content_type,
                    "server": server,
                    "contentLength": content_length,
                    "bodySize": body_size,
                    "httpStatus": status_code,
                })),
                Some(status_code),
                None,
            )
        }
        Err(e) => (false, None, None, Some(e.to_string())),
    };

    Finding {
        module: "url".to_string(),
        source: "Content Fetch".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(url.to_string()),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

async fn url_content_diff(
    client: &reqwest::Client,
    url: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let cdx_url = format!(
        "https://web.archive.org/cdx/search/cdx?url={}&output=json&limit=10&collapse=timestamp:8&filter=statuscode:200",
        urlencoding::encode(url)
    );

    let resp = client
        .get(&cdx_url)
        .header("User-Agent", USER_AGENT)
        .send()
        .await;

    let (found, data, status, error) = match resp {
        Ok(r) => {
            let status_code = r.status().as_u16();
            let json: serde_json::Value = r.json().await.unwrap_or(serde_json::Value::Null);

            let timestamps: Vec<String> = json
                .as_array()
                .map(|arr| {
                    if arr.len() <= 1 {
                        return vec![];
                    }
                    arr.iter()
                        .skip(1)
                        .filter_map(|row| {
                            row.as_array()
                                .and_then(|fields| {
                                    let header = &arr[0];
                                    let ts_idx = header
                                        .as_array()
                                        .and_then(|h| {
                                            h.iter().position(|k| k.as_str() == Some("timestamp"))
                                        })
                                        .unwrap_or(1);
                                    fields.get(ts_idx).and_then(|t| t.as_str()).map(|s| s.to_string())
                                })
                        })
                        .collect()
                })
                .unwrap_or_default();

            if timestamps.len() < 2 {
                return Finding {
                    module: "url".to_string(),
                    source: "Content Diff".to_string(),
                    entity: entity.value.clone(),
                    entity_kind: entity.kind,
                    found: false,
                    url: Some(cdx_url),
                    status_code: Some(status_code),
                    response_time_ms: Some(start.elapsed().as_millis() as u64),
                    data: None,
                    error: Some("Not enough snapshots to diff (need at least 2)".to_string()),
                };
            }

            let first_ts = &timestamps[0];
            let last_ts = &timestamps[timestamps.len() - 1];

            let first_archive_url = format!(
                "https://web.archive.org/web/{}/{}",
                first_ts, url
            );
            let last_archive_url = format!(
                "https://web.archive.org/web/{}/{}",
                last_ts, url
            );

            let first_resp = client
                .get(&first_archive_url)
                .header("User-Agent", USER_AGENT)
                .send()
                .await;
            let last_resp = client
                .get(&last_archive_url)
                .header("User-Agent", USER_AGENT)
                .send()
                .await;

            let (first_body, last_body) = match (first_resp, last_resp) {
                (Ok(r1), Ok(r2)) => {
                    let b1 = r1.text().await.unwrap_or_default();
                    let b2 = r2.text().await.unwrap_or_default();
                    (b1, b2)
                }
                _ => {
                    return Finding {
                        module: "url".to_string(),
                        source: "Content Diff".to_string(),
                        entity: entity.value.clone(),
                        entity_kind: entity.kind,
                        found: false,
                        url: Some(cdx_url),
                        status_code: Some(status_code),
                        response_time_ms: Some(start.elapsed().as_millis() as u64),
                        data: None,
                        error: Some("Failed to fetch archived content for diff".to_string()),
                    };
                }
            };

            let first_lines: Vec<&str> = first_body.lines().collect();
            let last_lines: Vec<&str> = last_body.lines().collect();

            let first_size = first_body.len();
            let last_size = last_body.len();
            let size_diff = last_size as i64 - first_size as i64;

            let first_line_count = first_lines.len();
            let last_line_count = last_lines.len();
            let line_diff = last_line_count as i64 - first_line_count as i64;

            let common_lines = first_lines
                .iter()
                .filter(|l| last_lines.contains(l))
                .count();

            let added_lines = last_line_count.saturating_sub(common_lines);
            let removed_lines = first_line_count.saturating_sub(common_lines);

            let first_title = extract_title(&first_body);
            let last_title = extract_title(&last_body);
            let title_changed = first_title != last_title;

            let first_date = if first_ts.len() >= 8 {
                format!("{}-{}-{}", &first_ts[0..4], &first_ts[4..6], &first_ts[6..8])
            } else {
                first_ts.clone()
            };
            let last_date = if last_ts.len() >= 8 {
                format!("{}-{}-{}", &last_ts[0..4], &last_ts[4..6], &last_ts[6..8])
            } else {
                last_ts.clone()
            };

            (
                true,
                Some(serde_json::json!({
                    "firstSnapshot": {
                        "timestamp": first_ts,
                        "date": first_date,
                        "url": first_archive_url,
                        "title": first_title,
                        "sizeBytes": first_size,
                        "lineCount": first_line_count,
                    },
                    "lastSnapshot": {
                        "timestamp": last_ts,
                        "date": last_date,
                        "url": last_archive_url,
                        "title": last_title,
                        "sizeBytes": last_size,
                        "lineCount": last_line_count,
                    },
                    "diff": {
                        "sizeDeltaBytes": size_diff,
                        "lineDelta": line_diff,
                        "commonLines": common_lines,
                        "addedLines": added_lines,
                        "removedLines": removed_lines,
                        "titleChanged": title_changed,
                    },
                })),
                Some(status_code),
                None,
            )
        }
        Err(e) => (false, None, None, Some(e.to_string())),
    };

    Finding {
        module: "url".to_string(),
        source: "Content Diff".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(cdx_url),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

fn extract_title(html: &str) -> Option<String> {
    let body_lower = html.to_lowercase();
    if let Some(start_idx) = body_lower.find("<title") {
        if let Some(content_start) = body_lower[start_idx..].find('>') {
            let cs = start_idx + content_start + 1;
            if let Some(end) = body_lower[cs..].find("</title>") {
                Some(html[cs..cs + end].trim().to_string())
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    }
}

#[async_trait]
impl OsintModule for UrlModule {
    fn name(&self) -> &str {
        "url"
    }

    fn description(&self) -> &str {
        "URL investigation — Wayback Machine archive snapshots, latest snapshot retrieval, \
         live content fetching with metadata extraction, content diff between snapshots"
    }

    fn entity_kinds(&self) -> &[EntityKind] {
        &[EntityKind::Url]
    }

    async fn investigate(
        &self,
        entity: &Entity,
        options: &ScanOptions,
    ) -> anyhow::Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let raw_url = entity.value.trim();

        if raw_url.is_empty() {
            findings.push(Finding {
                data: Some(serde_json::json!({
                    "error": "Empty URL",
                })),
                ..Finding::new("url", "validation", entity)
            });
            return Ok(findings);
        }

        let url = normalize_url(raw_url);

        findings.push(Finding {
            found: true,
            data: Some(serde_json::json!({
                "valid": is_valid_url(&url),
                "url": url,
            })),
            ..Finding::new("url", "validation", entity)
        });

        let client = crate::net::proxy::build_client(
            options.proxy.as_deref(),
            Duration::from_secs(options.timeout),
            USER_AGENT,
        )?;

        let snapshots = wayback_snapshots(&client, &url, entity).await;
        findings.push(snapshots);

        let latest = wayback_latest(&client, &url, entity).await;
        findings.push(latest);

        let content = url_content_fetch(&client, &url, entity).await;
        findings.push(content);

        let diff = url_content_diff(&client, &url, entity).await;
        findings.push(diff);

        Ok(findings)
    }
}
