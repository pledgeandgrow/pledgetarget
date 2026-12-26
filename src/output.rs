use crate::models::{Finding, OutputFormat};

pub fn print_findings(findings: &[Finding], format: &OutputFormat, _verbose: bool) {
    match format {
        OutputFormat::Text => print_text(findings),
        OutputFormat::Json => print_json(findings),
        OutputFormat::Csv => print_csv(findings),
        OutputFormat::Html => print_html(findings),
    }
}

pub fn format_findings(findings: &[Finding], format: &OutputFormat) -> String {
    match format {
        OutputFormat::Text => format_text(findings),
        OutputFormat::Json => format_json(findings),
        OutputFormat::Csv => format_csv(findings),
        OutputFormat::Html => format_html(findings),
    }
}

fn print_text(findings: &[Finding]) {
    println!("{}", format_text(findings));
}

fn format_text(findings: &[Finding]) -> String {
    let mut out = String::new();

    let entity = findings
        .first()
        .map(|f| f.entity.as_str())
        .unwrap_or("unknown");

    out.push_str(&format!("\n{}\n", "─".repeat(70)));
    out.push_str(&format!(
        "PledgeTarget │ Results for '{}'\n",
        entity
    ));
    out.push_str(&format!("{}\n\n", "─".repeat(70)));

    for finding in findings {
        let status = if finding.found {
            "✓"
        } else if finding.error.is_some() {
            "⚠"
        } else {
            "✗"
        };

        let source = format!("{:<16}", finding.source);

        let details = match (finding.status_code, finding.response_time_ms) {
            (Some(code), Some(ms)) => format!("({}, {}ms)", code, ms),
            (Some(code), None) => format!("({})", code),
            _ => String::new(),
        };

        let error_msg = if let Some(err) = &finding.error {
            format!(" {}", err)
        } else {
            String::new()
        };

        let url_str = finding.url.as_deref().unwrap_or("");

        out.push_str(&format!(
            " {} {} {} {}{}\n",
            status, source, url_str, details, error_msg
        ));

        if let Some(data) = &finding.data {
            if let Some(obj) = data.as_object() {
                for (key, value) in obj {
                    let val_str = match value {
                        serde_json::Value::String(s) => s.clone(),
                        _ => value.to_string(),
                    };
                    let val_truncated = if val_str.len() > 80 {
                        match val_str.get(..80) {
                            Some(s) => format!("{}...", s),
                            None => {
                                let mut end = 80;
                                while end > 0 && !val_str.is_char_boundary(end) {
                                    end -= 1;
                                }
                                format!("{}...", &val_str[..end])
                            }
                        }
                    } else {
                        val_str
                    };
                    out.push_str(&format!("  {}: {}\n", key, val_truncated));
                }
            }
        }
    }

    let found: Vec<_> = findings.iter().filter(|f| f.found).collect();
    let not_found: Vec<_> = findings
        .iter()
        .filter(|f| !f.found && f.error.is_none())
        .collect();
    let errors: Vec<_> = findings.iter().filter(|f| f.error.is_some()).collect();

    out.push_str(&format!("\n{}\n", "─".repeat(70)));
    out.push_str(&format!(
        " {} found  {} not found  {} errors\n",
        found.len(),
        not_found.len(),
        errors.len()
    ));

    if !found.is_empty() {
        let names: Vec<String> = found.iter().map(|f| f.source.clone()).collect();
        out.push_str(&format!("  Found on: {}\n", names.join(", ")));
    }
    out.push('\n');

    out
}

fn print_json(findings: &[Finding]) {
    println!("{}", format_json(findings));
}

fn format_json(findings: &[Finding]) -> String {
    serde_json::to_string_pretty(findings).unwrap_or_else(|e| {
        format!("JSON serialization error: {}", e)
    })
}

fn print_csv(findings: &[Finding]) {
    println!("{}", format_csv(findings));
}

pub(crate) fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn format_csv(findings: &[Finding]) -> String {
    let mut out = String::from("module,source,entity,entity_kind,found,url,status_code,response_time_ms,error\n");
    for finding in findings {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            csv_escape(&finding.module),
            csv_escape(&finding.source),
            csv_escape(&finding.entity),
            csv_escape(&finding.entity_kind.to_string()),
            finding.found,
            csv_escape(finding.url.as_deref().unwrap_or("")),
            finding
                .status_code
                .map(|c| c.to_string())
                .unwrap_or_default(),
            finding
                .response_time_ms
                .map(|t| t.to_string())
                .unwrap_or_default(),
            csv_escape(finding.error.as_deref().unwrap_or("")),
        ));
    }
    out
}

fn print_html(findings: &[Finding]) {
    println!("{}", format_html(findings));
}

