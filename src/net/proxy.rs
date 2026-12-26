use reqwest::Client;
use std::time::Duration;

pub fn build_client(
    proxy: Option<&str>,
    timeout: Duration,
    user_agent: &str,
) -> anyhow::Result<Client> {
    let mut builder = Client::builder()
        .timeout(timeout)
        .user_agent(user_agent)
        .redirect(reqwest::redirect::Policy::limited(5));

    if let Some(proxy_url) = proxy {
        let proxy = reqwest::Proxy::all(proxy_url)?;
        builder = builder.proxy(proxy);
    }

    Ok(builder.build()?)
}
