$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot\.."
Set-Location $root
cargo build --workspace --release
exit $LASTEXITCODE
