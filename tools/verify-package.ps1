param([Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
$dist = Join-Path $PSScriptRoot '../dist'
$zip = Join-Path $dist "velor-v$Version-windows-x64.zip"
$setup = Join-Path $dist "velor-setup-v$Version-x64.exe"
$manifest = Get-Content (Join-Path $dist 'manifest.json') -Raw | ConvertFrom-Json
if ($manifest.version -ne $Version -or $manifest.files.Count -ne 4) { throw 'Invalid release manifest' }
if ((Get-Item $setup).VersionInfo.FileVersionRaw.ToString() -ne "$Version.0") { throw 'Installer version mismatch' }
$archive = [IO.Compression.ZipFile]::OpenRead($zip)
try {
    $expected = @{'portable.flag' = (Get-FileHash -InputStream ([IO.MemoryStream]::new())).Hash}
    foreach ($entry in $manifest.files) { $expected[$entry.relative_path] = $entry.sha256_hex }
    $assets = (Resolve-Path "$PSScriptRoot/../assets").Path
    foreach ($file in Get-ChildItem $assets -Recurse -File) {
        $name = 'assets/' + [IO.Path]::GetRelativePath($assets,$file.FullName).Replace('\','/')
        $expected[$name] = (Get-FileHash -LiteralPath $file.FullName).Hash
    }
    foreach ($entry in $archive.Entries) {
        if (!$entry.Name) {continue}
        $key = $entry.FullName.Replace('\','/')
        if (!$expected.ContainsKey($key)) {throw "Unexpected ZIP item $key"}
        $stream = $entry.Open()
        try {
            if ((Get-FileHash -InputStream $stream).Hash -ne $expected[$key]) {throw "Checksum mismatch $key"}
        } finally { $stream.Dispose() }
        $expected.Remove($key)
    }
    if ($expected.Count) {throw "Missing ZIP items: $($expected.Keys)"}
} finally { $archive.Dispose() }
Get-FileHash $setup,$zip | ForEach-Object {"$($_.Hash)  $([IO.Path]::GetFileName($_.Path))"} |
    Set-Content (Join-Path $dist "SHA256-v$Version.txt") -Encoding ascii
