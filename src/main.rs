mod cli;
mod config;
mod models;
mod modules;
mod net;
mod output;

#[cfg(test)]
mod tests;

use clap::Parser;
use cli::{Cli, Commands, EntityArgs, PluginCommands, ScanArgs};
use colored::Colorize;
use models::{Entity, EntityKind, Finding, ScanMode, ScanOptions};
use std::collections::HashMap;
use std::io::Write;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Cli::parse();

    print_banner();

    match &args.command {
        Commands::Username(entity_args) => {
            run_entity_command(EntityKind::Username, entity_args).await
        }
        Commands::Email(entity_args) => {
            run_entity_command(EntityKind::Email, entity_args).await
        }
        Commands::Domain(entity_args) => {
            run_entity_command(EntityKind::Domain, entity_args).await
        }
        Commands::Phone(entity_args) => {
            run_entity_command(EntityKind::Phone, entity_args).await
        }
        Commands::Breach(entity_args) => {
            run_entity_command(EntityKind::Breach, entity_args).await
        }
        Commands::Ip(entity_args) => {
            run_entity_command(EntityKind::Ip, entity_args).await
        }
        Commands::People(entity_args) => {
            run_multi_entity_command(&[EntityKind::Person, EntityKind::Company], "people", entity_args).await
        }
        Commands::Records(entity_args) => {
            run_multi_entity_command(&[EntityKind::Person, EntityKind::Company], "records", entity_args).await
        }
        Commands::News(entity_args) => {
            run_multi_entity_command(&[EntityKind::Person, EntityKind::Company, EntityKind::Domain], "news", entity_args).await
        }
        Commands::Url(entity_args) => {
            run_entity_command(EntityKind::Url, entity_args).await
        }
        Commands::Scan(scan_args) => run_scan_command(scan_args).await,
        Commands::Plugins { action } => handle_plugin_command(action).await,
    }
}

fn print_banner() {
    eprintln!(
        "{}",
        r"
 ______ _      ___________ _____  _____   _____ ___  ______ _____  _____ _____
| ___ \ |    |  ___|  _  \  __ \|  ___| |_   _/ _ \ | ___ \  __ \|  ___|_   _|
| |_/ / |    | |__ | | | | |  \/| |__     | |/ /_\ \| |_/ / |  \/| |__   | |
|  __/| |    |  __|| | | | | __ |  __|    | ||  _  ||    /| | __ |  __|  | |
| |   | |____| |___| |/ /| |_\ \| |___    | || | | || |\ \| |_\ \| |___  | |
\_|   \_____/\____/|___/  \____/\____/    \_/\_| |_/\_| \_|\____/\____/  \_/
"
        .cyan()
    );
}

fn collect_targets(args: &EntityArgs) -> anyhow::Result<Vec<String>> {
    let mut targets: Vec<String> = Vec::new();
    if let Some(t) = &args.target {
        targets.extend(t.iter().cloned());
    }
    if let Some(file_path) = &args.file {
        let content = std::fs::read_to_string(file_path)?;
        for line in content.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                targets.push(trimmed.to_string());
            }
        }
    }
    targets.sort();
    targets.dedup();

    if targets.is_empty() {
        anyhow::bail!("No target provided. Use --target <value> or --file <path>");
    }
    Ok(targets)
}

fn collect_scan_targets(args: &ScanArgs) -> anyhow::Result<Vec<String>> {
    let mut targets: Vec<String> = Vec::new();
    if let Some(t) = &args.target {
        targets.extend(t.iter().cloned());
    }
    if let Some(file_path) = &args.file {
        let content = std::fs::read_to_string(file_path)?;
        for line in content.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                targets.push(trimmed.to_string());
            }
        }
    }
    targets.sort();
    targets.dedup();

    if targets.is_empty() {
        anyhow::bail!("No target provided. Use --target <value> or --file <path>");
    }
    Ok(targets)
}

