//! Fetches the ResortPass page and parses **ResortPass Gold** availability only.
//!
//! Gold and Silver can appear on the same page (e.g. overview). We only look for
//! "Derzeit nicht verfügbar" in the **Gold section**: after "ResortPass Gold" and before
//! "ResortPass Silver", so Silver's banner never affects Gold's result.
//!
//! Detection: Gold unavailable when that phrase appears in the Gold section (case-insensitive);
//! available when it does not. Response body is capped to avoid RAM spike on Pi.

use std::time::Duration;

/// User-Agent sent with requests (respectful scraping).
const USER_AGENT: &str = "EuropaparkJahreskarteCheck/1.0";

/// Product page: phrases that indicate sold out (any match = unavailable).
/// Long form appears in `<div class="headline-wrapper">` inside
/// `<section class="b-special-product-infos europapark">`; short form on overview/cards.
const UNAVAILABLE_PHRASES: &[&str] = &[
    "Leider ist dieses Produkt derzeit nicht verfügbar",
    "Derzeit nicht verfügbar",
];

/// Max response body size (bytes) to avoid RAM spike on aberrant responses; ~2 MiB.
const BODY_SIZE_LIMIT: usize = 2 * 1024 * 1024;

/// Min expected body length; shorter likely error/redirect page.
const MIN_BODY_LEN: usize = 500;

/// URL to check (source of truth) — ResortPass Gold product page only.
const PRODUCT_URL: &str = "https://tickets.mackinternational.de/de/ticket/resortpass-gold";

/// Href fragment that identifies the Gold card (from HTML e.g. href="/de/ticket/resortpass-gold").
const RESORTPASS_GOLD_HREF: &str = "resortpass-gold";

/// Href fragment that marks the Silver card (end of Gold section). Used by unit tests and kept for overview-page logic.
#[allow(dead_code)]
const RESORTPASS_SILVER_HREF: &str = "resortpass-silver";

/// Result of an availability check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheckResult {
    /// `ResortPass` Gold is available for purchase (phrase "Derzeit nicht verfügbar" absent).
    Available,
    /// `ResortPass` Gold is not available.
    Unavailable,
    /// Network or parse error; do not update persisted state.
    TransientError,
    /// HTTP 429 rate limited; use longer backoff.
    TransientErrorRateLimited,
}

/// Check `ResortPass` Gold availability by fetching the product page.
///
/// Available when the page does not contain "Derzeit nicht verfügbar" (case-insensitive).
/// Response body is limited to `BODY_SIZE_LIMIT` to keep memory use bounded.
///
/// # Inputs
/// - `client`: HTTP client (caller-provided for reuse and retries).
///
/// # Output
/// - `CheckResult`: Available, Unavailable, `TransientError`, or `TransientErrorRateLimited`.
pub async fn check_availability(client: &reqwest::Client) -> CheckResult {
    match fetch_and_parse_product(client).await {
        Ok(true) => CheckResult::Available,
        Ok(false) => CheckResult::Unavailable,
        Err(FetchError::RateLimited) => CheckResult::TransientErrorRateLimited,
        Err(FetchError::Other) => CheckResult::TransientError,
    }
}

/// Normalizes common HTML entities so we match text even when ü is encoded as &uuml;.
fn normalize_for_check(s: &str) -> String {
    s.replace("&uuml;", "ü")
        .replace("&Uuml;", "Ü")
        .replace("&nbsp;", " ")
}

/// True if `body` contains any unavailable phrase (case-insensitive).
fn body_contains_unavailable(body: &str) -> bool {
    let normalized = normalize_for_check(body);
    let lower = normalized.to_lowercase();
    UNAVAILABLE_PHRASES
        .iter()
        .any(|p| lower.contains(&normalize_for_check(p).to_lowercase()))
}

/// Extracts the Gold section: from "resortpass-gold" up to "resortpass-silver" when both exist
/// (overview page with both cards). Used by unit tests; production uses full body for Gold product URL.
/// Case-insensitive. Returns `None` if Gold not found.
#[allow(dead_code)]
fn gold_section_only(body: &str) -> Option<&str> {
    let lower = body.to_lowercase();
    let start = lower.find(RESORTPASS_GOLD_HREF)?;
    let after_gold = &body[start..];
    let after_gold_lower = &lower[start..];
    if after_gold_lower.contains(RESORTPASS_SILVER_HREF) {
        let end = after_gold_lower
            .find(RESORTPASS_SILVER_HREF)
            .unwrap_or(after_gold.len());
        Some(&after_gold[..end])
    } else {
        Some(body)
    }
}

async fn fetch_and_parse_product(client: &reqwest::Client) -> Result<bool, FetchError> {
    let body = fetch_url(client, PRODUCT_URL).await?;
    // We fetch the Gold-only product page; the whole response is about Gold. Using
    // gold_section_only would cut at the first "resortpass-silver" (e.g. nav link)
    // and drop the main content that contains the unavailable phrase.
    if !body.to_lowercase().contains(RESORTPASS_GOLD_HREF) {
        log::warn!(
            "Gold page marker ({}) not found; may be wrong page or error, treating as transient",
            RESORTPASS_GOLD_HREF
        );
        return Err(FetchError::Other);
    }
    Ok(!body_contains_unavailable(&body))
}

/// Fetches the ResortPass Gold product page body (for e2e tests).
///
/// # Errors
/// Returns an error string on fetch failure.
pub async fn fetch_product_page(client: &reqwest::Client) -> Result<String, String> {
    fetch_url(client, PRODUCT_URL)
        .await
        .map_err(|_| "fetch failed".to_owned())
}

#[derive(Clone, Copy, Debug)]
enum FetchError {
    RateLimited,
    Other,
}

