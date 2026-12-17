$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot\.."
Set-Location $root

Write-Host "=== 1. Checking file size budget (Anti-Bloat Policy: max 500 lines) ===" -ForegroundColor Cyan
$oversized = @()
Get-ChildItem -Path "$root\apps", "$root\crates", "$root\tests" -Recurse -Filter "*.rs" | ForEach-Object {
    $lines = (Get-Content -Path $_.FullName | Measure-Object -Line).Lines
    if ($lines -gt 500) {
        $oversized += "$($_.FullName): $lines lines"
    }
}
if ($oversized.Count -gt 0) {
    Write-Host "Files exceeding 500 lines:" -ForegroundColor Red
    $oversized | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "All .rs files are within the 500-line limit." -ForegroundColor Green

Write-Host "=== 2. Checking locales ===" -ForegroundColor Cyan
$global:LASTEXITCODE = 0
& "$PSScriptRoot\check-locales.ps1"
if (-not $? -or $LASTEXITCODE -ne 0) { exit 1 }

Write-Host "=== 3. Checking rustfmt ===" -ForegroundColor Cyan
cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== 4. Running clippy ===" -ForegroundColor Cyan
cargo clippy --workspace --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== 5. Running workspace tests (unit + integration + shader + WARP) ===" -ForegroundColor Cyan
cargo test --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== ALL CHECKS PASSED ===" -ForegroundColor Green