fn build_scan_options_from_entity(args: &EntityArgs, kind: EntityKind) -> ScanOptions {
    let auth_headers = if let Some(auth_path) = &args.auth_file {
        load_auth_headers(auth_path).unwrap_or_default()
    } else {
        HashMap::new()
    };

    let plugin_dir = args.plugin_dir.clone().unwrap_or_else(|| {
        std::path::PathBuf::from(match kind {
            EntityKind::Username => "plugins/username",
            _ => "plugins",
        })
    });

    ScanOptions {
        proxy: args.proxy.clone(),
        proxy_list: args.proxy_list.clone(),
        tor_control: args.tor_control.clone(),
        tor_rotate_every: args.tor_rotate_every,
        timeout: args.timeout,
        concurrent: args.concurrent,
        verbose: args.verbose,
        mode: args.mode,
        output: args.output,
        output_file: args.output_file.clone(),
        found_only: args.found_only,
        auth_file: args.auth_file.clone(),
        auth_headers,
        use_reader: args.reader,
        plugin_dir,
        platforms: args.platforms.clone(),
    }
}

fn build_scan_options_from_scan(args: &ScanArgs) -> ScanOptions {
    let auth_headers = if let Some(auth_path) = &args.auth_file {
        load_auth_headers(auth_path).unwrap_or_default()
    } else {
        HashMap::new()
    };

    ScanOptions {
        proxy: args.proxy.clone(),
        proxy_list: args.proxy_list.clone(),
        tor_control: args.tor_control.clone(),
        tor_rotate_every: args.tor_rotate_every,
        timeout: args.timeout,
        concurrent: args.concurrent,
        verbose: args.verbose,
        mode: args.mode,
        output: args.output,
        output_file: args.output_file.clone(),
        found_only: args.found_only,
        auth_file: args.auth_file.clone(),
        auth_headers,
        use_reader: args.reader,
        plugin_dir: args.plugin_dir.clone().unwrap_or_else(|| {
            std::path::PathBuf::from("plugins/username")
        }),
        platforms: args.modules.clone(),
    }
}

fn load_auth_headers(path: &std::path::Path) -> anyhow::Result<HashMap<String, HashMap<String, String>>> {
    let content = std::fs::read_to_string(path)?;
    let auth_config: HashMap<String, HashMap<String, String>> = toml::from_str(&content)?;
    Ok(auth_config)
}

async fn run_entity_command(
    kind: EntityKind,
    args: &EntityArgs,
) -> anyhow::Result<()> {
    let targets = collect_targets(args)?;
    let options = build_scan_options_from_entity(args, kind);

    let module_registry = modules::registry();
    let module_name = entity_kind_to_module_name(kind)
        .ok_or_else(|| anyhow::anyhow!("No module mapping for entity kind: {}", kind))?;
    let module = module_registry.get(module_name)
        .ok_or_else(|| anyhow::anyhow!("No module registered for: {}", module_name))?;

    if options.verbose {
        eprintln!("Module: {} — {}", module.name(), module.description());
        eprintln!("Targets: {}", targets.len());
        if let Some(proxy) = &options.proxy {
            eprintln!("Using proxy: {}", proxy);
        }
    }

    let mut all_findings = Vec::new();

    for target in &targets {
        if targets.len() > 1 {
            eprintln!("\n{} {}", "Investigating:".cyan().bold(), target.white().bold());
        }

        let entity = Entity::new(kind, target);
        let findings = module.investigate(&entity, &options).await?;
        all_findings.extend(findings);
    }

    output_findings(&all_findings, &options)?;
    Ok(())
}

async fn run_multi_entity_command(
    kinds: &[EntityKind],
    module_name: &str,
    args: &EntityArgs,
) -> anyhow::Result<()> {
    let targets = collect_targets(args)?;
    let options = build_scan_options_from_entity(args, kinds[0]);

    let module_registry = modules::registry();
    let module = module_registry.get(module_name)
        .ok_or_else(|| anyhow::anyhow!("No module registered for: {}", module_name))?;

    if options.verbose {
        eprintln!("Module: {} — {}", module.name(), module.description());
        eprintln!("Targets: {}", targets.len());
    }

    let mut all_findings = Vec::new();

    for target in &targets {
        if targets.len() > 1 {
            eprintln!("\n{} {}", "Investigating:".cyan().bold(), target.white().bold());
        }

        let entity = Entity::new(kinds[0], target);
        let findings = module.investigate(&entity, &options).await?;
        all_findings.extend(findings);
    }

    output_findings(&all_findings, &options)?;
    Ok(())
}

