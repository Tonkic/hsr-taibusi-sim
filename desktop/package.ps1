# Package the exact NSIS payload, not the entire Cargo output directory.
param([Parameter(Mandatory)][string]$Destination)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$Destination = [IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $Destination) { throw 'Use a new output directory.' }
$config = Get-Content -Raw -Encoding utf8 "$PSScriptRoot/tauri.conf.json" | ConvertFrom-Json
$version = $config.version
if ($version -notmatch '^\d+\.\d+\.\d+(-(dev|rc)\.\d+(\.\d+)?)?$') { throw 'Invalid Windows build version.' }
$manifest = Get-Content -Raw -Encoding utf8 "$PSScriptRoot/Cargo.toml"
if ($manifest -notmatch ('(?m)^version = "' + [regex]::Escape($version) + '"\s*$')) { throw 'Cargo and Tauri versions differ.' }
$prefix = "HSR-Taibusi-Sim_${version}_x64"
$setup = Get-Item -LiteralPath "$PSScriptRoot/target/release/bundle/nsis/$($config.productName)_${version}_x64-setup.exe"
$seven = Get-Command 7z.exe -ErrorAction SilentlyContinue
if (!$seven) { $seven = Get-Command "$env:ProgramFiles/7-Zip/7z.exe" }
$temp = Join-Path ([IO.Path]::GetTempPath()) ('taibusi-' + [guid]::NewGuid())
$expanded = Join-Path $temp 'installer'
$portable = Join-Path $temp 'portable'
New-Item -ItemType Directory $portable | Out-Null
try {
    & $seven.Source x -y "-o$expanded" $setup.FullName | Out-Null
    if ($LASTEXITCODE) { throw 'NSIS extraction failed.' }
    $expected = @('star-server.exe','DESKTOP-NOTICES.txt','MODEL4-NOTICES.txt','THIRD-PARTY-NOTICES.txt','dist/index.html')
    $stage = Join-Path $PSScriptRoot 'stage/runtime'
    foreach ($asset in Get-ChildItem -LiteralPath "$stage/dist/assets" -Force) {
        if ($asset.PSIsContainer -or $asset.LinkType -or $asset.Name -notmatch '^(?:(?:index|workshop)-[\w-]+\.(?:js|css)|dossier-text\.json)$') { throw 'Unexpected production asset.' }
        $expected += "dist/assets/$($asset.Name)"
    }
    $runtime = Join-Path $expanded 'runtime'
    $actual = @(Get-ChildItem -LiteralPath $runtime -Force -Recurse -File | ForEach-Object { $_.FullName.Substring($runtime.Length+1).Replace('\','/') })
    if (Compare-Object $expected $actual) { throw 'Unexpected NSIS runtime files.' }
    foreach ($file in $expected) {
        if ((Get-FileHash -LiteralPath "$runtime/$file").Hash -ne (Get-FileHash -LiteralPath "$stage/$file").Hash) { throw "NSIS content mismatch: $file" }
    }
    if ((Get-Item -LiteralPath "$expanded/taibusi.exe").Length -lt 1MB) { throw 'Missing desktop application.' }
    Move-Item -LiteralPath "$expanded/taibusi.exe",$runtime -Destination $portable
    New-Item -ItemType Directory -Path $Destination | Out-Null
    $installer = Join-Path $Destination "$prefix-setup.exe"
    $zip = Join-Path $Destination "$prefix-portable.zip"
    Copy-Item -LiteralPath $setup.FullName -Destination $installer
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($portable, $zip)
    & $seven.Source t $zip | Out-Null
    if ($LASTEXITCODE) { throw 'Portable ZIP verification failed.' }
    $sums = foreach ($file in $installer,$zip) {
        (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() + '  ' + [IO.Path]::GetFileName($file)
    }
    [IO.File]::WriteAllText("$Destination/SHA256SUMS.txt", ($sums -join "`n") + "`n", [Text.Encoding]::ASCII)
    $sums
} finally {
    Remove-Item -LiteralPath $temp -Recurse -Force
}
