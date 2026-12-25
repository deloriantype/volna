# Helper script to safely upload TELEGRAM_BOT_TOKEN and DISCORD_CLIENT_SECRET
# to /opt/volna-cloud/.env on the EU server (91.186.214.184), restart volna-cloud,
# and automatically register the Telegram webhook on https://eu.volnamusic.online/webhook/telegram.

$ErrorActionPreference = 'Continue'
$euHost = 'root@91.186.214.184'

Write-Host "=== Volna Cloud Secrets Setup ===" -ForegroundColor Cyan
Write-Host "Leave any field empty and press Enter to skip it."
Write-Host ""

$tgRaw = Read-Host "1) Paste TELEGRAM_BOT_TOKEN (from @BotFather for @volna_connectbot)"
$tgToken = if ($null -ne $tgRaw) { $tgRaw.Trim() } else { '' }

$dcRaw = Read-Host "2) Paste DISCORD_CLIENT_SECRET (from Discord Developer Portal -> OAuth2)"
$dcSecret = if ($null -ne $dcRaw) { $dcRaw.Trim() } else { '' }

if ([string]::IsNullOrWhiteSpace($tgToken) -and [string]::IsNullOrWhiteSpace($dcSecret)) {
    Write-Host "Nothing entered. Exiting." -ForegroundColor Yellow
    exit 0
}

$tgB64 = [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($tgToken))
$dcB64 = [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($dcSecret))

$remoteScript = @"
set -euo pipefail
ENV_FILE="/opt/volna-cloud/.env"
TG_TOKEN=`$(printf '%s' '$tgB64' | base64 -d)
DC_SECRET=`$(printf '%s' '$dcB64' | base64 -d)

upsert_env() {
  local key="`$1"
  local val="`$2"
  if grep -q "^`$key=" "`$ENV_FILE"; then
    python3 -c "import sys; p,k,v=sys.argv[1:4]; lines=open(p).read().splitlines(); out=[f'{k}={v}' if l.startswith(k+'=') else l for l in lines]; open(p,'w').write('\n'.join(out)+'\n')" "`$ENV_FILE" "`$key" "`$val"
  else
    printf '%s=%s\n' "`$key" "`$val" >> "`$ENV_FILE"
  fi
}

if [ -n "`$TG_TOKEN" ]; then
  upsert_env "TELEGRAM_BOT_TOKEN" "`$TG_TOKEN"
  CUR_WH=`$(grep -E '^TELEGRAM_WEBHOOK_SECRET=' "`$ENV_FILE" | head -n1 | cut -d= -f2- || true)
  if [ -z "`$CUR_WH" ]; then
    CUR_WH=`$(openssl rand -hex 24)
    upsert_env "TELEGRAM_WEBHOOK_SECRET" "`$CUR_WH"
  fi
fi

if [ -n "`$DC_SECRET" ]; then
  upsert_env "DISCORD_CLIENT_SECRET" "`$DC_SECRET"
fi

systemctl restart volna-cloud
sleep 2
echo "SERVICE=`$(systemctl is-active volna-cloud)"

if [ -n "`$TG_TOKEN" ]; then
  CUR_WH=`$(grep -E '^TELEGRAM_WEBHOOK_SECRET=' "`$ENV_FILE" | head -n1 | cut -d= -f2-)
  echo "=== Setting Telegram webhook ==="
  curl -sS -X POST "https://api.telegram.org/bot`${TG_TOKEN}/setWebhook" \
    --data-urlencode "url=https://eu.volnamusic.online/webhook/telegram" \
    --data-urlencode "secret_token=`${CUR_WH}"
  echo ""
fi

echo "=== Health check ==="
curl -fsS https://eu.volnamusic.online/health
echo ""
"@

$remoteScript = $remoteScript -replace "`r`n", "`n"
$remoteScript | & ssh -o BatchMode=yes $euHost "bash -s"
$ec = $LASTEXITCODE
if ($ec -ne 0) {
    Write-Host "FAILED with exit code $ec" -ForegroundColor Red
    exit $ec
}
Write-Host "Done! Secrets updated and volna-cloud restarted." -ForegroundColor Green
