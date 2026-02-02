//! Main loop: check availability, update state, send Telegram on transition, sleep with backoff on failure.

use std::time::Duration;

use crate::checker::{CheckResult, check_availability};
use crate::config::Config;
use crate::state::State;
use crate::telegram::{availability_message, send_message, started_message};

/// Maximum check interval when backing off (1 hour).
const MAX_INTERVAL_SECS: u64 = 3600;

/// Backoff when HTTP 429 rate limited (15 minutes).
const RATE_LIMIT_BACKOFF_SECS: u64 = 900;

/// Run the availability checker loop until shutdown.
///
/// On each iteration: fetch product page, parse availability, load state, notify if
/// transition unavailable → available, save state, sleep. On transient error we do not
/// update state and sleep with optional backoff.
///
/// # Inputs
/// - `config`: Loaded configuration.
///
/// # Details
/// Handles SIGTERM/SIGINT in main; here we only loop. Uses exponential backoff
/// (double interval) on consecutive transient errors, capped at `MAX_INTERVAL_SECS`.
pub async fn run(config: &Config, client: reqwest::Client) -> ! {
    let mut state = State::load(&config.state_file);
    let mut consecutive_errors: u32 = 0;

    if config.notify_on_start {
        if let Err(e) = send_message(
            &client,
            &config.telegram_bot_token,
            &config.telegram_chat_id,
            started_message(),
        )
        .await
        {
            log::warn!("Failed to send startup notification: {e}");
        }
    }

    loop {
        let result = check_with_retries(&client, 4).await;
        let next_interval = match result {
            CheckResult::Available => {
                consecutive_errors = 0;
                let did_notify = if state.should_notify(true) {
                    match send_message(
                        &client,
                        &config.telegram_bot_token,
                        &config.telegram_chat_id,
                        availability_message(),
                    )
                    .await
                    {
                        Ok(()) => {
                            log::info!("Sent availability notification");
                            true
                        }
                        Err(e) => {
                            log::warn!("Failed to send availability notification: {e}");
                            false
                        }
                    }
                } else {
                    false
                };
                state.set_checked(true);
                if let Err(e) = state.save(&config.state_file) {
                    log::warn!("Failed to save state: {e}");
                }
                if did_notify {
                    log::info!("ResortPass Gold: available (notification sent)");
                } else {
                    log::info!(
                        "ResortPass Gold: check result 'available' (no notification — first run or already known available)"
                    );
                }
                config.check_interval_secs
            }
            CheckResult::Unavailable => {
                consecutive_errors = 0;
                state.set_checked(false);
                if let Err(e) = state.save(&config.state_file) {
                    log::warn!("Failed to save state: {e}");
                }
                log::info!("ResortPass Gold: unavailable");
                config.check_interval_secs
            }
            CheckResult::TransientError => {
                consecutive_errors = consecutive_errors.saturating_add(1);
                let backoff = (config.check_interval_secs)
                    .saturating_mul(1 << consecutive_errors.min(6))
                    .min(MAX_INTERVAL_SECS);
                log::warn!(
                    "Transient error (consecutive: {consecutive_errors}), next check in {backoff}s"
                );
                backoff
            }
            CheckResult::TransientErrorRateLimited => {
                consecutive_errors = consecutive_errors.saturating_add(1);
                log::warn!("Rate limited (HTTP 429), next check in {RATE_LIMIT_BACKOFF_SECS}s");
                RATE_LIMIT_BACKOFF_SECS
            }
        };
        tokio::time::sleep(Duration::from_secs(next_interval)).await;
    }
}

/// Run availability check with up to `retries` attempts and exponential backoff between attempts.
async fn check_with_retries(client: &reqwest::Client, retries: u32) -> CheckResult {
    let mut last = CheckResult::TransientError;
    for attempt in 0..=retries {
        if attempt > 0 {
            let delay_secs = 1 << attempt;
            tokio::time::sleep(Duration::from_secs(delay_secs)).await;
        }
        last = check_availability(client).await;
        if last != CheckResult::TransientError && last != CheckResult::TransientErrorRateLimited {
            return last;
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use crate::state::State;

    #[test]
    fn state_should_notify_only_when_transition_to_available() {
        let mut s = State::default();
        assert!(
            !s.should_notify(true),
            "must not notify on first run when available"
        );
        assert!(!s.should_notify(false));

        s.last_available = Some(false);
        assert!(s.should_notify(true));
        assert!(!s.should_notify(false));

        s.last_available = Some(true);
        assert!(!s.should_notify(true));
        assert!(!s.should_notify(false));
    }
}
