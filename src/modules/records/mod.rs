use crate::models::{Entity, EntityKind, Finding, ScanOptions};
use crate::modules::OsintModule;
use async_trait::async_trait;
use std::time::Duration;

pub struct RecordsModule;

impl RecordsModule {
    pub fn new() -> Self {
        Self
    }
}

const USER_AGENT: &str = "PledgeTarget/0.2.0";

async fn sec_edgar_search(
    client: &reqwest::Client,
    query: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!(
        "https://efts.sec.gov/LATEST/search-index?q={}&dateRange=custom&startdt=2020-01-01&enddt=2025-12-31&forms=10-K,10-Q,8-K,DEF-14A,20-F,S-1",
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

            let total_hits = json
                .get("hits")
                .and_then(|h| h.get("total"))
                .and_then(|t| t.get("value"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0);

            let filings: Vec<serde_json::Value> = json
                .get("hits")
                .and_then(|h| h.get("hits"))
                .and_then(|h| h.as_array())
                .map(|arr| {
                    arr.iter()
                        .take(10)
                        .filter_map(|hit| {
                            let src = hit.get("_source")?;
                            let form = src.get("form").and_then(|f| f.as_str()).unwrap_or("");
                            let filing_date = src.get("file_date").and_then(|d| d.as_str()).unwrap_or("");
                            let company = src.get("entity_name").and_then(|c| c.as_str()).unwrap_or("");
                            let cik = src.get("cik").and_then(|c| c.as_str()).unwrap_or("");
                            let accession = src.get("accession_no").and_then(|a| a.as_str()).unwrap_or("");

                            let doc_url = if !cik.is_empty() && !accession.is_empty() {
                                let acc_nodash = accession.replace('-', "");
                                format!("https://www.sec.gov/Archives/edgar/data/{}/{}/", cik, acc_nodash)
                            } else {
                                String::new()
                            };

                            Some(serde_json::json!({
                                "form": form,
                                "company": company,
                                "cik": cik,
                                "filingDate": filing_date,
                                "accessionNumber": accession,
                                "filingUrl": doc_url,
                            }))
                        })
                        .collect()
                })
                .unwrap_or_default();

            if total_hits > 0 {
                (
                    true,
                    Some(serde_json::json!({
                        "totalHits": total_hits,
                        "filings": filings,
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
        module: "records".to_string(),
        source: "SEC EDGAR".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: Some(format!(
            "https://www.sec.gov/cgi-bin/srqsb?text={}",
            urlencoding::encode(query)
        )),
        status_code: status,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data,
        error,
    }
}

async fn opencorporates_officers(
    client: &reqwest::Client,
    query: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let url = format!(
        "https://api.opencorporates.com/v0.4/officers/search?q={}",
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
                .and_then(|r| r.get("officers"))
                .and_then(|o| o.as_array())
                .map(|arr| {
                    arr.iter()
                        .take(10)
                        .filter_map(|o| {
                            let officer = o.get("officer")?;
                            Some(serde_json::json!({
                                "name": officer.get("name").and_then(|n| n.as_str()),
                                "position": officer.get("position").and_then(|p| p.as_str()),
                                "startDate": officer.get("start_date").and_then(|d| d.as_str()),
                                "endDate": officer.get("end_date").and_then(|d| d.as_str()),
                                "companyName": officer.get("company").and_then(|c| c.get("name")).and_then(|n| n.as_str()),
                                "jurisdiction": officer.get("company").and_then(|c| c.get("jurisdiction_code")).and_then(|j| j.as_str()),
                                "companyNumber": officer.get("company").and_then(|c| c.get("company_number")).and_then(|n| n.as_str()),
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
                        "officers": results,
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
        module: "records".to_string(),
        source: "OpenCorporates Officers".to_string(),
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
impl OsintModule for RecordsModule {
    fn name(&self) -> &str {
        "records"
    }

    fn description(&self) -> &str {
        "Public records lookup — SEC EDGAR filings, OpenCorporates officer/company records, \
         business registrations and corporate filings"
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
                ..Finding::new("records", "validation", entity)
            });
            return Ok(findings);
        }

        let client = crate::net::proxy::build_client(
            options.proxy.as_deref(),
            Duration::from_secs(options.timeout),
            USER_AGENT,
        )?;

        let edgar = sec_edgar_search(&client, query, entity).await;
        findings.push(edgar);

        let officers = opencorporates_officers(&client, query, entity).await;
        findings.push(officers);

        Ok(findings)
    }
}
