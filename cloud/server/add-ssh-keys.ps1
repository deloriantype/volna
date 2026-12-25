# Helper script to install ~/.ssh/id_ed25519.pub onto both Volna VPS servers
# Avoids Windows OpenSSH hidden-paste bugs by reading the password visibly and trimming whitespace.

$ErrorActionPreference = 'Continue'

$pubKeyPath = Join-Path $env:USERPROFILE '.ssh\id_ed25519.pub'
if (-not (Test-Path $pubKeyPath)) {
    Write-Host "ERROR: Public key not found at $pubKeyPath" -ForegroundColor Red
    exit 1
}
$pubKey = (Get-Content -Raw $pubKeyPath).Trim()
if ([string]::IsNullOrWhiteSpace($pubKey)) {
    Write-Host "ERROR: Public key file is empty: $pubKeyPath" -ForegroundColor Red
    exit 1
}

$servers = @(
    @{ Name = 'EU (Amsterdam, eu.volnamusic.online)'; IP = '91.186.214.184' },
    @{ Name = 'RU (Moscow, ru.volnamusic.online)';    IP = '104.128.137.170' }
)

foreach ($srv in $servers) {
    $ip = $srv.IP
    $name = $srv.Name
    Write-Host ""
    Write-Host "=== $name [$ip] ===" -ForegroundColor Cyan

    # Skip if key auth already works
    $check = & ssh -o BatchMode=yes -o StrictHostKeyChecking=accept-new -o ConnectTimeout=5 "root@$ip" "echo OK" 2>$null
    if ($LASTEXITCODE -eq 0 -and ($check -match 'OK')) {
        Write-Host "OK - SSH key already works!" -ForegroundColor Green
        continue
    }

    $rawPw = Read-Host "Paste root password for $name ($ip) and press Enter (empty to skip)"
    $pw = if ($null -ne $rawPw) { $rawPw.Trim() } else { '' }
    if ([string]::IsNullOrWhiteSpace($pw)) {
        Write-Host "Skipped $ip." -ForegroundColor Yellow
        continue
    }

    $askpass = Join-Path $env:TEMP "volna-askpass-$([guid]::NewGuid().ToString('N')).cmd"
    $askpassBody = "@echo off`r`npowershell -NoProfile -Command `"[Console]::Write(`$env:VOLNA_TMP_PW)`"`r`n"
    [System.IO.File]::WriteAllText($askpass, $askpassBody, [System.Text.Encoding]::ASCII)

    $remoteCmd = "mkdir -p ~/.ssh && chmod 700 ~/.ssh && grep -qxF '$pubKey' ~/.ssh/authorized_keys 2>/dev/null || echo '$pubKey' >> ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys"

    try {
        $env:VOLNA_TMP_PW = $pw
        $env:SSH_ASKPASS = $askpass
        $env:SSH_ASKPASS_REQUIRE = 'force'
        $env:DISPLAY = '1'

        & ssh -o StrictHostKeyChecking=accept-new -o PubkeyAuthentication=no -o PreferredAuthentications=password -o NumberOfPasswordPrompts=1 -o ConnectTimeout=10 "root@$ip" $remoteCmd
        $sshExit = $LASTEXITCODE
    }
    finally {
        Remove-Item Env:\VOLNA_TMP_PW -ErrorAction SilentlyContinue
        Remove-Item Env:\SSH_ASKPASS -ErrorAction SilentlyContinue
        Remove-Item Env:\SSH_ASKPASS_REQUIRE -ErrorAction SilentlyContinue
        Remove-Item Env:\DISPLAY -ErrorAction SilentlyContinue
        Remove-Item $askpass -Force -ErrorAction SilentlyContinue
    }

    if ($sshExit -ne 0) {
        Write-Host "FAILED to install key on $ip (ssh exit code $sshExit). Check the password in FirstByte instruction." -ForegroundColor Red
        continue
    }

    # Verify key authentication works now
    $verify = & ssh -o BatchMode=yes -o StrictHostKeyChecking=accept-new -o ConnectTimeout=5 "root@$ip" "echo KEY_OK" 2>&1
    if ($LASTEXITCODE -eq 0 -and ($verify -match 'KEY_OK')) {
        Write-Host "OK - key installed and verified on $ip!" -ForegroundColor Green
    } else {
        Write-Host "FAILED verification on $ip : $verify" -ForegroundColor Red
    }
}

Write-Host ""
Write-Host "Done. If both servers say OK, tell the assistant 'gotovo'." -ForegroundColor Cyan
