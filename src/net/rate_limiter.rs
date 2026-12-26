use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

pub struct TokenBucket {
    tokens: f64,
    max_tokens: f64,
    refill_rate: f64,
    last_refill: Instant,
}

impl TokenBucket {
    pub fn new(rate_per_sec: u32) -> Self {
        let max_tokens = rate_per_sec.max(1) as f64;
        Self {
            tokens: max_tokens,
            max_tokens,
            refill_rate: max_tokens,
            last_refill: Instant::now(),
        }
    }

    pub async fn acquire(&mut self) {
        loop {
            self.refill();
            if self.tokens >= 1.0 {
                self.tokens -= 1.0;
                return;
            }
            let needed = 1.0 - self.tokens;
            let wait_ms = (needed / self.refill_rate * 1000.0) as u64;
            tokio::time::sleep(Duration::from_millis(wait_ms.max(1))).await;
        }
    }

    fn refill(&mut self) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_refill).as_secs_f64();
        self.tokens = (self.tokens + elapsed * self.refill_rate).min(self.max_tokens);
        self.last_refill = now;
    }
}

#[derive(Default)]
pub struct RateLimiterManager {
    buckets: Mutex<HashMap<String, Arc<Mutex<TokenBucket>>>>,
}

impl RateLimiterManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn acquire(&self, platform: &str, rate_per_sec: u32) {
        let bucket = {
            let mut buckets = self.buckets.lock().await;
            buckets
                .entry(platform.to_string())
                .or_insert_with(|| Arc::new(Mutex::new(TokenBucket::new(rate_per_sec))))
                .clone()
        };
        bucket.lock().await.acquire().await;
    }
}
