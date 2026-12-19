param(
    [string]$Version = "0.1.0",
    [string]$Channel = "stable",
    [switch]$SkipChecks
)

$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot\.."
Set-Location $root

if (-not $SkipChecks) {
    Write-Host "=== Running pre-release dev-check ===" -ForegroundColor Cyan
    & "$PSScriptRoot\dev-check.ps1"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

Write-Host "=== Building release binaries ===" -ForegroundColor Cyan
cargo build --release --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$stage = Join-Path $root "dist\stage"
if (Test-Path $stage) { Remove-Item -Path $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage -Force | Out-Null

$bins = @("velor.exe", "velor-watchdog.exe", "velor-updater.exe")
$entries = @()
foreach ($bin in $bins) {
    $src = Join-Path $root "target\release\$bin"
    $dst = Join-Path $stage $bin
    Copy-Item -Path $src -Destination $dst -Force
    $hash = (Get-FileHash -Path $dst -Algorithm SHA256).Hash.ToLowerInvariant()
    $size = (Get-Item $dst).Length
    $entries += @{
        relative_path = $bin
        sha256_hex    = $hash
        size_bytes    = $size
    }
}

Copy-Item -Path (Join-Path $root "assets") -Destination (Join-Path $stage "assets") -Recurse -Force

$manifest = @{
    schema_version = 1
    version        = $Version
    channel        = $Channel
    files          = $entries
}
$manifestPath = Join-Path $root "dist\manifest.json"
$manifest | ConvertTo-Json -Depth 4 | Set-Content -Path $manifestPath -Encoding UTF8

$zipPath = Join-Path $root "dist\velor-v$Version-windows-x64.zip"
if (Test-Path $zipPath) { Remove-Item -Path $zipPath -Force }
Compress-Archive -Path "$stage\*" -DestinationPath $zipPath -Force

$zipHash = (Get-FileHash -Path $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Host "Release archive ready: $zipPath" -ForegroundColor Green
Write-Host "Archive SHA-256: $zipHash" -ForegroundColor Green
Write-Host "Manifest ready: $manifestPath" -ForegroundColor Green

$isccCandidates = @(
    (Get-Command iscc -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
)
$iscc = $isccCandidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if ($iscc) {
    Write-Host "=== Compiling Inno Setup installer ===" -ForegroundColor Cyan
    & $iscc "/DAppVersion=$Version" (Join-Path $root "installer\velor-setup.iss")
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $setupPath = Join-Path $root "dist\velor-setup-v$Version-x64.exe"
    if (Test-Path $setupPath) {
        $setupHash = (Get-FileHash -Path $setupPath -Algorithm SHA256).Hash.ToUpperInvariant()
        Write-Host "Installer ready: $setupPath" -ForegroundColor Green
        Write-Host "Installer SHA-256: $setupHash" -ForegroundColor Green
    }
} else {
    Write-Host "Inno Setup (ISCC.exe) not found — skipped .exe installer build." -ForegroundColor Yellow
}
