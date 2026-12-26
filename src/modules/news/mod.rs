use crate::models::{Entity, EntityKind, Finding, ScanOptions};
use crate::modules::OsintModule;
use async_trait::async_trait;
use std::time::Duration;

pub struct NewsModule;

impl NewsModule {
    pub fn new() -> Self {
        Self
    }
}

const USER_AGENT: &str = "PledgeTarget/0.2.0";

async fn google_news_search(
    client: &reqwest::Client,
    query: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!(
        "https://news.google.com/rss/search?q={}&hl=en-US&gl=US&ceid=US:en",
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
            let text = r.text().await.unwrap_or_default();

            let articles = parse_rss_items(&text);
            let count = articles.len();

            if count > 0 {
                (
                    true,
                    Some(serde_json::json!({
                        "articles": articles,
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
        module: "news".to_string(),
        source: "Google News".to_string(),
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

fn parse_rss_items(xml: &str) -> Vec<serde_json::Value> {
    let mut items = Vec::new();
    let mut remaining = xml;

    while let Some(item_start) = remaining.find("<item>") {
        let item_end = remaining[item_start..].find("</item>").map(|p| item_start + p);
        if let Some(end) = item_end {
            let item_xml = &remaining[item_start + 6..end];

            let title = extract_xml_tag(item_xml, "title").unwrap_or_default();
            let link = extract_xml_tag(item_xml, "link").unwrap_or_default();
            let pub_date = extract_xml_tag(item_xml, "pubDate").unwrap_or_default();
            let source = extract_xml_tag(item_xml, "source").unwrap_or_default();
            let description = extract_xml_tag(item_xml, "description").unwrap_or_default();

            items.push(serde_json::json!({
                "title": title,
                "link": link,
                "pubDate": pub_date,
                "source": source,
                "description": description,
            }));

            remaining = &remaining[end + 7..];
        } else {
            break;
        }

        if items.len() >= 20 {
            break;
        }
    }

    items
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{}", tag);
    let close = format!("</{}>", tag);
    let start = xml.find(&open)?;
    let content_start = xml[start..].find('>')? + start + 1;
    let end = xml[content_start..].find(&close)? + content_start;
    let content = &xml[content_start..end];

    let decoded = content
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("<![CDATA[", "")
        .replace("]]>", "");

    Some(decoded.trim().to_string())
}

async fn gdelt_search(
    client: &reqwest::Client,
    query: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!(
        "https://api.gdeltproject.org/api/v2/doc/doc?query={}&mode=ArtList&maxrecords=10&format=json&sort=datedesc",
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

            let articles: Vec<serde_json::Value> = json
                .get("articles")
                .and_then(|a| a.as_array())
                .map(|arr| {
                    arr.iter()
                        .take(10)
                        .map(|article| {
                            serde_json::json!({
                                "title": article.get("title").and_then(|t| t.as_str()),
                                "url": article.get("url").and_then(|u| u.as_str()),
                                "urlMobile": article.get("url_mobile").and_then(|u| u.as_str()),
                                "sourceCountry": article.get("sourcecountry").and_then(|c| c.as_str()),
                                "language": article.get("language").and_then(|l| l.as_str()),
                                "domain": article.get("domain").and_then(|d| d.as_str()),
                                "seendate": article.get("seendate").and_then(|d| d.as_str()),
                                "socialImage": article.get("socialimage").and_then(|s| s.as_str()),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            let count = articles.len();
            if count > 0 {
                (
                    true,
                    Some(serde_json::json!({
                        "articles": articles,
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
        module: "news".to_string(),
        source: "GDELT".to_string(),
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
impl OsintModule for NewsModule {
    fn name(&self) -> &str {
        "news"
    }

    fn description(&self) -> &str {
        "News & media mentions — Google News RSS search, GDELT global news event database, \
         press releases and media coverage for people, companies, and domains"
    }

    fn entity_kinds(&self) -> &[EntityKind] {
        &[EntityKind::Person, EntityKind::Company, EntityKind::Domain]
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
                ..Finding::new("news", "validation", entity)
            });
            return Ok(findings);
        }

        let client = crate::net::proxy::build_client(
            options.proxy.as_deref(),
            Duration::from_secs(options.timeout),
            USER_AGENT,
        )?;

        let gnews = google_news_search(&client, query, entity).await;
        findings.push(gnews);

        let gdelt = gdelt_search(&client, query, entity).await;
        findings.push(gdelt);

        Ok(findings)
    }
}
