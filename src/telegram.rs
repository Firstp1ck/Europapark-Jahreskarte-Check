//! Send notifications via the Telegram Bot API.

const TELEGRAM_API_BASE: &str = "https://api.telegram.org/bot";

/// Send a text message to the configured chat.
///
/// # Inputs
/// - `client`: HTTP client.
/// - `bot_token`: Bot token from @`BotFather`.
/// - `chat_id`: Chat ID to send to.
/// - `text`: Message body (plain text).
///
/// # Output
/// - `Ok(())` on success, `Err` on HTTP or API error.
///
/// # Errors
/// Returns `TelegramError::Request` on network failure, `TelegramError::Api` on non-2xx response.
///
/// # Details
/// Uses `sendMessage`; does not parse response body beyond status.
pub async fn send_message(
    client: &reqwest::Client,
    bot_token: &str,
    chat_id: &str,
    text: &str,
) -> Result<(), TelegramError> {
    let url = format!("{TELEGRAM_API_BASE}{bot_token}/sendMessage");
    let body = serde_json::json!({
        "chat_id": chat_id,
        "text": text,
        "disable_web_page_preview": true,
    });
    let res = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(TelegramError::Request)?;
    let status = res.status();
    if !status.is_success() {
        let body = res.text().await.unwrap_or_default();
        return Err(TelegramError::Api {
            status: status.as_u16(),
            body,
        });
    }
    Ok(())
}

/// Message text when `ResortPass` Gold becomes available.
#[must_use]
pub const fn availability_message() -> &'static str {
    "ResortPass Gold is available. Buy: https://tickets.mackinternational.de/de/ticket/resortpass-gold"
}

/// Message text when the checker daemon starts (optional `notify_on_start`).
#[must_use]
pub const fn started_message() -> &'static str {
    "Europapark Jahreskarte Checker started. Monitoring ResortPass Gold availability."
}

/// Telegram send errors.
#[derive(Debug, thiserror::Error)]
pub enum TelegramError {
    #[error("HTTP request failed: {0}")]
    Request(#[source] reqwest::Error),
    #[error("Telegram API error (status {status}): {body}")]
    Api { status: u16, body: String },
}

#[cfg(test)]
mod tests {
    use super::send_message;
    use crate::checker::build_client;
    use crate::config::Config;

    /// Sends a real test notification via Telegram. Ignored by default; run with:
    /// `cargo test send_test_notification -- --ignored`
    /// Uses `config.toml` in the project dir, or env vars `TELEGRAM_BOT_TOKEN` and `TELEGRAM_CHAT_ID`.
    #[tokio::test]
    #[ignore = "sends real Telegram message; requires config.toml or TELEGRAM_BOT_TOKEN and TELEGRAM_CHAT_ID"]
    async fn send_test_notification() {
        let (token, chat_id) = if let Ok(c) = Config::load() {
            (c.telegram_bot_token, c.telegram_chat_id)
        } else {
            let token = std::env::var("TELEGRAM_BOT_TOKEN").unwrap_or_else(|_| {
                panic!("Set TELEGRAM_BOT_TOKEN (or add telegram_bot_token to config.toml) to run this test");
            });
            let chat_id = std::env::var("TELEGRAM_CHAT_ID").unwrap_or_else(|_| {
                panic!(
                    "Set TELEGRAM_CHAT_ID (or add telegram_chat_id to config.toml) to run this test"
                );
            });
            (token, chat_id)
        };
        let client = build_client().expect("HTTP client");
        let result = send_message(
            &client,
            &token,
            &chat_id,
            "Test notification from europapark-jahreskarte-check",
        )
        .await;
        result.expect("send test notification");
    }
}
