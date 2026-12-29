//! The network and the clock for the score code.

use crate::score::api::{Reply, World};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// No answer of the score services is near this size, so anything longer is a mistake.
const MOST: u64 = 12 * 1024 * 1024;

pub struct Internet(ureq::Agent);

impl Internet {
    pub fn new() -> Self {
        #[cfg(target_os = "linux")]
        let (provider, roots) = {
            // ring is deprecated only for lacking post-quantum keys. It is far smaller, and scores are public anyway.
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
            (TlsProvider::Rustls, RootCerts::WebPki)
        };
        #[cfg(not(target_os = "linux"))]
        let (provider, roots) = (TlsProvider::NativeTls, RootCerts::PlatformVerifier);
        let config = ureq::Agent::config_builder()
            .tls_config(TlsConfig::builder().provider(provider).root_certs(roots).build())
            .http_status_as_error(false)
            .user_agent(concat!("CricketIsland/", env!("CARGO_PKG_VERSION")))
            .max_idle_connections(4)
            .build();
        Self(config.into())
    }
}

impl World for Internet {
    fn get(&self, url: &str, timeout: Duration) -> Result<Reply, String> {
        let ask = self.0.get(url).config().timeout_global(Some(timeout)).build();
        let mut answer = ask.call().map_err(|e| e.to_string())?;
        let retry_after = answer.headers().get("retry-after").and_then(|h| h.to_str().ok()).map(str::to_string);
        let body = answer.body_mut().with_config().limit(MOST).read_to_vec().map_err(|e| e.to_string())?;
        Ok(Reply { status: answer.status().as_u16(), retry_after, body })
    }
    fn now(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shows that HTTPS works on this system, with a site that has nothing to do with scores. It needs the internet, so
    /// it only runs when asked for: `cargo test -- --ignored`.
    #[test]
    #[ignore = "needs the internet"]
    fn https_works() {
        let r = Internet::new().get("https://github.com/robots.txt", Duration::from_secs(20)).unwrap();
        assert_eq!(r.status, 200);
        assert!(!r.body.is_empty());
    }
}
