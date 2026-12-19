param(
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\Velor"
)

$ErrorActionPreference = "Stop"

Write-Host "Stopping Velor processes..." -ForegroundColor Cyan
Get-Process -Name "velor" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300

$watchdog = Join-Path $InstallDir "velor-watchdog.exe"
if (Test-Path $watchdog) {
    Write-Host "Restoring Windows taskbar and work area via velor-watchdog..." -ForegroundColor Cyan
    & $watchdog --restore-now
} else {
    Write-Host "Watchdog not found; restoring Shell_TrayWnd directly..." -ForegroundColor Yellow
    Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class VelorRestore { [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string n); [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd); }'
    $tray = [VelorRestore]::FindWindow("Shell_TrayWnd", $null)
    if ($tray -ne [IntPtr]::Zero) { [void][VelorRestore]::ShowWindow($tray, 5) }
    $sec = [VelorRestore]::FindWindow("Shell_SecondaryTrayWnd", $null)
    if ($sec -ne [IntPtr]::Zero) { [void][VelorRestore]::ShowWindow($sec, 5) }
}

Get-Process -Name "velor-watchdog" -ErrorAction SilentlyContinue | Stop-Process -Force

$runKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
if (Get-ItemProperty -Path $runKey -Name "Velor" -ErrorAction SilentlyContinue) {
    Remove-ItemProperty -Path $runKey -Name "Velor"
    Write-Host "Removed autostart registry entry." -ForegroundColor Green
}

$shortcutPath = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Velor.lnk"
if (Test-Path $shortcutPath) {
    Remove-Item -Path $shortcutPath -Force
}

if (Test-Path $InstallDir) {
    Remove-Item -Path $InstallDir -Recurse -Force
    Write-Host "Removed $InstallDir" -ForegroundColor Green
}

Write-Host "Velor uninstalled cleanly and Windows taskbar restored." -ForegroundColor Green
