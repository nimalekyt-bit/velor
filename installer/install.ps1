param(
    [string]$SourceDir = "$PSScriptRoot\..\target\release",
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\Velor",
    [switch]$Autostart
)

$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot\.."

$binaries = @("velor.exe", "velor-watchdog.exe", "velor-updater.exe")
foreach ($bin in $binaries) {
    $src = Join-Path $SourceDir $bin
    if (-not (Test-Path $src)) {
        Write-Error "Missing binary: $src. Run 'cargo build --release --workspace' first."
    }
}

Write-Host "Stopping any running Velor instance..." -ForegroundColor Cyan
Get-Process -Name "velor", "velor-watchdog" -ErrorAction SilentlyContinue | Stop-Process -Force

Write-Host "Installing Velor to $InstallDir ..." -ForegroundColor Cyan
New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
foreach ($bin in $binaries) {
    Copy-Item -Path (Join-Path $SourceDir $bin) -Destination (Join-Path $InstallDir $bin) -Force
}

$assetsSrc = Join-Path $root "assets"
$assetsDst = Join-Path $InstallDir "assets"
if (Test-Path $assetsSrc) {
    if (Test-Path $assetsDst) { Remove-Item -Path $assetsDst -Recurse -Force }
    Copy-Item -Path $assetsSrc -Destination $assetsDst -Recurse -Force
}

$startMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$shortcutPath = Join-Path $startMenu "Velor.lnk"
$wsh = New-Object -ComObject WScript.Shell
$lnk = $wsh.CreateShortcut($shortcutPath)
$lnk.TargetPath = Join-Path $InstallDir "velor.exe"
$lnk.WorkingDirectory = $InstallDir
$lnk.Description = "Velor native macOS-grade desktop shell"
$lnk.Save()

if ($Autostart) {
    $runKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
    $exeCmd = "`"$(Join-Path $InstallDir 'velor.exe')`""
    Set-ItemProperty -Path $runKey -Name "Velor" -Value $exeCmd
    Write-Host "Registered autostart entry for Velor." -ForegroundColor Green
}

Write-Host "Velor installed successfully at $InstallDir" -ForegroundColor Green