async fn run_scan_command(args: &ScanArgs) -> anyhow::Result<()> {
    let targets = collect_scan_targets(args)?;
    let options = build_scan_options_from_scan(args);

    let forced_kind = if let Some(et) = &args.entity_type {
        Some(et.parse::<EntityKind>()
            .map_err(|e| anyhow::anyhow!("{}", e))?)
    } else {
        None
    };

    let module_registry = modules::registry();

    let mut all_findings = Vec::new();

    for target in &targets {
        if targets.len() > 1 {
            eprintln!("\n{} {}", "Scanning:".cyan().bold(), target.white().bold());
        }

        let kind = forced_kind.unwrap_or_else(|| detect_entity_kind(target));
        let entity = Entity::new(kind, target);

        if options.verbose {
            eprintln!("Detected entity type: {}", kind);
        }

        let module_name = entity_kind_to_module_name(kind);
        if let Some(name) = module_name {
            let module = module_registry.get(name);
            if let Some(module) = module {
                let findings = module.investigate(&entity, &options).await?;
                all_findings.extend(findings);
            } else {
                eprintln!("{} No module registered for: {}", "⚠".yellow(), name);
            }
        } else {
            eprintln!("{} No module mapping for entity kind: {}", "⚠".yellow(), kind);
        }
    }

    output_findings(&all_findings, &options)?;
    Ok(())
}

fn detect_entity_kind(value: &str) -> EntityKind {
    let email_re = regex::Regex::new(r"^[^@\s]+@[^@\s]+\.[^@\s]+$").unwrap();
    let url_re = regex::Regex::new(r"^https?://").unwrap();
    let domain_re = regex::Regex::new(r"^([a-zA-Z0-9-]+\.)+[a-zA-Z]{2,}$").unwrap();
    let phone_re = regex::Regex::new(r"^\+?[\d\s\-\(\)]{7,}$").unwrap();
    let ip_re = regex::Regex::new(r"^\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}$").unwrap();

    if email_re.is_match(value) {
        EntityKind::Email
    } else if url_re.is_match(value) {
        EntityKind::Url
    } else if ip_re.is_match(value) {
        EntityKind::Ip
    } else if domain_re.is_match(value) && !value.contains(' ') {
        EntityKind::Domain
    } else if phone_re.is_match(value) && value.chars().filter(|c| c.is_ascii_digit()).count() >= 7 {
        EntityKind::Phone
    } else {
        EntityKind::Username
    }
}

fn entity_kind_to_module_name(kind: EntityKind) -> Option<&'static str> {
    match kind {
        EntityKind::Username => Some("username"),
        EntityKind::Email => Some("email"),
        EntityKind::Domain => Some("domain"),
        EntityKind::Phone => Some("phone"),
        EntityKind::Ip => Some("ip"),
        EntityKind::Url => Some("url"),
        EntityKind::Breach => Some("breach"),
        EntityKind::Person => Some("people"),
        EntityKind::Company => Some("people"),
    }
}

fn output_findings(findings: &[Finding], options: &ScanOptions) -> anyhow::Result<()> {
    let display_findings: Vec<_> = if options.found_only {
        findings.iter().filter(|f| f.found).cloned().collect()
    } else {
        findings.to_vec()
    };

    if let Some(output_file) = &options.output_file {
        let mut file = std::fs::File::create(output_file)?;
        let output_str = output::format_findings(&display_findings, &options.output);
        file.write_all(output_str.as_bytes())?;
        if options.verbose {
            eprintln!("Results saved to: {}", output_file.display());
        }
    } else {
        output::print_findings(&display_findings, &options.output, options.verbose);
    }
    Ok(())
}

