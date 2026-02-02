//! Configuration loading from environment variables and optional config file.
//!
//! Environment variables (take precedence over file):
//! - `TELEGRAM_BOT_TOKEN`: Bot token from @`BotFather` (required).
//! - `TELEGRAM_CHAT_ID`: Chat ID to send notifications to (required).
//! - `CHECK_INTERVAL_SECS`: Seconds between availability checks (default: 600).
//! - `STATE_FILE`: Path to state JSON file (optional).
//! - `LOG_LEVEL`: Log level, e.g. `info`, `debug` (optional).
//! - `NOTIFY_ON_START`: If set to `1` or `true`, send a message when the daemon starts (optional).

use std::path::PathBuf;

/// Runtime configuration for the availability checker.
#[derive(Clone, Debug)]
pub struct Config {
    /// Telegram Bot API token.
    pub telegram_bot_token: String,
    /// Telegram chat ID to send notifications to.
    pub telegram_chat_id: String,
    /// Seconds to wait between availability checks.
    pub check_interval_secs: u64,
    /// Path to the state file (last known availability).
    pub state_file: PathBuf,
    /// If true, send a "checker started" message on first run.
    pub notify_on_start: bool,
}

/// File-based config (e.g. config.toml). Env vars override these.
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct FileConfig {
    telegram_bot_token: Option<String>,
    telegram_chat_id: Option<String>,
    check_interval_secs: Option<u64>,
    state_file: Option<PathBuf>,
    notify_on_start: Option<bool>,
}

impl Config {
    /// Default check interval in seconds (10 minutes).
    pub const DEFAULT_CHECK_INTERVAL_SECS: u64 = 600;

    /// Load configuration from environment and optional config file.
    ///
    /// # Errors
    /// Returns an error if required env vars are missing or invalid.
    pub fn load() -> Result<Self, ConfigError> {
        let file_config = Self::load_file_config();
        let telegram_bot_token = std::env::var("TELEGRAM_BOT_TOKEN")
            .ok()
            .or_else(|| file_config.telegram_bot_token.clone())
            .filter(|s| !s.is_empty())
            .ok_or(ConfigError::MissingTelegramToken)?;
        let telegram_chat_id = std::env::var("TELEGRAM_CHAT_ID")
            .ok()
            .or_else(|| file_config.telegram_chat_id.clone())
            .filter(|s| !s.is_empty())
            .ok_or(ConfigError::MissingTelegramChatId)?;
        let check_interval_secs = std::env::var("CHECK_INTERVAL_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .or(file_config.check_interval_secs)
            .unwrap_or(Self::DEFAULT_CHECK_INTERVAL_SECS);
        let state_file = std::env::var("STATE_FILE")
            .ok()
            .map(PathBuf::from)
            .or_else(|| file_config.state_file.clone())
            .unwrap_or_else(Self::default_state_path);
        let notify_on_start = std::env::var("NOTIFY_ON_START")
            .ok()
            .map(|s| s == "1" || s.eq_ignore_ascii_case("true"))
            .or(file_config.notify_on_start)
            .unwrap_or(false);
        Ok(Self {
            telegram_bot_token,
            telegram_chat_id,
            check_interval_secs,
            state_file,
            notify_on_start,
        })
    }

    fn load_file_config() -> FileConfig {
        let paths = ["config.toml", "europapark-jahreskarte-check.toml"];
        for path in paths {
            if let Ok(content) = std::fs::read_to_string(path) {
                if let Ok(cfg) = toml::from_str::<FileConfig>(&content) {
                    return cfg;
                }
            }
        }
        FileConfig::default()
    }

    fn default_state_path() -> PathBuf {
        dirs::state_dir().or_else(dirs::data_local_dir).map_or_else(
            || PathBuf::from("state.json"),
            |p| p.join("europapark-jahreskarte-check").join("state.json"),
        )
    }
}

/// Configuration loading errors.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("TELEGRAM_BOT_TOKEN is missing or empty")]
    MissingTelegramToken,
    #[error("TELEGRAM_CHAT_ID is missing or empty")]
    MissingTelegramChatId,
}