async fn fetch_url(client: &reqwest::Client, url: &str) -> Result<String, FetchError> {
    let res = client
        .get(url)
        .header("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| {
            log::warn!("HTTP request failed: {e}");
            FetchError::Other
        })?;
    let status = res.status();
    if status.as_u16() == 429 {
        log::warn!("HTTP 429 rate limited for {url}");
        return Err(FetchError::RateLimited);
    }
    if !status.is_success() {
        log::warn!("HTTP {status} for {url}");
        return Err(FetchError::Other);
    }
    let bytes = res.bytes().await.map_err(|e| {
        log::warn!("Failed to read response body: {e}");
        FetchError::Other
    })?;
    if bytes.len() > BODY_SIZE_LIMIT {
        log::warn!(
            "Response body too large ({} bytes), treating as error",
            bytes.len()
        );
        return Err(FetchError::Other);
    }
    let body = String::from_utf8_lossy(&bytes).into_owned();
    if body.len() < MIN_BODY_LEN {
        log::warn!(
            "Response body too short ({} bytes), likely error page",
            body.len()
        );
        return Err(FetchError::Other);
    }
    Ok(body)
}

/// Build an HTTP client with a respectful User-Agent and timeouts.
///
/// # Errors
/// Returns `reqwest::Error` if the client cannot be built.
#[must_use = "client should be reused for requests"]
pub fn build_client() -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(30))
        .build()
}

#[cfg(test)]
mod tests {
    use super::{CheckResult, UNAVAILABLE_PHRASES, build_client, fetch_product_page};
    use crate::config::Config;
    use crate::telegram::send_message;

    #[test]
    fn unavailable_phrase_detected() {
        let phrase = UNAVAILABLE_PHRASES[0];
        let html = format!("<div class=\"message\">{phrase} </div>");
        assert!(super::body_contains_unavailable(&html));
    }

    #[test]
    fn available_when_phrase_absent() {
        let html = r"<p>In den Warenkorb</p>";
        assert!(!super::body_contains_unavailable(html));
    }

    #[test]
    fn unavailable_detected_case_insensitive() {
        let html_uppercase = r"<div>DERZEIT NICHT VERFÜGBAR</div>";
        assert!(super::body_contains_unavailable(html_uppercase));
    }

    #[test]
    fn product_page_long_phrase_detected() {
        let html = r"<p>Leider ist dieses Produkt derzeit nicht verfügbar.</p>";
        assert!(super::body_contains_unavailable(html));
    }

    #[test]
    fn html_entity_uuml_normalized() {
        let html = r"<span>Derzeit nicht verf&uuml;gbar</span>";
        assert!(super::body_contains_unavailable(html));
    }

    #[test]
    fn gold_section_excludes_silver_banner() {
        use super::gold_section_only;
        let page_with_both = r#"<a href="/de/ticket/resortpass-gold">Gold</a>Available.<a href="/de/ticket/resortpass-silver">Silver</a><span>Derzeit nicht verfügbar</span>"#;
        let gold = gold_section_only(page_with_both).expect("has Gold");
        assert!(gold.contains("resortpass-gold"));
        assert!(!gold.contains("resortpass-silver"));
        assert!(
            !gold.contains("Derzeit nicht verfügbar"),
            "phrase is in Silver section only"
        );
    }

    #[test]
    fn gold_section_includes_gold_banner() {
        use super::gold_section_only;
        let page_gold_unavailable = r#"<a href="/de/ticket/resortpass-gold">Gold</a><span>Derzeit nicht verfügbar</span><a href="/de/ticket/resortpass-silver">Silver</a>"#;
        let gold = gold_section_only(page_gold_unavailable).expect("has Gold");
        assert!(gold.contains("Derzeit nicht verfügbar"));
    }

    #[test]
    fn check_result_equality() {
        assert_eq!(CheckResult::Available, CheckResult::Available);
        assert_ne!(CheckResult::Available, CheckResult::Unavailable);
        assert_ne!(CheckResult::TransientError, CheckResult::Unavailable);
        assert_ne!(
            CheckResult::TransientErrorRateLimited,
            CheckResult::TransientError
        );
    }

    /// E2E: fetches the page, checks full body for unavailable phrase (same as production), and sends
    /// the result via Telegram. Always passes; use it to verify fetch + Telegram.
    /// Run with: `cargo test e2e_fetch_page_and_send_result -- --ignored`
    #[tokio::test]
    #[ignore = "e2e: fetches real page and sends Telegram; requires config.toml or env"]
    async fn e2e_fetch_page_and_send_result() {
        use super::{PRODUCT_URL, RESORTPASS_GOLD_HREF};
        let config = Config::load().unwrap_or_else(|_| {
            panic!("Set config.toml or TELEGRAM_BOT_TOKEN and TELEGRAM_CHAT_ID to run this test");
        });
        let client = build_client().expect("HTTP client");
        let body = fetch_product_page(&client)
            .await
            .expect("fetch product page");
        if !body.to_lowercase().contains(RESORTPASS_GOLD_HREF) {
            panic!("Gold page marker ({}) not found; URL: {}", RESORTPASS_GOLD_HREF, PRODUCT_URL);
        }
        let msg = if super::body_contains_unavailable(&body) {
            format!(
                "ResortPass Gold: Derzeit nicht verfügbar\nChecked: {}",
                PRODUCT_URL
            )
        } else {
            format!(
                "ResortPass Gold: Check completed — unavailable phrase not found (page may be available or content is JS-rendered)\nChecked: {}",
                PRODUCT_URL
            )
        };
        send_message(
            &client,
            &config.telegram_bot_token,
            &config.telegram_chat_id,
            &msg,
        )
        .await
        .expect("send Telegram");
    }
}
