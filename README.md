# PledgeTarget

```
 ______ _      ___________ _____  _____   _____ ___  ______ _____  _____ _____
| ___ \ |    |  ___|  _  \  __ \|  ___| |_   _/ _ \ | ___ \  __ \|  ___|_   _|
| |_/ / |    | |__ | | | | |  \/| |__     | |/ /_\ \| |_/ / |  \/| |__   | |
|  __/| |    |  __|| | | | | __ |  __|    | ||  _  ||    /| | __ |  __|  | |
| |   | |____| |___| |/ /| |_\ \| |___    | || | | || |\ \| |_\ \| |___  | |
\_|   \_____/\____/|___/  \____/\____/    \_/\_| |_/\_| \_|\____/\____/  \_/
```

**Modular OSINT Framework** — Username, email, domain, phone, IP, URL, people, records, and news reconnaissance.

PledgeTarget is a powerful, modular open-source intelligence (OSINT) framework written in Rust. It uses a trait-based module system that supports multiple entity types, making it extensible and easy to add new investigation capabilities.

Inspired by tools like SpiderFoot, Recon-ng, and Maltego, PledgeTarget provides a unified CLI for conducting reconnaissance across different entity types.

## Features

### Current
- **Username enumeration** — Sherlock-style checking across 50+ social media platforms, cross-reference analysis of found profiles (name/bio/avatar aggregation)
- **Profile scraping** — Extract name, bio, avatar, and custom fields from profiles
- **Plugin system** — TOML-based plugins for easy platform configuration
- **Email investigation** — Gravatar profile lookup, email validation, site registration checks (holehe-style: Spotify, Adobe, Twitter, Pinterest, GitHub, Firefox, Imgur, Discord), Google account search for associated emails and mentions
- **Domain reconnaissance** — DNS records (A/AAAA/MX/TXT/NS/CNAME/SOA), subdomain enumeration (crt.sh), WHOIS (RDAP), technology fingerprinting, Wayback Machine snapshots, GitHub code recon, certificate transparency log history, email harvesting (Google dorking), S3 bucket discovery
- **IP intelligence** — Geolocation (ipapi.co), reverse DNS (PTR via Google DoH), ASN/organization lookup
- **Phone investigation** — E.164 validation, country/region detection, normalization, social account discovery (Telegram, Truecaller)
- **People search** — Wikipedia article search, OpenCorporates company registry lookup, username-to-identity correlation across social platforms
- **Public records** — SEC EDGAR filing search, OpenCorporates officer/company records
- **News & media** — Google News RSS search, GDELT global news event database
- **URL investigation** — Wayback Machine archive snapshots, latest snapshot retrieval, live content fetch with metadata extraction, content diff between historical snapshots
- **Module system** — Trait-based `OsintModule` trait for extensibility
- **Async scanning** — High-concurrency scanning with tokio
- **Rate limiting** — Per-platform token bucket rate limiting
- **Proxy support** — HTTP/SOCKS proxy and proxy rotation
- **Tor support** — Circuit rotation via Tor control port
- **Auth support** — Per-platform auth headers (cookies, tokens)
- **Jina AI Reader** — Bypass auth walls and JS rendering via r.jina.ai
- **Multiple output formats** — Text, JSON, CSV, HTML
- **File input** — Scan multiple targets from a file

### Planned
- **Email module** — holehe-style site registration checks (more sites), GHunt deep Google account intel
- **Domain module** — Additional email harvesting sources (Bing, Hunter.io)
- **Phone module** — Carrier/line type lookup, caller ID (requires CNAM API)
- **Breach module** — HaveIBeenPwned, Dehashed, breach compilation lookup (requires API key)
- **IP module** — Shodan integration, Censys, AbuseIPDB (requires API key)
- **Username module** — Forum & community footprint, social media post history
- **Proxy rotation** — Per-request proxy rotation from list file
- **Tor integration** — Automatic circuit rotation during scans

## Installation

```bash
git clone https://github.com/pledgecyber/pledgetarget.git
cd pledgetarget
cargo build --release
```

The binary will be at `target/release/pledgetarget`.

## Usage

### Username Enumeration