async fn handle_plugin_command(action: &PluginCommands) -> anyhow::Result<()> {
    match action {
        PluginCommands::List { plugin_dir } => {
            println!("{}", "PledgeTarget Plugins".cyan().bold());
            println!("{}", "─".repeat(50));

            let configs = modules::username::plugin::load_plugins(plugin_dir, true)?;
            if configs.is_empty() {
                println!("No plugins found in {}", plugin_dir.display());
                return Ok(());
            }

            for config in &configs {
                let auth = if config.platform.requires_auth { " [auth]" } else { "" };
                let scrape = if config.scrape.is_some() { " [scrape]" } else { "" };
                println!(
                    "  {} {}{}{}",
                    "●".green(),
                    config.platform.name.white().bold(),
                    scrape.dimmed(),
                    auth.yellow()
                );
                println!("    URL: {}", config.platform.url.dimmed());
                println!("    Rate: {}/s, Retries: {}", config.platform.rate_limit, config.platform.max_retries);
                println!();
            }

            println!("Total: {} plugins", configs.len());
        }
        PluginCommands::Check { username, plugin_dir, timeout } => {
            println!("{}", "PledgeTarget Plugin Health Check".cyan().bold());
            println!("{}", "─".repeat(50));
            println!("Testing with username: {}\n", username.white().bold());

            let configs = modules::username::plugin::load_plugins(plugin_dir, false)?;
            if configs.is_empty() {
                eprintln!("No plugins found in {}", plugin_dir.display());
                return Ok(());
            }

            let engine = modules::username::engine::ScanEngine::new(None, *timeout, 10)?;
            let results = engine
                .scan(&configs, username, ScanMode::Check, false)
                .await?;

            let mut healthy = 0;
            let mut broken = 0;
            let mut errored = 0;

            for result in &results {
                let status = if result.found {
                    healthy += 1;
                    "✓".green().bold()
                } else if result.error.is_some() {
                    errored += 1;
                    "⚠".yellow()
                } else {
                    broken += 1;
                    "✗".red()
                };
                println!(" {} {:<16} ({})", status, result.platform, result.url);
                if let Some(err) = &result.error {
                    println!("    Error: {}", err.yellow());
                }
            }

            println!("\n{}", "─".repeat(50));
            println!(" {} healthy  {} broken  {} errors", healthy.to_string().green(), broken.to_string().red(), errored.to_string().yellow());
        }
        PluginCommands::Update { url, plugin_dir } => {
            match url {
                Some(repo_url) => {
                    println!("Updating plugins from: {}", repo_url);
                    if !plugin_dir.exists() {
                        std::fs::create_dir_all(plugin_dir)?;
                    }

                    let temp_dir = std::env::temp_dir().join("pledgetarget-plugins-update");
                    let _ = std::fs::remove_dir_all(&temp_dir);

                    let output = std::process::Command::new("git")
                        .args(["clone", "--depth", "1", repo_url, temp_dir.to_str().unwrap()])
                        .output()?;

                    if !output.status.success() {
                        eprintln!("Failed to clone repository: {}", String::from_utf8_lossy(&output.stderr));
                        anyhow::bail!("Git clone failed");
                    }

                    let entries = std::fs::read_dir(&temp_dir)?;
                    let mut copied = 0;
                    for entry in entries {
                        let entry = entry?;
                        let path = entry.path();
                        if path.extension().and_then(|e| e.to_str()) == Some("toml") {
                            let dest = plugin_dir.join(path.file_name().unwrap());
                            std::fs::copy(&path, &dest)?;
                            copied += 1;
                            println!("  Updated: {}", path.file_name().unwrap().to_string_lossy());
                        }
                    }

                    let _ = std::fs::remove_dir_all(&temp_dir);
                    println!("\nUpdated {} plugin(s) in {}", copied, plugin_dir.display());
                }
                None => {
                    eprintln!("Please provide a repository URL with --url");
                    eprintln!("Example: pledgetarget plugins update --url https://github.com/pledgecyber/pledgetarget-plugins");
                }
            }
        }
    }
    Ok(())
}
