use crate::models::{Entity, EntityKind, Finding, ScanOptions};
use crate::modules::OsintModule;
use async_trait::async_trait;
use std::time::Duration;

pub struct PhoneModule;

impl PhoneModule {
    pub fn new() -> Self {
        Self
    }
}

const USER_AGENT: &str = "PledgeTarget/0.2.0";

struct PhonePlatformCheck {
    name: &'static str,
    url: &'static str,
    found_status: u16,
}

const PHONE_PLATFORMS: &[PhonePlatformCheck] = &[
    PhonePlatformCheck {
        name: "Telegram",
        url: "https://t.me/",
        found_status: 200,
    },
    PhonePlatformCheck {
        name: "Truecaller (search)",
        url: "https://www.truecaller.com/search/",
        found_status: 200,
    },
];

async fn phone_social_check(
    client: &reqwest::Client,
    phone: &str,
    entity: &Entity,
) -> Finding {
    let start = std::time::Instant::now();
    let normalized = normalize_phone(phone);
    let digits: String = normalized.chars().filter(|c| c.is_ascii_digit()).collect();

    let mut found_platforms: Vec<serde_json::Value> = Vec::new();

    for platform in PHONE_PLATFORMS {
        let profile_url = format!("{}{}", platform.url, digits);
        let resp = client
            .get(&profile_url)
            .header("User-Agent", USER_AGENT)
            .send()
            .await;

        match resp {
            Ok(r) => {
                let status_code = r.status().as_u16();
                let final_url = r.url().to_string();
                let body = r.text().await.unwrap_or_default();

                if status_code == platform.found_status {
                    let has_profile = !body.contains("not found")
                        && !body.contains("404")
                        && !body.contains("doesn't exist")
                        && !body.contains("Page Not Found");

                    if has_profile {
                        found_platforms.push(serde_json::json!({
                            "platform": platform.name,
                            "url": profile_url,
                            "finalUrl": final_url,
                        }));
                    }
                }
            }
            Err(_) => {}
        }
    }

    let found = !found_platforms.is_empty();

    Finding {
        module: "phone".to_string(),
        source: "Social Account Discovery".to_string(),
        entity: entity.value.clone(),
        entity_kind: entity.kind,
        found,
        url: None,
        status_code: None,
        response_time_ms: Some(start.elapsed().as_millis() as u64),
        data: Some(serde_json::json!({
            "platforms": found_platforms,
            "normalized": normalized,
        })),
        error: None,
    }
}

fn normalize_phone(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect()
}

fn validate_e164(phone: &str) -> bool {
    let normalized = normalize_phone(phone);
    if !normalized.starts_with('+') {
        return false;
    }
    let digits: String = normalized.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.len() >= 8 && digits.len() <= 15
}

