[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$project = Join-Path $root 'gui/EZCatch.Wpf/EZCatch.Wpf.csproj'
$release = Join-Path $root 'artifacts/release'

dotnet publish $project -c Release -r win-x64 --self-contained true `
    -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:DebugType=None -o $release
if ($LASTEXITCODE -ne 0) {
    throw "dotnet publish terminó con el código $LASTEXITCODE."
}

$exe = Join-Path $release 'EZCatch.exe'
$dictionary = Join-Path $release 'dictionary.json'
$notices = Join-Path $release 'THIRD-PARTY-NOTICES.txt'
$zip = Join-Path $release 'EZCatch-win-x64.zip'
Copy-Item -LiteralPath (Join-Path $root 'dictionary/dictionary.json') -Destination $dictionary -Force
Copy-Item -LiteralPath (Join-Path $root 'THIRD-PARTY-NOTICES.txt') -Destination $notices -Force
Compress-Archive -LiteralPath @($exe, $dictionary, $notices) -DestinationPath $zip -CompressionLevel Optimal -Force

$checksums = foreach ($file in @($zip, $exe, $dictionary, $notices)) {
    $hash = Get-FileHash -LiteralPath $file -Algorithm SHA256
    '{0}  {1}' -f $hash.Hash.ToLowerInvariant(), [IO.Path]::GetFileName($file)
}
$checksums | Set-Content -LiteralPath (Join-Path $release 'SHA256SUMS.txt') -Encoding ascii
Write-Output $release
