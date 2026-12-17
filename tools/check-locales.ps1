param(
    [string]$LocalesDir = "$PSScriptRoot\..\assets\locales",
    [string]$Reference = "en.ftl"
)

$ErrorActionPreference = "Stop"

function Get-FtlKeys {
    param([string]$Path)
    $keys = New-Object System.Collections.Generic.HashSet[string]
    foreach ($line in Get-Content -Path $Path -Encoding UTF8) {
        if ($line -match '^\s*([a-zA-Z0-9_-]+)\s*=') {
            [void]$keys.Add($matches[1])
        }
    }
    return $keys
}

$refPath = Join-Path $LocalesDir $Reference
if (-not (Test-Path $refPath)) {
    throw "Reference locale file not found: $refPath"
}

$refKeys = Get-FtlKeys -Path $refPath
$failed = $false

foreach ($file in Get-ChildItem -Path $LocalesDir -Filter "*.ftl") {
    $keys = Get-FtlKeys -Path $file.FullName
    $missing = @($refKeys | Where-Object { -not $keys.Contains($_) })
    $extra = @($keys | Where-Object { -not $refKeys.Contains($_) })
    if ($missing.Count -gt 0 -or $extra.Count -gt 0) {
        Write-Host "Locale mismatch in $($file.Name):" -ForegroundColor Red
        if ($missing.Count -gt 0) { Write-Host "  Missing: $($missing -join ', ')" }
        if ($extra.Count -gt 0)   { Write-Host "  Extra:   $($extra -join ', ')" }
        $failed = $true
    } else {
        Write-Host "Locale OK: $($file.Name) ($($keys.Count) keys)" -ForegroundColor Green
    }
}

if ($failed) { exit 1 }
