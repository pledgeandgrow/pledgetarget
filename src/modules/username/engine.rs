use crate::models::{ProfileData, ScanMode};
use crate::modules::username::models::{
    CheckConfig, PlatformConfig, ScanResult, ScrapeConfig,
};
use crate::net::proxy;
use crate::net::rate_limiter::RateLimiterManager;
use indicatif::{ProgressBar, ProgressStyle};
use regex::Regex;
use reqwest::{Client, Method};
use scraper::{Html, Selector};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_BODY_SIZE_BYTES: u64 = 10 * 1024 * 1024;

pub struct ScanEngine {
    client: Client,
    max_concurrent: usize,
    rate_limiter: Arc<RateLimiterManager>,
    auth_headers: HashMap<String, HashMap<String, String>>,
    use_reader: bool,
}

impl ScanEngine {
    pub fn new(
        proxy: Option<&str>,
        timeout_secs: u64,
        max_concurrent: usize,
    ) -> anyhow::Result<Self> {
        let client = proxy::build_client(
            proxy,
            Duration::from_secs(timeout_secs),
            "PledgeTarget/0.2.0 (OSINT Framework)",
        )?;
        Ok(Self {
            client,
            max_concurrent,
            rate_limiter: Arc::new(RateLimiterManager::new()),
            auth_headers: HashMap::new(),
            use_reader: false,
        })
    }

    pub fn with_auth_headers(mut self, auth: HashMap<String, HashMap<String, String>>) -> Self {
        self.auth_headers = auth;
        self
    }

    pub fn with_reader(mut self) -> Self {
        self.use_reader = true;
        self
    }

    pub async fn scan(
        &self,
        configs: &[PlatformConfig],
        username: &str,
        mode: ScanMode,
        verbose: bool,
    ) -> anyhow::Result<Vec<ScanResult>> {
        let progress = ProgressBar::new(configs.len() as u64);
        progress.set_style(
            ProgressStyle::with_template(
                "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} {msg}",
            )
            .unwrap(),
        );
        progress.set_message("Scanning platforms...");

        let mut set = tokio::task::JoinSet::new();
        let semaphore = Arc::new(tokio::sync::Semaphore::new(self.max_concurrent));

        for config in configs {
            let permit = semaphore.clone().acquire_owned().await?;
            let client = self.client.clone();
            let config = config.clone();
            let username = username.to_string();
            let progress = progress.clone();
            let mode = mode;
            let rate_limiter = self.rate_limiter.clone();
            let auth_headers = self.auth_headers.clone();
            let use_reader = self.use_reader;

            set.spawn(async move {
                let _permit = permit;
                let result = scan_platform(&client, &config, &username, mode, &rate_limiter, &auth_headers, use_reader).await;
                progress.inc(1);
                result
            });
        }

        let mut results = Vec::new();
        while let Some(res) = set.join_next().await {
            match res {
                Ok(result) => results.push(result),
                Err(e) => {
                    if verbose {
                        eprintln!("Task error: {}", e);
                    }
                }
            }
        }

        progress.finish_with_message("Scan complete");
        results.sort_by(|a, b| a.platform.cmp(&b.platform));
        Ok(results)
    }
}