fn detect_country_code(phone: &str) -> Option<(&'static str, &'static str)> {
    let normalized = normalize_phone(phone);
    let digits: String = if normalized.starts_with('+') {
        normalized[1..].to_string()
    } else {
        normalized
    };

    let prefixes: &[(&str, &str, &str)] = &[
        ("1", "US/CA", "United States/Canada"),
        ("44", "GB", "United Kingdom"),
        ("33", "FR", "France"),
        ("49", "DE", "Germany"),
        ("39", "IT", "Italy"),
        ("34", "ES", "Spain"),
        ("31", "NL", "Netherlands"),
        ("32", "BE", "Belgium"),
        ("41", "CH", "Switzerland"),
        ("43", "AT", "Austria"),
        ("46", "SE", "Sweden"),
        ("47", "NO", "Norway"),
        ("45", "DK", "Denmark"),
        ("358", "FI", "Finland"),
        ("48", "PL", "Poland"),
        ("351", "PT", "Portugal"),
        ("30", "GR", "Greece"),
        ("353", "IE", "Ireland"),
        ("354", "IS", "Iceland"),
        ("420", "CZ", "Czech Republic"),
        ("421", "SK", "Slovakia"),
        ("36", "HU", "Hungary"),
        ("40", "RO", "Romania"),
        ("359", "BG", "Bulgaria"),
        ("385", "HR", "Croatia"),
        ("386", "SI", "Slovenia"),
        ("370", "LT", "Lithuania"),
        ("372", "EE", "Estonia"),
        ("371", "LV", "Latvia"),
        ("7", "RU/KZ", "Russia/Kazakhstan"),
        ("86", "CN", "China"),
        ("81", "JP", "Japan"),
        ("82", "KR", "South Korea"),
        ("91", "IN", "India"),
        ("92", "PK", "Pakistan"),
        ("880", "BD", "Bangladesh"),
        ("94", "LK", "Sri Lanka"),
        ("62", "ID", "Indonesia"),
        ("60", "MY", "Malaysia"),
        ("65", "SG", "Singapore"),
        ("66", "TH", "Thailand"),
        ("84", "VN", "Vietnam"),
        ("63", "PH", "Philippines"),
        ("61", "AU", "Australia"),
        ("64", "NZ", "New Zealand"),
        ("27", "ZA", "South Africa"),
        ("234", "NG", "Nigeria"),
        ("20", "EG", "Egypt"),
        ("212", "MA", "Morocco"),
        ("254", "KE", "Kenya"),
        ("233", "GH", "Ghana"),
        ("55", "BR", "Brazil"),
        ("54", "AR", "Argentina"),
        ("56", "CL", "Chile"),
        ("57", "CO", "Colombia"),
        ("52", "MX", "Mexico"),
        ("51", "PE", "Peru"),
        ("58", "VE", "Venezuela"),
        ("598", "UY", "Uruguay"),
        ("595", "PY", "Paraguay"),
        ("591", "BO", "Bolivia"),
        ("593", "EC", "Ecuador"),
        ("90", "TR", "Turkey"),
        ("972", "IL", "Israel"),
        ("971", "AE", "United Arab Emirates"),
        ("966", "SA", "Saudi Arabia"),
        ("964", "IQ", "Iraq"),
        ("98", "IR", "Iran"),
        ("961", "LB", "Lebanon"),
        ("962", "JO", "Jordan"),
        ("960", "MV", "Maldives"),
        ("856", "LA", "Laos"),
        ("855", "KH", "Cambodia"),
        ("679", "FJ", "Fiji"),
        ("675", "PG", "Papua New Guinea"),
        ("503", "SV", "El Salvador"),
        ("506", "CR", "Costa Rica"),
        ("507", "PA", "Panama"),
        ("509", "HT", "Haiti"),
        ("590", "GP", "Guadeloupe"),
        ("594", "GF", "French Guiana"),
        ("262", "RE", "Reunion"),
        ("689", "PF", "French Polynesia"),
    ];

    for (code, iso, name) in prefixes {
        if digits.starts_with(code) {
            return Some((iso, name));
        }
    }

    None
}

#[async_trait]
impl OsintModule for PhoneModule {
    fn name(&self) -> &str {
        "phone"
    }

    fn description(&self) -> &str {
        "Phone number investigation — E.164 validation, country/region detection, \
         social account discovery"
    }

    fn entity_kinds(&self) -> &[EntityKind] {
        &[EntityKind::Phone]
    }

    async fn investigate(
        &self,
        entity: &Entity,
        options: &ScanOptions,
    ) -> anyhow::Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let phone = &entity.value;
        let normalized = normalize_phone(phone);

        if normalized.is_empty() {
            findings.push(Finding {
                data: Some(serde_json::json!({
                    "error": "Empty phone number",
                    "input": phone,
                })),
                ..Finding::new("phone", "validation", entity)
            });
            return Ok(findings);
        }

        let is_valid = validate_e164(phone);
        let country = detect_country_code(phone);

        let mut data = serde_json::json!({
            "input": phone,
            "normalized": normalized,
            "validE164": is_valid,
            "digits": normalized.chars().filter(|c| c.is_ascii_digit()).collect::<String>(),
        });

        if let Some((iso, name)) = country {
            data["countryIso"] = serde_json::json!(iso);
            data["countryName"] = serde_json::json!(name);
        }

        if is_valid {
            findings.push(Finding {
                found: true,
                data: Some(data),
                ..Finding::new("phone", "validation", entity)
            });

            let client = crate::net::proxy::build_client(
                options.proxy.as_deref(),
                Duration::from_secs(options.timeout),
                USER_AGENT,
            )?;

            let social = phone_social_check(&client, phone, entity).await;
            findings.push(social);
        } else {
            let mut error_data = data.clone();
            error_data["error"] = serde_json::json!("Invalid E.164 format — must start with + and contain 8-15 digits");
            findings.push(Finding {
                data: Some(error_data),
                ..Finding::new("phone", "validation", entity)
            });
        }

        Ok(findings)
    }
}
