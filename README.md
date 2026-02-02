# Europa-Park ResortPass Gold Checker

Checks the [ResortPass Gold](https://tickets.mackinternational.de/de/ticket/resortpass-gold) product page and sends a Telegram notification when it becomes available.

## Dependencies

- **Rust** (e.g. [rustup](https://rustup.rs))
- **Telegram**: Bot token and chat ID (see [config.toml.example](config.toml.example))

For **deploying to Raspberry Pi (aarch64)** from a PC:

- [Docker](https://docs.docker.com/get-docker/) (for `cross`)
- [cross](https://github.com/cross-rs/cross): `cargo install cross`

## Setup (local)

1. Clone the repo and go into the project directory.
2. Copy the example config and add your credentials:
   ```bash
   cp config.toml.example config.toml
   # Edit config.toml: set telegram_bot_token and telegram_chat_id (see comments there)
   ```
3. Build and run:
   ```bash
   cargo build --release
   RUST_LOG=info ./target/release/europapark-jahreskarte-check
   ```
   Or use env vars instead of `config.toml`: `TELEGRAM_BOT_TOKEN`, `TELEGRAM_CHAT_ID`.

## Setup (server via SSH)

1. **One-time on server**: Ensure SSH access as the deploy user (e.g. `pi@192.168.1.1`). No extra server deps if you deploy a binary.
2. **From your machine** (in the project dir):
   ```bash
   ./deploy.sh
   ```
   Enter `user@host` when prompted; answer `y` for aarch64 if the server is a Raspberry Pi. Or pass arguments:
   ```bash
   ./deploy.sh pi@192.168.1.1 aarch64
   ```
3. **On the server**: Put your real config there (e.g. copy `config.toml` with token/chat_id), then install and start the systemd service:
   ```bash
   ssh pi@192.168.1.1 "sudo cp /home/pi/europapark-jahreskarte-check/europapark-checker.service /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now europapark-checker"
   ```
   If your server user is not `pi`, edit `europapark-checker.service` (User and paths) before copying it, or use a matching `user@host` so `deploy.sh` uses the right paths.

## Testing

```bash
cargo fmt
cargo clippy --all-targets --all-features -- -D warnings
cargo test -- --test-threads=1
```

Optional: run the ignored e2e test (needs real config and network) to verify fetch + Telegram:

```bash
cargo test e2e_fetch_page_and_send_result -- --ignored
```

## Usage

- **Local**: Run `./target/release/europapark-jahreskarte-check`; it loops and checks every `check_interval_secs` (default 600). Notifications are sent only when availability changes from unavailable to available (not on first run).
- **Server**: After enabling the systemd unit, the service starts on boot and restarts on failure. Logs: `journalctl -u europapark-checker -f`.
- **Config**: `config.toml` in the working directory, or env vars `TELEGRAM_BOT_TOKEN`, `TELEGRAM_CHAT_ID`, `CHECK_INTERVAL_SECS`, `NOTIFY_ON_START`, `STATE_FILE`, `LOG_LEVEL`.
