#!/usr/bin/env bash
set -euo pipefail

# One-shot installer for Volna Cloud RU Reverse Proxy (Debian 12 / Ubuntu 24.04)
# Proxies ru.volnamusic.online -> https://eu.volnamusic.online (HTTP + WebSockets)

DOMAIN_RU="${DOMAIN_RU:-ru.volnamusic.online}"
UPSTREAM_EU="${UPSTREAM_EU:-https://eu.volnamusic.online}"

echo "==> Installing Caddy..."
apt-get update -y
apt-get install -y curl ca-certificates gnupg debian-keyring debian-archive-keyring apt-transport-https

if ! command -v caddy >/dev/null 2>&1; then
  curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/gpg.key' | gpg --dearmor -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
  curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt' | tee /etc/apt/sources.list.d/caddy-stable.list >/dev/null
  apt-get update -y
  apt-get install -y caddy
fi

echo "==> Writing /etc/caddy/Caddyfile..."
cat >/etc/caddy/Caddyfile <<EOF
$DOMAIN_RU {
    encode zstd gzip
    reverse_proxy $UPSTREAM_EU {
        header_up Host {upstream_hostport}
        header_up X-Real-IP {remote_host}
        header_up X-Forwarded-For {remote_host}
        transport http {
            dial_timeout 10s
            response_header_timeout 30s
        }
    }
}
EOF

systemctl enable --now caddy
systemctl reload caddy || systemctl restart caddy

echo "==> Done! RU proxy for $DOMAIN_RU -> $UPSTREAM_EU is active."