async fn scan_platform(
    client: &Client,
    config: &PlatformConfig,
    username: &str,
    mode: ScanMode,
    rate_limiter: &RateLimiterManager,
    auth_headers: &HashMap<String, HashMap<String, String>>,
    use_reader: bool,
) -> ScanResult {
    let username_encoded = urlencoding::encode(username);
    let original_url = config
        .platform
        .url
        .replace("{username}", &username_encoded);

    let use_jina = use_reader && config.platform.requires_auth;
    if config.platform.requires_auth && !use_reader {
        return ScanResult {
            platform: config.platform.name.clone(),
            username: username.to_string(),
            url: original_url,
            found: false,
            status_code: None,
            response_time_ms: None,
            profile_data: None,
            error: Some("Requires authentication (not configured)".to_string()),
        };
    }

    let url = if use_jina {
        format!("https://r.jina.ai/{}", original_url)
    } else {
        original_url.clone()
    };

    let max_retries = config.platform.max_retries;
    let max_body_size = config
        .platform
        .max_body_size_mb
        .saturating_mul(1024 * 1024)
        .min(MAX_BODY_SIZE_BYTES);

    let method = match config.platform.method.to_uppercase().as_str() {
        "POST" => Method::POST,
        "PUT" => Method::PUT,
        "DELETE" => Method::DELETE,
        _ => Method::GET,
    };

    #[allow(unused_assignments)]
    let mut last_error: Option<String> = None;
    let mut attempt = 0;

    loop {
        rate_limiter
            .acquire(&config.platform.name, config.platform.rate_limit)
            .await;

        let start = Instant::now();

        let mut req = client.request(method.clone(), &url);
        if let Some(headers) = &config.platform.headers {
            for (key, value) in headers {
                req = req.header(key, value);
            }
        }
        if use_jina {
            req = req.header("x-timeout", "30");
            req = req.header("x-return-format", "text");
        }
        if let Some(auth) = auth_headers.get(&config.platform.name) {
            for (key, value) in auth {
                req = req.header(key, value);
            }
        }

        let response = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                last_error = Some(e.to_string());
                attempt += 1;
                if attempt <= max_retries {
                    let backoff = Duration::from_millis(500 * 2u64.pow(attempt - 1));
                    tokio::time::sleep(backoff).await;
                    continue;
                }
                return ScanResult {
                    platform: config.platform.name.clone(),
                    username: username.to_string(),
                    url: original_url.clone(),
                    found: false,
                    status_code: None,
                    response_time_ms: Some(start.elapsed().as_millis() as u64),
                    profile_data: None,
                    error: last_error,
                };
            }
        };

        let status_code = response.status().as_u16();

        if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            last_error = Some("Rate limited (429)".to_string());
            attempt += 1;
            if attempt <= max_retries {
                let backoff = Duration::from_millis(1000 * 2u64.pow(attempt - 1));
                tokio::time::sleep(backoff).await;
                continue;
            }
            return ScanResult {
                platform: config.platform.name.clone(),
                username: username.to_string(),
                url: original_url.clone(),
                found: false,
                status_code: Some(status_code),
                response_time_ms: Some(start.elapsed().as_millis() as u64),
                profile_data: None,
                error: last_error,
            };
        }

        let final_url = response.url().to_string();

        let content_length = response
            .content_length()
            .unwrap_or(0);
        if content_length > max_body_size {
            return ScanResult {
                platform: config.platform.name.clone(),
                username: username.to_string(),
                url: original_url.clone(),
                found: false,
                status_code: Some(status_code),
                response_time_ms: Some(start.elapsed().as_millis() as u64),
                profile_data: None,
                error: Some(format!(
                    "Response too large: {} bytes (max {})",
                    content_length, max_body_size
                )),
            };
        }

        let body = match response.bytes().await {
            Ok(b) => {
                if b.len() as u64 > max_body_size {
                    return ScanResult {
                        platform: config.platform.name.clone(),
                        username: username.to_string(),
                        url: original_url.clone(),
                        found: false,
                        status_code: Some(status_code),
                        response_time_ms: Some(start.elapsed().as_millis() as u64),
                        profile_data: None,
                        error: Some(format!(
                            "Response body too large: {} bytes (max {})",
                            b.len(),
                            max_body_size
                        )),
                    };
                }
                String::from_utf8_lossy(&b).to_string()
            }
            Err(e) => {
                last_error = Some(e.to_string());
                attempt += 1;
                if attempt <= max_retries {
                    let backoff = Duration::from_millis(500 * 2u64.pow(attempt - 1));
                    tokio::time::sleep(backoff).await;
                    continue;
                }
                return ScanResult {
                    platform: config.platform.name.clone(),
                    username: username.to_string(),
                    url: original_url.clone(),
                    found: false,
                    status_code: Some(status_code),
                    response_time_ms: Some(start.elapsed().as_millis() as u64),
                    profile_data: None,
                    error: last_error,
                };
            }
        };

        let response_time_ms = start.elapsed().as_millis() as u64;

        if use_jina && body.contains("Warning: Target URL returned error") {
            last_error = Some("Jina: target URL error".to_string());
            attempt += 1;
            if attempt <= max_retries {
                let backoff = Duration::from_millis(2000 * 2u64.pow(attempt - 1));
                tokio::time::sleep(backoff).await;
                continue;
            }
            return ScanResult {
                platform: config.platform.name.clone(),
                username: username.to_string(),
                url: original_url.clone(),
                found: false,
                status_code: Some(status_code),
                response_time_ms: Some(response_time_ms),
                profile_data: None,
                error: last_error,
            };
        }

        let found = if use_jina {
            if body.trim().is_empty() {
                false
            } else {
                check_existence(&config.check, status_code, &body, &final_url)
            }
        } else {
            check_existence(&config.check, status_code, &body, &final_url)
        };

        let profile_data = if found && mode == ScanMode::Full {
            if let Some(scrape_config) = &config.scrape {
                scrape_profile(&body, scrape_config)
            } else {
                None
            }
        } else {
            None
        };

        return ScanResult {
            platform: config.platform.name.clone(),
            username: username.to_string(),
            url: original_url,
            found,
            status_code: Some(status_code),
            response_time_ms: Some(response_time_ms),
            profile_data,
            error: None,
        };
    }
}

