use crate::models::{OutputFormat, ScanMode};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "pledgetarget")]
#[command(version = "0.2.0")]
#[command(about = "Modular OSINT framework — username, email, domain, phone, and breach reconnaissance")]
pub struct Cli {
    /// Subcommand (required for scanning)
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Username enumeration across social platforms (Sherlock-style)
    Username(EntityArgs),

    /// Email investigation — site registration checks, Gravatar, Google intel
    Email(EntityArgs),

    /// Domain reconnaissance — DNS, subdomains, WHOIS, certificate transparency
    Domain(EntityArgs),

    /// Phone number investigation — carrier lookup, associated accounts
    Phone(EntityArgs),

    /// Breach data lookup — check if emails/usernames appear in data breaches
    Breach(EntityArgs),

    /// IP address intelligence — geolocation, reverse DNS, ASN, Shodan
    Ip(EntityArgs),

    /// People search aggregator — public records and people finder sites
    People(EntityArgs),

    /// Public records lookup — court, property, business registrations
    Records(EntityArgs),

    /// News & media mentions — search news archives for a person, company, or domain
    News(EntityArgs),

    /// URL investigation — Wayback Machine snapshots, content fetching, metadata extraction
    Url(EntityArgs),

    /// Run all applicable modules against an entity (auto-detect type)
    Scan(ScanArgs),

    /// Plugin management
    Plugins {
        #[command(subcommand)]
        action: PluginCommands,
    },
}

/// Arguments shared by all entity-specific subcommands
#[derive(Parser, Debug)]
pub struct EntityArgs {
    /// Target value (username, email, domain, phone — depending on subcommand)
    #[arg(short, long)]
    pub target: Option<Vec<String>>,

    /// File containing targets (one per line)
    #[arg(long)]
    pub file: Option<PathBuf>,

    /// Scan mode: check (fast) or full (deep)
    #[arg(short, long, value_enum, default_value = "check")]
    pub mode: ScanMode,

    /// Output format: text, json, csv, html
    #[arg(short, long, value_enum, default_value = "text")]
    pub output: OutputFormat,

    /// Save results to file (instead of stdout)
    #[arg(long)]
    pub output_file: Option<PathBuf>,

    /// Filter to specific platforms/sources (comma-separated)
    #[arg(short, long, value_delimiter = ',')]
    pub platforms: Option<Vec<String>>,

    /// Plugin directory path
    #[arg(long)]
    pub plugin_dir: Option<PathBuf>,

    /// Proxy URL (e.g., socks5://127.0.0.1:9050 for Tor)
    #[arg(long)]
    pub proxy: Option<String>,

    /// Proxy list file (one proxy per line, rotates per request)
    #[arg(long)]
    pub proxy_list: Option<PathBuf>,

    /// Tor control port (for circuit rotation)
    #[arg(long)]
    pub tor_control: Option<String>,

    /// Tor circuit rotation interval (number of requests before rotating)
    #[arg(long, default_value_t = 10)]
    pub tor_rotate_every: usize,

    /// Request timeout in seconds
    #[arg(long, default_value_t = 30)]
    pub timeout: u64,

    /// Max concurrent requests
    #[arg(long, default_value_t = 50)]
    pub concurrent: usize,

    /// Verbose output
    #[arg(short, long)]
    pub verbose: bool,

    /// Only show results where the target was found
    #[arg(long)]
    pub found_only: bool,

    /// Auth file (TOML) with per-platform cookies/tokens
    #[arg(long)]
    pub auth_file: Option<PathBuf>,

    /// Use Jina AI Reader (r.jina.ai) to bypass auth walls and JS rendering
    #[arg(long)]
    pub reader: bool,
}

/// Arguments for the scan subcommand (auto-detect entity type, run all modules)
#[derive(Parser, Debug)]
pub struct ScanArgs {
    /// Target value (auto-detect: email, domain, phone, or username)
    #[arg(short, long)]
    pub target: Option<Vec<String>>,

    /// File containing targets (one per line)
    #[arg(long)]
    pub file: Option<PathBuf>,

    /// Force entity type instead of auto-detecting
    #[arg(long)]
    pub entity_type: Option<String>,

    /// Scan mode: check (fast) or full (deep)
    #[arg(short, long, value_enum, default_value = "check")]
    pub mode: ScanMode,

    /// Output format: text, json, csv, html
    #[arg(short, long, value_enum, default_value = "text")]
    pub output: OutputFormat,

    /// Save results to file (instead of stdout)
    #[arg(long)]
    pub output_file: Option<PathBuf>,

    /// Filter to specific modules (comma-separated: username,email,domain,phone,breach)
    #[arg(short, long, value_delimiter = ',')]
    pub modules: Option<Vec<String>>,

    /// Plugin directory path
    #[arg(long)]
    pub plugin_dir: Option<PathBuf>,

    /// Proxy URL (e.g., socks5://127.0.0.1:9050 for Tor)
    #[arg(long)]
    pub proxy: Option<String>,

    /// Proxy list file (one proxy per line, rotates per request)
    #[arg(long)]
    pub proxy_list: Option<PathBuf>,

    /// Tor control port (for circuit rotation)
    #[arg(long)]
    pub tor_control: Option<String>,

    /// Tor circuit rotation interval (number of requests before rotating)
    #[arg(long, default_value_t = 10)]
    pub tor_rotate_every: usize,

    /// Request timeout in seconds
    #[arg(long, default_value_t = 30)]
    pub timeout: u64,

    /// Max concurrent requests
    #[arg(long, default_value_t = 50)]
    pub concurrent: usize,

    /// Verbose output
    #[arg(short, long)]
    pub verbose: bool,

    /// Only show results where the target was found
    #[arg(long)]
    pub found_only: bool,

    /// Auth file (TOML) with per-platform cookies/tokens
    #[arg(long)]
    pub auth_file: Option<PathBuf>,

    /// Use Jina AI Reader (r.jina.ai) to bypass auth walls and JS rendering
    #[arg(long)]
    pub reader: bool,
}

#[derive(Subcommand)]
pub enum PluginCommands {
    /// List all loaded plugins
    List {
        /// Plugin directory path
        #[arg(long, default_value = "plugins/username")]
        plugin_dir: PathBuf,
    },
    /// Check plugin health by testing against a known username
    Check {
        /// Username to test with
        #[arg(short, long)]
        username: String,
        /// Plugin directory path
        #[arg(long, default_value = "plugins/username")]
        plugin_dir: PathBuf,
        /// Request timeout in seconds
        #[arg(long, default_value_t = 30)]
        timeout: u64,
    },
    /// Update plugins from a remote repository
    Update {
        /// Git repository URL to fetch plugins from
        #[arg(long)]
        url: Option<String>,
        /// Plugin directory path
        #[arg(long, default_value = "plugins/username")]
        plugin_dir: PathBuf,
    },
}
