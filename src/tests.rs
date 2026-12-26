#[cfg(test)]
mod tests {
    use crate::models::{Entity, EntityKind, Finding, OutputFormat, ProfileData};

    #[test]
    fn test_entity_kind_display() {
        assert_eq!(EntityKind::Username.to_string(), "username");
        assert_eq!(EntityKind::Email.to_string(), "email");
        assert_eq!(EntityKind::Domain.to_string(), "domain");
        assert_eq!(EntityKind::Phone.to_string(), "phone");
        assert_eq!(EntityKind::Ip.to_string(), "ip");
        assert_eq!(EntityKind::Url.to_string(), "url");
        assert_eq!(EntityKind::Breach.to_string(), "breach");
        assert_eq!(EntityKind::Person.to_string(), "person");
        assert_eq!(EntityKind::Company.to_string(), "company");
    }

    #[test]
    fn test_entity_kind_from_str() {
        assert_eq!("username".parse::<EntityKind>().unwrap(), EntityKind::Username);
        assert_eq!("email".parse::<EntityKind>().unwrap(), EntityKind::Email);
        assert_eq!("domain".parse::<EntityKind>().unwrap(), EntityKind::Domain);
        assert_eq!("phone".parse::<EntityKind>().unwrap(), EntityKind::Phone);
        assert_eq!("ip".parse::<EntityKind>().unwrap(), EntityKind::Ip);
        assert_eq!("url".parse::<EntityKind>().unwrap(), EntityKind::Url);
        assert_eq!("breach".parse::<EntityKind>().unwrap(), EntityKind::Breach);
        assert_eq!("person".parse::<EntityKind>().unwrap(), EntityKind::Person);
        assert_eq!("company".parse::<EntityKind>().unwrap(), EntityKind::Company);
        assert!("invalid".parse::<EntityKind>().is_err());
    }

    #[test]
    fn test_entity_constructors() {
        let u = Entity::username("johndoe");
        assert_eq!(u.kind, EntityKind::Username);
        assert_eq!(u.value, "johndoe");

        let e = Entity::email("test@example.com");
        assert_eq!(e.kind, EntityKind::Email);
        assert_eq!(e.value, "test@example.com");

        let d = Entity::domain("example.com");
        assert_eq!(d.kind, EntityKind::Domain);
        assert_eq!(d.value, "example.com");
    }

    #[test]
    fn test_finding_new() {
        let entity = Entity::username("testuser");
        let finding = Finding::new("username", "GitHub", &entity);
        assert_eq!(finding.module, "username");
        assert_eq!(finding.source, "GitHub");
        assert_eq!(finding.entity, "testuser");
        assert_eq!(finding.entity_kind, EntityKind::Username);
        assert!(!finding.found);
        assert!(finding.url.is_none());
        assert!(finding.error.is_none());
    }

    #[test]
    fn test_finding_json_serialization() {
        let _entity = Entity::username("testuser");
        let finding = Finding {
            module: "username".to_string(),
            source: "GitHub".to_string(),
            entity: "testuser".to_string(),
            entity_kind: EntityKind::Username,
            found: true,
            url: Some("https://github.com/testuser".to_string()),
            status_code: Some(200),
            response_time_ms: Some(150),
            data: Some(serde_json::to_value(ProfileData {
                name: Some("Test User".to_string()),
                bio: None,
                avatar_url: None,
                extra: None,
            }).unwrap()),
            error: None,
        };
        let json = serde_json::to_string(&finding).unwrap();
        assert!(json.contains("GitHub"));
        assert!(json.contains("testuser"));
        assert!(json.contains("Test User"));
    }

    #[test]
    fn test_profile_data_skip_none_fields() {
        let profile = ProfileData {
            name: Some("Test".to_string()),
            bio: None,
            avatar_url: None,
            extra: None,
        };
        let json = serde_json::to_string(&profile).unwrap();
        assert!(json.contains("name"));
        assert!(!json.contains("bio"));
        assert!(!json.contains("avatar_url"));
    }

    #[test]
    fn test_output_format_display() {
        assert_eq!(OutputFormat::Text.to_string(), "text");
        assert_eq!(OutputFormat::Json.to_string(), "json");
        assert_eq!(OutputFormat::Csv.to_string(), "csv");
        assert_eq!(OutputFormat::Html.to_string(), "html");
    }

    // --- engine.rs: check_existence tests (via username module) ---

