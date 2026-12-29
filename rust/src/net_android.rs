//! The network through Android's own HTTPS, and the clock.

use crate::platform::fetch;
use crate::score::api::{Reply, World};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct Internet;

impl Internet {
    pub fn new() -> Self {
        Self
    }
}

impl World for Internet {
    fn get(&self, url: &str, timeout: Duration) -> Result<Reply, String> {
        let all = fetch(url, timeout)?;
        // Two bytes for the status, one for the length of Retry-After, then that text and the page
        let [high, low, long, rest @ ..] = all.as_slice() else { return Err("No answer".into()) };
        let (retry, body) = rest.split_at_checked(*long as usize).ok_or("Half an answer")?;
        let retry_after = Some(String::from_utf8_lossy(retry).into_owned()).filter(|r| !r.is_empty());
        Ok(Reply { status: u16::from_be_bytes([*high, *low]), retry_after, body: body.to_vec() })
    }
    fn now(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
    }
}