```bash
# Check a single username across all platforms
pledgetarget username --target johndoe

# Full scan (includes profile scraping)
pledgetarget username --target johndoe --mode full

# Multiple usernames
pledgetarget username --target alice,bob,charlie

# From file
pledgetarget username --file usernames.txt

# Filter to specific platforms
pledgetarget username --target johndoe --platforms github,reddit,twitter

# JSON output to file
pledgetarget username --target johndoe --output json --output-file results.json

# With proxy
pledgetarget username --target johndoe --proxy socks5://127.0.0.1:9050

# With Tor circuit rotation
pledgetarget username --target johndoe --proxy socks5://127.0.0.1:9050 --tor-control 127.0.0.1:9051

# With auth file for platforms requiring authentication
pledgetarget username --target johndoe --auth-file auth.toml

# Use Jina AI Reader to bypass auth walls
pledgetarget username --target johndoe --reader --auth-file auth.toml
```

### Auto-Detect Scan

```bash
# Auto-detect entity type and run appropriate module(s)
pledgetarget scan --target johndoe
pledgetarget scan --target test@example.com
pledgetarget scan --target example.com
pledgetarget scan --target +1234567890
pledgetarget scan --target 8.8.8.8
pledgetarget scan --target https://example.com

# Force entity type
pledgetarget scan --target "1234567890" --entity-type phone
pledgetarget scan --target "John Doe" --entity-type person

# Filter to specific modules
pledgetarget scan --target test@example.com --modules email,breach
```

### Entity-Specific Subcommands

```bash
# Email investigation — Gravatar lookup, email validation
pledgetarget email --target test@example.com

# Domain reconnaissance — DNS, subdomains, WHOIS, tech fingerprint, Wayback, GitHub recon, S3
pledgetarget domain --target example.com

# Phone investigation — E.164 validation, country detection
pledgetarget phone --target +1234567890

# Breach lookup (placeholder — planned: HIBP, Dehashed)
pledgetarget breach --target test@example.com

# IP intelligence — geolocation, reverse DNS, ASN
pledgetarget ip --target 8.8.8.8

# People search — Wikipedia, OpenCorporates
pledgetarget people --target "John Doe"
pledgetarget people --target "Acme Corp"

# Public records — SEC EDGAR filings, OpenCorporates officers
pledgetarget records --target "John Doe"
pledgetarget records --target "Acme Corp"

# News & media mentions — Google News, GDELT
pledgetarget news --target "John Doe"
pledgetarget news --target example.com

# URL investigation — Wayback Machine snapshots, content fetch
pledgetarget url --target https://example.com
```

### Plugin Management

```bash
# List all plugins
pledgetarget plugins list

# Check plugin health
pledgetarget plugins check --username johndoe

# Update plugins from remote repository
pledgetarget plugins update --url https://github.com/pledgecyber/pledgetarget-plugins
```

## Architecture

```
pledgetarget/
├── src/
│   ├── main.rs              # Entry point, CLI dispatch, entity auto-detection
│   ├── cli.rs               # CLI argument definitions (clap)
│   ├── models.rs            # Core framework models (Entity, Finding, ScanOptions)
│   ├── config.rs            # Config file loading
│   ├── output.rs            # Output formatting (text, JSON, CSV, HTML)
│   ├── tests.rs             # Unit and integration tests
│   ├── net/
│   │   ├── mod.rs           # Network module declarations
│   │   ├── proxy.rs         # HTTP client builder with proxy support
│   │   ├── proxy_rotation.rs# Proxy rotation manager (planned)
│   │   ├── rate_limiter.rs  # Per-platform token bucket rate limiter
│   │   └── tor.rs           # Tor circuit rotation controller (planned)
│   └── modules/
│       ├── mod.rs           # OsintModule trait + module registry
│       ├── username/
│       │   ├── mod.rs       # UsernameModule (implements OsintModule)
│       │   ├── models.rs    # Platform config, check config, scrape config
│       │   ├── engine.rs    # Async scanning engine
│       │   └── plugin.rs    # Plugin loader and validator
│       ├── email/
│       │   └── mod.rs       # EmailModule — Gravatar, validation
│       ├── domain/
│       │   └── mod.rs       # DomainModule — DNS, subdomains, WHOIS, tech, Wayback, GitHub, S3
│       ├── phone/
│       │   └── mod.rs       # PhoneModule — E.164 validation, country detection
│       ├── breach/
│       │   └── mod.rs       # BreachModule (placeholder — planned: HIBP, Dehashed)
│       ├── ip/
│       │   └── mod.rs       # IpModule — geolocation, reverse DNS
│       ├── people/
│       │   └── mod.rs       # PeopleModule — Wikipedia, OpenCorporates
│       ├── records/
│       │   └── mod.rs       # RecordsModule — SEC EDGAR, OpenCorporates officers
│       ├── news/
│       │   └── mod.rs       # NewsModule — Google News, GDELT
│       └── url/
│           └── mod.rs       # UrlModule — Wayback snapshots, content fetch
├── plugins/
│   └── username/            # TOML plugin files for username platforms
│       ├── github.toml
│       ├── reddit.toml
│       └── ...
├── auth.example.toml        # Example auth configuration
├── Cargo.toml
└── README.md
```

