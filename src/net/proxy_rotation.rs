use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[allow(dead_code)]
pub struct ProxyRotation {
    proxies: Vec<String>,
    counter: AtomicUsize,
}

impl ProxyRotation {
    #[allow(dead_code)]
    pub fn from_file(path: &Path) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let proxies: Vec<String> = content
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| l.to_string())
            .collect();

        if proxies.is_empty() {
            anyhow::bail!("No proxies found in file: {}", path.display());
        }

        Ok(Self {
            proxies,
            counter: AtomicUsize::new(0),
        })
    }

    #[allow(dead_code)]
    pub fn from_list(proxies: Vec<String>) -> Self {
        Self {
            proxies,
            counter: AtomicUsize::new(0),
        }
    }

    pub fn next(&self) -> &str {
        let idx = self.counter.fetch_add(1, Ordering::Relaxed);
        &self.proxies[idx % self.proxies.len()]
    }

    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.proxies.len()
    }
}

#[allow(dead_code)]
pub fn build_client_with_rotation(
    proxy: Option<&str>,
    proxy_rotation: Option<&Arc<ProxyRotation>>,
    timeout: std::time::Duration,
    user_agent: &str,
) -> anyhow::Result<reqwest::Client> {
    let effective_proxy = if let Some(rotation) = proxy_rotation {
        Some(rotation.next().to_string())
    } else {
        proxy.map(|s| s.to_string())
    };

    let mut builder = reqwest::Client::builder()
        .timeout(timeout)
        .user_agent(user_agent)
        .redirect(reqwest::redirect::Policy::limited(5));

    if let Some(proxy_url) = effective_proxy {
        let proxy = reqwest::Proxy::all(&proxy_url)?;
        builder = builder.proxy(proxy);
    }

    Ok(builder.build()?)
}
