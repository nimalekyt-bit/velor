$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot\.."
Set-Location $root
cargo test -p velor-tests --test visual_warp
exit $LASTEXITCODE