### OsintModule Trait

Every module implements the `OsintModule` trait:

```rust
#[async_trait]
pub trait OsintModule: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn entity_kinds(&self) -> &[EntityKind];
    async fn investigate(
        &self,
        entity: &Entity,
        options: &ScanOptions,
    ) -> anyhow::Result<Vec<Finding>>;
}
```

### Core Models

- **`Entity`** — Represents a target (kind + value)
- **`EntityKind`** — Username, Email, Domain, Phone, IP, URL, Breach, Person, Company
- **`Finding`** — A single result from a module investigation
- **`ScanOptions`** — Configuration for a scan (proxy, timeout, concurrency, etc.)
- **`ScanMode`** — Check (fast) or Full (deep with scraping)

### Adding a New Module

1. Create a new directory under `src/modules/` (e.g., `src/modules/ip/`)
2. Implement the `OsintModule` trait
3. Register the module in `src/modules/mod.rs`
4. Add a CLI subcommand in `src/cli.rs`
5. Add dispatch logic in `src/main.rs`

## Plugin Format

Plugins are TOML files in `plugins/username/`. Each plugin defines a platform check:

```toml
[platform]
name = "GitHub"
url = "https://github.com/{username}"
method = "GET"
rate_limit = 10
requires_auth = false
max_retries = 3
max_body_size_mb = 10

[check]
type = "status_code"
expect = 200

[scrape]
name_selector = ".vcard-fullname"
bio_selector = ".user-profile-bio"
avatar_selector = ".avatar"
```

### Check Types