pub fn check_existence(check: &CheckConfig, status_code: u16, body: &str, final_url: &str) -> bool {
    match check {
        CheckConfig::StatusCode { expect } => status_code == *expect,
        CheckConfig::Regex { pattern, negate } => match Regex::new(pattern) {
            Ok(re) => {
                let matches = re.is_match(body);
                if *negate {
                    !matches
                } else {
                    matches
                }
            }
            Err(_) => false,
        },
        CheckConfig::Redirect { contains, negate } => {
            let matches = final_url.contains(contains);
            if *negate {
                !matches
            } else {
                matches
            }
        }
        CheckConfig::All { checks } => checks
            .iter()
            .all(|c| check_existence(c, status_code, body, final_url)),
        CheckConfig::Any { checks } => checks
            .iter()
            .any(|c| check_existence(c, status_code, body, final_url)),
    }
}

fn scrape_profile(html: &str, config: &ScrapeConfig) -> Option<ProfileData> {
    let document = Html::parse_document(html);
    let mut profile = ProfileData::default();

    if let Some(selector_str) = &config.name_selector {
        if let Ok(selector) = Selector::parse(selector_str) {
            if let Some(element) = document.select(&selector).next() {
                let text: String = element.text().collect::<Vec<_>>().join("").trim().to_string();
                if !text.is_empty() {
                    profile.name = Some(text);
                }
            }
        }
    }

    if let Some(selector_str) = &config.bio_selector {
        if let Ok(selector) = Selector::parse(selector_str) {
            if let Some(element) = document.select(&selector).next() {
                let text: String = element.text().collect::<Vec<_>>().join("").trim().to_string();
                if !text.is_empty() {
                    profile.bio = Some(text);
                }
            }
        }
    }

    if let Some(selector_str) = &config.avatar_selector {
        if let Ok(selector) = Selector::parse(selector_str) {
            if let Some(element) = document.select(&selector).next() {
                if let Some(src) = element.value().attr("src") {
                    profile.avatar_url = Some(src.to_string());
                }
            }
        }
    }

    if let Some(extra) = &config.extra_selectors {
        let mut extra_data = std::collections::HashMap::new();
        for (key, selector_str) in extra {
            if let Ok(selector) = Selector::parse(selector_str) {
                if let Some(element) = document.select(&selector).next() {
                    let text: String =
                        element.text().collect::<Vec<_>>().join("").trim().to_string();
                    if !text.is_empty() {
                        extra_data.insert(key.clone(), text);
                    }
                }
            }
        }
        if !extra_data.is_empty() {
            profile.extra = Some(extra_data);
        }
    }

    if profile.name.is_some()
        || profile.bio.is_some()
        || profile.avatar_url.is_some()
        || profile.extra.is_some()
    {
        Some(profile)
    } else {
        None
    }
}
