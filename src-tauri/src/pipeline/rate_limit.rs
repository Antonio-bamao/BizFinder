use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::domain::StageError;

static RANDOM_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionAction {
    Click,
    PageTurn,
}

impl InteractionAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::PageTurn => "page_turn",
        }
    }
}

pub trait InteractionDelayer {
    fn wait_before(
        &self,
        action: InteractionAction,
    ) -> impl Future<Output = Result<(), StageError>> + Send;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InteractionRateLimit {
    min_delay: Duration,
    max_delay: Duration,
}

impl InteractionRateLimit {
    pub fn new(min_delay: Duration, max_delay: Duration) -> Result<Self, StageError> {
        if min_delay > max_delay {
            return Err(StageError::Validation(
                "min delay must be less than or equal to max delay".to_string(),
            ));
        }

        Ok(Self {
            min_delay,
            max_delay,
        })
    }

    pub fn two_to_six_seconds() -> Self {
        Self {
            min_delay: Duration::from_secs(2),
            max_delay: Duration::from_secs(6),
        }
    }

    pub fn sample_delay(self) -> Duration {
        let min_millis = duration_millis(self.min_delay);
        let max_millis = duration_millis(self.max_delay);
        let span = max_millis.saturating_sub(min_millis);

        if span == 0 {
            return Duration::from_millis(min_millis);
        }

        Duration::from_millis(min_millis + (next_random_u64() % (span + 1)))
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NoInteractionDelayer;

impl InteractionDelayer for NoInteractionDelayer {
    fn wait_before(
        &self,
        _action: InteractionAction,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async { Ok(()) }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RandomInteractionDelayer {
    rate_limit: InteractionRateLimit,
}

impl RandomInteractionDelayer {
    pub fn new(rate_limit: InteractionRateLimit) -> Self {
        Self { rate_limit }
    }
}

impl Default for RandomInteractionDelayer {
    fn default() -> Self {
        Self::new(InteractionRateLimit::two_to_six_seconds())
    }
}

impl InteractionDelayer for RandomInteractionDelayer {
    fn wait_before(
        &self,
        _action: InteractionAction,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let delay = self.rate_limit.sample_delay();

        async move {
            tokio::time::sleep(delay).await;
            Ok(())
        }
    }
}

fn duration_millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn next_random_u64() -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or_default();
    let sequence = RANDOM_SEQUENCE.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    let mut value = now ^ sequence;
    value ^= value >> 12;
    value ^= value << 25;
    value ^= value >> 27;
    value.wrapping_mul(0x2545_F491_4F6C_DD1D)
}