fn format_html(findings: &[Finding]) -> String {
    let found: Vec<_> = findings.iter().filter(|f| f.found).collect();
    let not_found: Vec<_> = findings
        .iter()
        .filter(|f| !f.found && f.error.is_none())
        .collect();
    let errors: Vec<_> = findings.iter().filter(|f| f.error.is_some()).collect();

    let entity = findings
        .first()
        .map(|f| f.entity.as_str())
        .unwrap_or("unknown");

    let mut rows = String::new();
    for finding in findings {
        let status_class = if finding.found {
            "found"
        } else if finding.error.is_some() {
            "error"
        } else {
            "not-found"
        };

        let status_icon = if finding.found {
            "✓"
        } else if finding.error.is_some() {
            "⚠"
        } else {
            "✗"
        };

        let data_html = if let Some(data) = &finding.data {
            if let Some(obj) = data.as_object() {
                let mut d = String::new();
                for (key, value) in obj {
                    let val_str = match value {
                        serde_json::Value::String(s) => s.clone(),
                        _ => value.to_string(),
                    };
                    d.push_str(&format!(
                        "<div class=\"data-field\"><strong>{}</strong>: {}</div>",
                        html_escape(key),
                        html_escape(&val_str)
                    ));
                }
                format!("<div class=\"data\">{}</div>", d)
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        rows.push_str(&format!(
            "<tr class=\"{}\"><td>{}</td><td>{}</td><td>{}</td><td><a href=\"{}\">{}</a></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            status_class,
            status_icon,
            finding.source,
            finding.module,
            finding.url.as_deref().unwrap_or(""),
            finding.url.as_deref().unwrap_or(""),
            finding.status_code.map(|c| c.to_string()).unwrap_or_default(),
            finding.response_time_ms.map(|t| format!("{}ms", t)).unwrap_or_default(),
            finding.error.as_deref().unwrap_or(""),
            data_html,
        ));
    }

    let found_list = if !found.is_empty() {
        let names: Vec<String> = found.iter().map(|f| f.source.clone()).collect();
        format!("<div class=\"summary-found\">Found on: {}</div>", names.join(", "))
    } else {
        String::new()
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>PledgeTarget - Results for {entity}</title>
<style>
  body {{ font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; margin: 2rem auto; max-width: 1000px; color: #1a1a1a; background: #f9fafb; }}
  h1 {{ color: #1e3a5f; border-bottom: 2px solid #3b82f6; padding-bottom: 0.5rem; }}
  .summary {{ display: flex; gap: 1rem; margin: 1rem 0 2rem; }}
  .summary-card {{ padding: 1rem 1.5rem; border-radius: 8px; font-weight: 600; }}
  .summary-card.found {{ background: #d1fae5; color: #065f46; }}
  .summary-card.not-found {{ background: #fee2e2; color: #991b1b; }}
  .summary-card.errors {{ background: #fef3c7; color: #92400e; }}
  table {{ width: 100%; border-collapse: collapse; background: white; border-radius: 8px; overflow: hidden; box-shadow: 0 1px 3px rgba(0,0,0,0.1); }}
  th {{ background: #1e3a5f; color: white; padding: 0.75rem 1rem; text-align: left; font-size: 0.875rem; text-transform: uppercase; letter-spacing: 0.05em; }}
  td {{ padding: 0.75rem 1rem; border-bottom: 1px solid #e5e7eb; font-size: 0.9rem; }}
  tr.found {{ background: #ecfdf5; }}
  tr.not-found {{ background: #fef2f2; }}
  tr.error {{ background: #fffbeb; }}
  tr:hover {{ background: #f0f9ff; }}
  .data {{ margin-top: 0.5rem; padding: 0.5rem; background: #f3f4f6; border-radius: 4px; font-size: 0.85rem; }}
  .data-field {{ margin: 0.25rem 0; }}
  .summary-found {{ margin-top: 1rem; padding: 0.75rem; background: #d1fae5; border-radius: 6px; color: #065f46; font-weight: 600; }}
  a {{ color: #2563eb; text-decoration: none; }}
  a:hover {{ text-decoration: underline; }}
  .footer {{ margin-top: 2rem; text-align: center; color: #6b7280; font-size: 0.8rem; }}
</style>
</head>
<body>
<h1>PledgeTarget Results</h1>
<p>Target: <strong>{entity}</strong></p>
<div class="summary">
  <div class="summary-card found">{found_count} Found</div>
  <div class="summary-card not-found">{not_found_count} Not Found</div>
  <div class="summary-card errors">{error_count} Errors</div>
</div>
{found_list}
<table>
<thead><tr><th></th><th>Source</th><th>Module</th><th>URL</th><th>Status</th><th>Time</th><th>Error</th><th>Data</th></tr></thead>
<tbody>
{rows}
</tbody>
</table>
<div class="footer">Generated by PledgeTarget v0.2.0</div>
</body>
</html>"#,
        entity = html_escape(entity),
        found_count = found.len(),
        not_found_count = not_found.len(),
        error_count = errors.len(),
        found_list = found_list,
        rows = rows,
    )
}

pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}