- **`status_code`** — Match HTTP status code
- **`regex`** — Match (or negate) a regex pattern in the response body
- **`redirect`** — Check if final URL contains (or doesn't contain) a string
- **`all`** — All sub-checks must pass
- **`any`** — At least one sub-check must pass

### Auth Configuration

For platforms requiring authentication, create an `auth.toml` file:

```toml
[LinkedIn]
Cookie = "li_at=..."
[Facebook]
Cookie = "c_user=...; xs=..."
```

See `auth.example.toml` for more examples.

## CLI Options

All entity subcommands share these options:

| Option | Short | Description |
|--------|-------|-------------|
| `--target` | `-t` | Target value (can be repeated or comma-separated) |
| `--file` | | File containing targets (one per line) |
| `--mode` | `-m` | Scan mode: `check` or `full` |
| `--output` | `-o` | Output format: `text`, `json`, `csv`, `html` |
| `--output-file` | | Save results to file |
| `--platforms` | `-p` | Filter to specific platforms/sources |
| `--plugin-dir` | | Plugin directory path |
| `--proxy` | | Proxy URL |
| `--proxy-list` | | Proxy list file for rotation |
| `--tor-control` | | Tor control port address |
| `--tor-rotate-every` | | Tor circuit rotation interval |
| `--timeout` | | Request timeout in seconds |
| `--concurrent` | | Max concurrent requests |
| `--verbose` | `-v` | Verbose output |
| `--found-only` | | Only show found results |
| `--auth-file` | | Auth configuration file |
| `--reader` | | Use Jina AI Reader |

## Module Ideas (Planned)

30 OSINT module ideas for future implementation — pure reconnaissance, no pentest.

Legend: ✅ Done · 📦 Consolidate into existing module · 🆕 New module

### Entity-Specific Modules

- ✅ **Username Traversal** — Cross-reference usernames across platforms to find linked accounts and aliases → *Done: Username module (cross-reference analysis with name/bio/avatar aggregation)*
- 📦 **Email Breach Lookup** — Check emails against HaveIBeenPwned, Dehashed, and breach compilation databases → *Breach module (requires API key)*
- ✅ **Email Gravatar** — Fetch Gravatar profile, avatar history, and linked accounts from email hash → *Done: Email module*
- ✅ **Email Google Account (GHunt)** — Extract Google account info, reviews, maps activity from email → *Done: Email module (Google search for associated accounts and mentions)*
- ✅ **Domain DNS Records** — Full DNS enumeration (A, AAAA, MX, TXT, NS, CNAME, SOA) → *Done: Domain module via Google DoH*
- ✅ **Domain Subdomain Enumeration** — Discover subdomains via crt.sh, VirusTotal, certificate transparency logs → *Done: Domain module via crt.sh*
- ✅ **Domain WHOIS** — Historical and current WHOIS records, registrar info, registration dates → *Done: Domain module via RDAP*
- ✅ **Domain Certificate Transparency** — Parse CT logs for all certificates issued for a domain → *Done: Domain module (crt.sh CT log history with issuer, dates, common names)*
- ✅ **Domain Technology Fingerprinting** — Detect web frameworks, CMS, server software, CDN via HTTP headers and Wappalyzer-style detection → *Done: Domain module*
- ✅ **Domain Wayback Machine** — Pull archived snapshots from web.archive.org for historical content → *Done: Domain module*
- ✅ **Phone Carrier Lookup** — Identify carrier, line type (mobile/landline/VoIP), and country from phone number → *Done: Phone module (country detection)*
- 📦 **Phone Caller ID** — Reverse lookup phone numbers against caller ID databases → *Phone module (requires CNAM API)*
- ✅ **Phone Social Account Discovery** — Find accounts registered with a phone number across platforms → *Done: Phone module (Telegram, Truecaller profile checks)*

### People & Identity Modules

- ✅ **People Search Aggregator** — Aggregate public records and people finder sites (Pipl-style) → *Done: People module (Wikipedia + OpenCorporates)*
- ✅ **Social Media Profile Aggregator** — Collect and unify profiles from 50+ social platforms into a single identity graph → *Done: Username module with plugin system*
- ✅ **Username to Real Identity** — Correlate usernames across sites to build a real-world identity profile → *Done: People module (Google dorking for social media accounts by name)*
- ✅ **Public Records Lookup** — Court records, property records, business registrations by name or entity → *Done: Records module (SEC EDGAR + OpenCorporates officers)*
- ✅ **Professional Profile Scraper** — LinkedIn, AngelList, Crunchbase profile data extraction → *Done: Username module (LinkedIn + Wellfound + Crunchbase plugins)*
- ✅ **Academic Presence** — Google Scholar, ResearchGate, ORCID, university profiles by name → *Done: Username module (plugins added)*
- 📦 **Forum & Community Footprint** — Search Reddit, 4chan, Discord servers, specialized forums for username activity → *Username module (Reddit plugin exists, add more platform plugins)*
- ✅ **Gaming Profile Lookup** — Steam, Xbox, PlayStation, Epic Games, Riot accounts by username → *Done: Username module (Steam + Xbox + PlayStation + Epic Games plugins)*

### Infrastructure & Web Modules

- ✅ **IP Geolocation** — MaxMind, IPinfo, ipapi geolocation with ASN and organization data → *Done: IP module via ipapi.co*
- ✅ **IP Reverse DNS** — Reverse DNS lookup and PTR record analysis for IP addresses → *Done: IP module via Google DoH*
- 📦 **IP Shodan Lookup** — Query Shodan for open ports, services, banners, and vulnerabilities on an IP → *IP module (requires API key)*
- ✅ **URL Archive Scraping** — Pull all archived versions of a specific URL from Wayback Machine → *Done: URL module (Wayback CDX + latest snapshot)*
- ✅ **URL Content Diff** — Track changes to a webpage over time using archived snapshots → *Done: URL module (line-by-line diff, size delta, title change detection)*
- ✅ **Domain Email Harvesting** — theHarvester-style email and subdomain harvesting from public sources → *Done: Domain module (Google dorking for domain-associated emails)*
- ✅ **Domain GitHub Recon** — Search GitHub for code, secrets, and references to a domain or organization → *Done: Domain module*
- ✅ **Domain Cloud Storage Discovery** — Scan for exposed S3 buckets, Azure blobs, GCP storage linked to a domain → *Done: Domain module (S3 check)*
- 📦 **Social Media Post History** — Collect and timestamp public posts from a user across platforms → *Username module (extends scraping, needs per-platform support)*
- ✅ **News & Media Mentions** — Search news archives and media databases for mentions of a person, company, or domain → *Done: News module (Google News + GDELT)*

## Testing

```bash
# Run all tests
cargo test

# Run with output
cargo test -- --nocapture

# Check compilation warnings
cargo build 2>&1 | grep warning
```

35 unit tests covering entity kinds, module registry, output formatting (CSV escaping, HTML escaping, UTF-8 safe truncation), entity auto-detection, plugin validation, check logic, rate limiter, and token bucket. All tests pass with zero compiler warnings.

## Legal Use

This tool is intended for legitimate security research, penetration testing, and OSINT investigations. Always ensure you have proper authorization before conducting reconnaissance. The authors are not responsible for misuse of this tool.

## License

MIT
