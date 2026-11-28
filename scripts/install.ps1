[CmdletBinding()]
param(
    [Parameter(Mandatory)] [uri] $ReleaseUrl,
    [Parameter(Mandatory)] [ValidatePattern('^[A-Fa-f0-9]{64}$')] [string] $Sha256,
    [string] $Destination,
    [switch] $Launch,
    [switch] $Yes
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'release.ps1')

$desktop = [Environment]::GetFolderPath([Environment+SpecialFolder]::DesktopDirectory)
if (-not $Destination) {
    if (-not $desktop) { $Destination = Read-Host 'Escribe una carpeta para instalar EZCatch' }
    else { $Destination = Join-Path $desktop 'EZCatch' }
}
if (-not $Destination) { throw 'Falta la carpeta de instalación.' }
$Destination = [IO.Path]::GetFullPath($Destination)
Write-Host "Carpeta de instalación: $Destination"
Confirm-EZCatchRelease -Uri $ReleaseUrl -Sha256 $Sha256 -Yes:$Yes

$null = [IO.Directory]::CreateDirectory($Destination)
$executable = Join-Path $Destination 'EZCatch.exe'
$pending = Join-Path $Destination ('.EZCatch-' + [guid]::NewGuid().ToString('N') + '.download')
try {
    Get-VerifiedEZCatch -Uri $ReleaseUrl -Sha256 $Sha256 -Output $pending
    if ([IO.File]::Exists($executable)) {
        [IO.File]::Replace($pending, $executable, $null)
    }
    else { [IO.File]::Move($pending, $executable) }
    Write-Host "EZCatch instalado en $executable"
    if ($Launch) { Start-Process -FilePath $executable -WorkingDirectory $Destination }
}
finally {
    if ([IO.File]::Exists($pending)) { [IO.File]::Delete($pending) }
}
