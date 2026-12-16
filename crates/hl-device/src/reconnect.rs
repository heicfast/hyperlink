//! Reconnect policy (Spec: PROTO-0005; evidence EV-B-08).
//!
//! One MAC family (`98:B6:ED:`) auto-reconnects aggressively (up to 3
//! attempts, 50 ms apart) per the reference behaviour; everything else
//! follows our desktop decision (ADR-0007): exponential backoff with
//! bounded jitter, no hard attempt cap — the *caller* owns the
//! "give up / ask the user" transition, this type only answers "how long
//! until the next attempt".

use std::time::Duration;

/// Fixed inter-attempt delay for the auto-reconnect family.
const FAMILY_ED_DELAY: Duration = Duration::from_millis(50);
/// Attempts the auto-reconnect family makes before escalating.
const FAMILY_ED_MAX_ATTEMPTS: u32 = 3;
/// Backoff base for all other devices, in milliseconds.
const BACKOFF_BASE_MS: u64 = 500;
/// Backoff cap, in milliseconds.
const BACKOFF_MAX_MS: u64 = 30_000;

/// Per-device reconnect schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReconnectPolicy {
    /// `98:B6:ED:` family — reference app behaviour: 3 attempts, 50 ms
    /// apart (EV-B-08).
    FastBurst,
    /// Everything else: exponential backoff (500 ms · 2^n, ±20% jitter,
    /// capped at 30 s). Our desktop design, not vendor behaviour.
    Backoff,
}

impl ReconnectPolicy {
    /// Select the policy for a device address.
    ///
    /// # Panics
    /// Never.
    #[must_use]
    pub fn for_address(mac: &str) -> Self {
        if crate::auto_reconnect_family(mac) {
            Self::FastBurst
        } else {
            Self::Backoff
        }
    }

    /// Delay before attempt `attempt` (1-based).
    ///
    /// `jitter_percent` is the jitter sample in `0..=100` (the caller
    /// supplies it so tests stay deterministic; production draws
    /// uniformly). It maps linearly to a −20 %..=+20 % scale factor.
    ///
    /// Returns `None` when the policy has no further attempts — only the
    /// `FastBurst` family is bounded.
    #[must_use]
    pub fn delay(&self, attempt: u32, jitter_percent: u8) -> Option<Duration> {
        if attempt == 0 {
            return Some(Duration::ZERO);
        }
        match self {
            Self::FastBurst => {
                if attempt <= FAMILY_ED_MAX_ATTEMPTS {
                    Some(FAMILY_ED_DELAY)
                } else {
                    None
                }
            }
            Self::Backoff => {
                // 500ms * 2^(attempt-1), saturated at 30s, then scaled by
                // (80 + jitter_percent * 40 / 100) percent — all integer
                // arithmetic.
                let exp = attempt.saturating_sub(1).min(16);
                let base_ms = BACKOFF_BASE_MS.saturating_mul(1u64 << exp);
                let capped_ms = base_ms.min(BACKOFF_MAX_MS);
                let pct = 80 + u32::from(jitter_percent.min(100)) * 40 / 100;
                let ms = capped_ms.saturating_mul(u64::from(pct)) / 100;
                Some(Duration::from_millis(ms.max(1)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_selection_matches_evidence() {
        assert_eq!(
            ReconnectPolicy::for_address("98:B6:ED:01:02:03"),
            ReconnectPolicy::FastBurst
        );
        assert_eq!(
            ReconnectPolicy::for_address("98:B6:EC:01:02:03"),
            ReconnectPolicy::Backoff
        );
        assert_eq!(
            ReconnectPolicy::for_address("98:B6:E9:01:02:03"),
            ReconnectPolicy::Backoff
        );
        assert_eq!(
            ReconnectPolicy::for_address("AA:BB:CC:01:02:03"),
            ReconnectPolicy::Backoff
        );
    }

    #[test]
    fn fast_burst_is_three_times_fifty_ms() {
        let p = ReconnectPolicy::FastBurst;
        assert_eq!(p.delay(1, 50), Some(Duration::from_millis(50)));
        assert_eq!(p.delay(2, 50), Some(Duration::from_millis(50)));
        assert_eq!(p.delay(3, 50), Some(Duration::from_millis(50)));
        assert_eq!(p.delay(4, 50), None);
    }

    #[test]
    fn backoff_grows_exponentially_and_caps() {
        let p = ReconnectPolicy::Backoff;
        let d1 = p.delay(1, 50).expect("some delay");
        let d2 = p.delay(2, 50).expect("some delay");
        assert_eq!(d1, Duration::from_millis(500)); // 500 * 1.0 (mid jitter)
        assert_eq!(d2, Duration::from_millis(1000)); // 1000 * 1.0
        // Far out: capped at 30s ± 20%.
        let far = p.delay(20, 0).expect("some delay");
        assert_eq!(far, Duration::from_secs(24)); // 30000 * 0.8
    }

    #[test]
    fn jitter_bounds_are_respected() {
        let p = ReconnectPolicy::Backoff;
        let lo = p.delay(1, 0).expect("some delay");
        let hi = p.delay(1, 100).expect("some delay");
        assert_eq!(lo, Duration::from_millis(400)); // 500 * 0.8
        assert_eq!(hi, Duration::from_millis(600)); // 500 * 1.2
    }

    #[test]
    fn attempt_zero_is_immediate() {
        assert_eq!(ReconnectPolicy::Backoff.delay(0, 50), Some(Duration::ZERO));
        assert_eq!(
            ReconnectPolicy::FastBurst.delay(0, 50),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn backoff_never_gives_up() {
        let p = ReconnectPolicy::Backoff;
        assert!(p.delay(100, 50).is_some());
    }
}
