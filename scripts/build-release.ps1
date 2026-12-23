$ErrorActionPreference = 'Stop'

Write-Host "1/4 Running svelte-check..." -ForegroundColor Cyan
Set-Location D:\Projects\Volna
npm run check
if ($LASTEXITCODE -ne 0) { throw "svelte-check failed" }

Write-Host "2/4 Building Volna (npx tauri build --no-bundle, enforces custom-protocol)..." -ForegroundColor Cyan
npx tauri build --no-bundle
if ($LASTEXITCODE -ne 0) { throw "tauri build failed" }

Write-Host "3/4 Verifying embedded dist bundle inside volna.exe..." -ForegroundColor Cyan
$indexHtml = Get-Content D:\Projects\Volna\dist\index.html -Raw
$jsMatch = [regex]::Match($indexHtml, 'assets/(index-[A-Za-z0-9_-]+\.js)')
if (-not $jsMatch.Success) { throw "Could not find JS bundle name in dist/index.html" }
$bundleName = $jsMatch.Groups[1].Value
$exeBytes = [System.IO.File]::ReadAllBytes("D:\Projects\Volna\src-tauri\target\release\volna.exe")
$exeText = [System.Text.Encoding]::ASCII.GetString($exeBytes)
if (-not $exeText.Contains($bundleName)) {
  throw "FATAL: volna.exe does NOT contain embedded $bundleName (dev localhost build detected!)"
}
Write-Host "OK: volna.exe embeds $bundleName" -ForegroundColor Green

Write-Host "4/4 Building Volna-Setup.exe (with custom-protocol)..." -ForegroundColor Cyan
Set-Location D:\Projects\Volna\installer\src-tauri
cargo build --release --features tauri/custom-protocol
if ($LASTEXITCODE -ne 0) { throw "installer build failed" }

Get-Item D:\Projects\Volna\src-tauri\target\release\volna.exe, D:\Projects\Volna\installer\src-tauri\target\release\volna-setup.exe |
  Select-Object Name, Length, LastWriteTime