    #[test]
    fn test_check_status_code_match() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::StatusCode { expect: 200 };
        assert!(crate::modules::username::engine::check_existence(&check, 200, "", ""));
    }

    #[test]
    fn test_check_status_code_no_match() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::StatusCode { expect: 200 };
        assert!(!crate::modules::username::engine::check_existence(&check, 404, "", ""));
    }

    #[test]
    fn test_check_regex_match() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::Regex {
            pattern: "user found".to_string(),
            negate: false,
        };
        assert!(crate::modules::username::engine::check_existence(&check, 200, "user found", ""));
    }

    #[test]
    fn test_check_regex_no_match() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::Regex {
            pattern: "user found".to_string(),
            negate: false,
        };
        assert!(!crate::modules::username::engine::check_existence(&check, 200, "not found", ""));
    }

    #[test]
    fn test_check_regex_negate() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::Regex {
            pattern: "not found".to_string(),
            negate: true,
        };
        assert!(crate::modules::username::engine::check_existence(&check, 200, "user profile", ""));
    }

    #[test]
    fn test_check_regex_negate_false() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::Regex {
            pattern: "not found".to_string(),
            negate: true,
        };
        assert!(!crate::modules::username::engine::check_existence(&check, 200, "not found", ""));
    }

    #[test]
    fn test_check_redirect_match() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::Redirect {
            contains: "login".to_string(),
            negate: false,
        };
        assert!(crate::modules::username::engine::check_existence(&check, 200, "", "https://example.com/login"));
    }

    #[test]
    fn test_check_redirect_negate() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::Redirect {
            contains: "login".to_string(),
            negate: true,
        };
        assert!(crate::modules::username::engine::check_existence(&check, 200, "", "https://example.com/profile"));
    }

    #[test]
    fn test_check_all_true() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::All {
            checks: vec![
                CheckConfig::StatusCode { expect: 200 },
                CheckConfig::Regex {
                    pattern: "active".to_string(),
                    negate: false,
                },
            ],
        };
        assert!(crate::modules::username::engine::check_existence(&check, 200, "user is active", ""));
    }

    #[test]
    fn test_check_all_false() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::All {
            checks: vec![
                CheckConfig::StatusCode { expect: 200 },
                CheckConfig::Regex {
                    pattern: "active".to_string(),
                    negate: false,
                },
            ],
        };
        assert!(!crate::modules::username::engine::check_existence(&check, 404, "user is active", ""));
    }

    #[test]
    fn test_check_any_true() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::Any {
            checks: vec![
                CheckConfig::StatusCode { expect: 200 },
                CheckConfig::StatusCode { expect: 404 },
            ],
        };
        assert!(crate::modules::username::engine::check_existence(&check, 404, "", ""));
    }

    #[test]
    fn test_check_any_false() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::Any {
            checks: vec![
                CheckConfig::StatusCode { expect: 200 },
                CheckConfig::StatusCode { expect: 404 },
            ],
        };
        assert!(!crate::modules::username::engine::check_existence(&check, 500, "", ""));
    }

    // --- plugin.rs: validation tests ---

    #[test]
    fn test_validate_plugin_missing_username_placeholder() {
        use crate::modules::username::models::{PlatformConfig, PlatformMeta};
        use crate::modules::username::models::CheckConfig;

        let config = PlatformConfig {
            platform: PlatformMeta {
                name: "Test".to_string(),
                url: "https://example.com/user".to_string(),
                method: "GET".to_string(),
                rate_limit: 10,
                requires_auth: false,
                headers: None,
                max_retries: 3,
                max_body_size_mb: 10,
            },
            check: CheckConfig::StatusCode { expect: 200 },
            scrape: None,
        };

        let result = crate::modules::username::plugin::validate_plugin(&config);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("{username}"));
    }

    #[test]
    fn test_validate_plugin_valid() {
        use crate::modules::username::models::{PlatformConfig, PlatformMeta};
        use crate::modules::username::models::CheckConfig;

        let config = PlatformConfig {
            platform: PlatformMeta {
                name: "Test".to_string(),
                url: "https://example.com/{username}".to_string(),
                method: "GET".to_string(),
                rate_limit: 10,
                requires_auth: false,
                headers: None,
                max_retries: 3,
                max_body_size_mb: 10,
            },
            check: CheckConfig::StatusCode { expect: 200 },
            scrape: None,
        };

        let result = crate::modules::username::plugin::validate_plugin(&config);
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_check_invalid_status_code() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::StatusCode { expect: 999 };
        let result = crate::modules::username::plugin::validate_check(&check);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_check_invalid_regex() {
        use crate::modules::username::models::CheckConfig;
        let check = CheckConfig::Regex {
            pattern: "[invalid".to_string(),
            negate: false,
        };
        let result = crate::modules::username::plugin::validate_check(&check);
        assert!(result.is_err());
    }

    // --- output.rs: format tests ---

    #[test]
    fn test_format_csv() {
        let findings = vec![Finding {
            module: "username".to_string(),
            source: "GitHub".to_string(),
            entity: "test".to_string(),
            entity_kind: EntityKind::Username,
            found: true,
            url: Some("https://github.com/test".to_string()),
            status_code: Some(200),
            response_time_ms: Some(100),
            data: None,
            error: None,
        }];
        let csv = crate::output::format_findings(&findings, &OutputFormat::Csv);
        assert!(csv.contains("module,source,entity,entity_kind,found"));
        assert!(csv.contains("username,GitHub,test,username,true"));
    }

    #[test]
    fn test_format_json() {
        let findings = vec![Finding {
            module: "username".to_string(),
            source: "GitHub".to_string(),
            entity: "test".to_string(),
            entity_kind: EntityKind::Username,
            found: true,
            url: Some("https://github.com/test".to_string()),
            status_code: Some(200),
            response_time_ms: Some(100),
            data: None,
            error: None,
        }];
        let json = crate::output::format_findings(&findings, &OutputFormat::Json);
        assert!(json.contains("GitHub"));
        assert!(json.contains("true"));
    }

    #[test]
    fn test_format_html() {
        let findings = vec![Finding {
            module: "username".to_string(),
            source: "GitHub".to_string(),
            entity: "test".to_string(),
            entity_kind: EntityKind::Username,
            found: true,
            url: Some("https://github.com/test".to_string()),
            status_code: Some(200),
            response_time_ms: Some(100),
            data: None,
            error: None,
        }];
        let html = crate::output::format_findings(&findings, &OutputFormat::Html);
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("GitHub"));
        assert!(html.contains("PledgeTarget"));
    }

    #[test]
    fn test_html_escape() {
        assert_eq!(crate::output::html_escape("<script>"), "&lt;script&gt;");
        assert_eq!(crate::output::html_escape("a&b"), "a&amp;b");
        assert_eq!(crate::output::html_escape("\"quote\""), "&quot;quote&quot;");
    }

    // --- rate_limiter.rs tests ---

    #[tokio::test]
    async fn test_token_bucket_acquire() {
        use crate::net::rate_limiter::TokenBucket;
        let mut bucket = TokenBucket::new(100);
        bucket.acquire().await;
    }

    #[tokio::test]
    async fn test_rate_limiter_manager() {
        use crate::net::rate_limiter::RateLimiterManager;
        let manager = RateLimiterManager::new();
        manager.acquire("test_platform", 100).await;
    }

    // --- module registry tests ---

    #[test]
    fn test_module_registry() {
        let registry = crate::modules::registry();
        assert!(registry.contains_key("username"));
        assert!(registry.contains_key("email"));
        assert!(registry.contains_key("domain"));
        assert!(registry.contains_key("phone"));
        assert!(registry.contains_key("breach"));
        assert!(registry.contains_key("ip"));
        assert!(registry.contains_key("people"));
        assert!(registry.contains_key("records"));
        assert!(registry.contains_key("news"));
        assert!(registry.contains_key("url"));
    }

    #[test]
    fn test_modules_for_entity() {
        let username_modules = crate::modules::modules_for_entity(EntityKind::Username);
        assert_eq!(username_modules.len(), 2);
        let names: Vec<&str> = username_modules.iter().map(|m| m.name()).collect();
        assert!(names.contains(&"username"));
        assert!(names.contains(&"breach"));

        let email_modules = crate::modules::modules_for_entity(EntityKind::Email);
        assert!(email_modules.len() >= 2);
    }

    #[test]
    fn test_csv_escape() {
        assert_eq!(crate::output::csv_escape("hello"), "hello");
        assert_eq!(crate::output::csv_escape("hello,world"), "\"hello,world\"");
        assert_eq!(crate::output::csv_escape("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(crate::output::csv_escape("line\nbreak"), "\"line\nbreak\"");
    }

    #[test]
    fn test_csv_escape_in_findings() {
        let findings = vec![Finding {
            module: "email".to_string(),
            source: "Gravatar, Profile".to_string(),
            entity: "test@example.com".to_string(),
            entity_kind: EntityKind::Email,
            found: true,
            url: Some("https://example.com/path?q=1&x=2".to_string()),
            status_code: Some(200),
            response_time_ms: Some(100),
            data: None,
            error: Some("connection timed out".to_string()),
        }];
        let csv = crate::output::format_findings(&findings, &OutputFormat::Csv);
        assert!(csv.contains("\"Gravatar, Profile\""));
    }

    #[test]
    fn test_detect_entity_kind() {
        assert_eq!(crate::detect_entity_kind("johndoe"), EntityKind::Username);
        assert_eq!(crate::detect_entity_kind("test@example.com"), EntityKind::Email);
        assert_eq!(crate::detect_entity_kind("example.com"), EntityKind::Domain);
        assert_eq!(crate::detect_entity_kind("8.8.8.8"), EntityKind::Ip);
        assert_eq!(crate::detect_entity_kind("https://example.com"), EntityKind::Url);
        assert_eq!(crate::detect_entity_kind("http://example.com/page"), EntityKind::Url);
        assert_eq!(crate::detect_entity_kind("+1234567890"), EntityKind::Phone);
        assert_eq!(crate::detect_entity_kind("1234567890"), EntityKind::Phone);
    }

    #[test]
    fn test_text_output_safe_truncation() {
        let findings = vec![Finding {
            module: "test".to_string(),
            source: "Test".to_string(),
            entity: "test".to_string(),
            entity_kind: EntityKind::Username,
            found: true,
            url: None,
            status_code: None,
            response_time_ms: None,
            data: Some(serde_json::json!({
                "unicode": "ñ".repeat(100),
            })),
            error: None,
        }];
        let text = crate::output::format_findings(&findings, &OutputFormat::Text);
        assert!(text.contains("unicode"));
        assert!(text.contains("..."));
    }
}
