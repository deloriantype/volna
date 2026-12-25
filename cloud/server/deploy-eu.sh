#!/usr/bin/env bash
set -euo pipefail

# One-shot installer for Volna Cloud EU main server (Debian 12 / Ubuntu 24.04)
# Domain: eu.volnamusic.online + volnamusic.online

DOMAIN_EU="${DOMAIN_EU:-eu.volnamusic.online}"
DOMAIN_ROOT="${DOMAIN_ROOT:-volnamusic.online}"
APP_DIR="/opt/volna-cloud"

echo "==> Installing system dependencies + Caddy + sqlite3..."
apt-get update -y
apt-get install -y curl unzip ca-certificates gnupg sqlite3 debian-keyring debian-archive-keyring apt-transport-https

if ! command -v caddy >/dev/null 2>&1; then
  curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/gpg.key' | gpg --dearmor -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
  curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt' | tee /etc/apt/sources.list.d/caddy-stable.list >/dev/null
  apt-get update -y
  apt-get install -y caddy
fi

if ! command -v bun >/dev/null 2>&1 && [ ! -x /root/.bun/bin/bun ]; then
  echo "==> Installing Bun..."
  curl -fsSL https://bun.sh/install | bash
fi
BUN_BIN="/root/.bun/bin/bun"

mkdir -p "$APP_DIR/data" /var/backups/volna-cloud

if [ ! -f "$APP_DIR/.env" ] && [ -f "$APP_DIR/server/.env.example" ]; then
  cp "$APP_DIR/server/.env.example" "$APP_DIR/.env"
  chmod 600 "$APP_DIR/.env"
  echo "!!! Created $APP_DIR/.env — edit it and fill in JWT_SECRET, ADMIN_SECRET, TELEGRAM_BOT_TOKEN, DISCORD_CLIENT_SECRET !!!"
fi

echo "==> Writing systemd service /etc/systemd/system/volna-cloud.service..."
cat >/etc/systemd/system/volna-cloud.service <<EOF
[Unit]
Description=Volna Cloud (Bun + SQLite + WebSockets)
After=network.target

[Service]
Type=simple
WorkingDirectory=$APP_DIR
EnvironmentFile=$APP_DIR/.env
ExecStart=$BUN_BIN run $APP_DIR/server/index.ts
Restart=always
RestartSec=2
LimitNOFILE=65535

[Install]
WantedBy=multi-user.target
EOF

echo "==> Writing /etc/caddy/Caddyfile..."
cat >/etc/caddy/Caddyfile <<EOF
$DOMAIN_EU, $DOMAIN_ROOT {
    encode zstd gzip
    reverse_proxy 127.0.0.1:8787
}
EOF

echo "==> Setting up daily SQLite backup cron (keeps 7 days)..."
cat >/etc/cron.daily/volna-cloud-backup <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
DB="/opt/volna-cloud/data/volna.sqlite"
OUT="/var/backups/volna-cloud/volna-$(date +%F).sqlite"
if [ -f "$DB" ]; then
  sqlite3 "$DB" ".backup '$OUT'"
  find /var/backups/volna-cloud -name "volna-*.sqlite" -mtime +7 -delete
fi
EOF
chmod +x /etc/cron.daily/volna-cloud-backup

systemctl daemon-reload
systemctl enable --now volna-cloud
systemctl reload caddy || systemctl restart caddy

echo "==> Done! Checking local health..."
sleep 2
curl -fsS http://127.0.0.1:8787/health && echo ""
echo "Status: systemctl status volna-cloud --no-pager"
