#!/usr/bin/env bash
# Copy release binary (and optional config) to server and run.
# Usage: ./deploy.sh [user@]host [aarch64]
# Example: ./deploy.sh user@host.example.com
# Example (Raspberry Pi / aarch64): ./deploy.sh pi@192.168.1.1 aarch64
# With no arguments: prompts for user@host and optionally for aarch64.

set -e
if [[ -z "${1:-}" ]]; then
    read -rp "Enter user@host (e.g. pi@192.168.1.1): " TARGET
    TARGET=$(printf '%s' "$TARGET" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')
    if [[ -z "$TARGET" ]]; then
        echo "Aborted: no target given."
        exit 1
    fi
    read -rp "Build for aarch64 (Raspberry Pi)? [y/N]: " arch_choice
    if [[ "${arch_choice,,}" == "y" || "${arch_choice,,}" == "yes" ]]; then
        ARCH="aarch64"
    else
        ARCH=""
    fi
else
    TARGET="$1"
    ARCH="${2:-}"
fi
[[ "$TARGET" == *"@"* ]] && REMOTE_USER="${TARGET%%@*}" || REMOTE_USER="pi"
REMOTE_DIR="/home/${REMOTE_USER}/europapark-jahreskarte-check"

# Build for host or aarch64 (Raspberry Pi). aarch64 requires 'cross' (Docker)
# so the TLS C lib (aws-lc-sys) can be built for the target.
if [[ "$ARCH" == "aarch64" ]]; then
    RUST_TARGET="aarch64-unknown-linux-gnu"
    PATH="${HOME}/.cargo/bin:${PATH:-}"
    if ! command -v cross &>/dev/null; then
        echo "For aarch64 (Raspberry Pi) you need 'cross'. Install and run:"
        echo "  cargo install cross"
        echo "  ./deploy.sh $TARGET aarch64"
        exit 1
    fi
    cross build --release --target "$RUST_TARGET"
    BINARY="target/$RUST_TARGET/release/europapark-jahreskarte-check"
else
    cargo build --release
    BINARY="target/release/europapark-jahreskarte-check"
fi

# Create directory on server, copy binary, config (if present), and systemd unit
ssh "$TARGET" "mkdir -p $REMOTE_DIR"
scp "$BINARY" "$TARGET:$REMOTE_DIR/europapark-jahreskarte-check"
[ -f config.toml ] && scp config.toml "$TARGET:$REMOTE_DIR/"
[ -f europapark-checker.service ] && scp europapark-checker.service "$TARGET:$REMOTE_DIR/"

echo "Deployed to $TARGET:$REMOTE_DIR"
echo ""
echo "Run once (foreground):"
echo "  ssh $TARGET \"cd $REMOTE_DIR && ./europapark-jahreskarte-check\""
echo ""
echo "Install and start as systemd service:"
echo "  ssh $TARGET \"sudo cp $REMOTE_DIR/europapark-checker.service /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now europapark-checker\""
