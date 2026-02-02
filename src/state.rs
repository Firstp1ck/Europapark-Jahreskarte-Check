//! Persisted state: last known availability. Used to send Telegram only on transition unavailable → available.

use std::path::Path;

/// Persisted state stored in a JSON file.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct State {
    /// Last known availability (true = available, false = unavailable).
    /// `None` means never successfully checked (first run).
    #[serde(default)]
    pub last_available: Option<bool>,
    /// ISO8601 timestamp of last successful check (for logging only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_checked: Option<String>,
}

impl State {
    /// Load state from disk. Missing or invalid file returns default state.
    ///
    /// # Inputs
    /// - `path`: Path to the state JSON file.
    ///
    /// # Output
    /// - `State` (default if file missing or invalid).
    #[must_use]
    pub fn load(path: &Path) -> Self {
        let Ok(content) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&content).unwrap_or_default()
    }

    /// Save state to disk. Creates parent directory if needed.
    ///
    /// # Inputs
    /// - `path`: Path to the state JSON file.
    ///
    /// # Errors
    /// Returns IO error if write or directory creation fails.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(path, content)
    }

    /// Whether we should send a notification: last known was unavailable and current is available.
    /// On first run (no prior state) we never notify, so we only notify on a confirmed transition.
    #[must_use]
    pub fn should_notify(&self, now_available: bool) -> bool {
        now_available && self.last_available == Some(false)
    }

    /// Update state after a successful check. Caller should then call `save`.
    pub fn set_checked(&mut self, available: bool) {
        self.last_available = Some(available);
        self.last_checked = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs().to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::State;
    use std::path::Path;

    #[test]
    fn load_missing_path_returns_default() {
        let s = State::load(Path::new("/nonexistent/path/state.json"));
        assert!(s.last_available.is_none());
        assert!(s.last_checked.is_none());
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("state.json");
        let s = State {
            last_available: Some(true),
            last_checked: Some("12345".to_string()),
        };
        s.save(&path).expect("save");
        let loaded = State::load(&path);
        assert_eq!(loaded.last_available, s.last_available);
        assert_eq!(loaded.last_checked, s.last_checked);
    }
}
