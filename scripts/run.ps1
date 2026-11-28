[CmdletBinding()]
param(
    [Parameter(Mandatory)] [uri] $ReleaseUrl,
    [Parameter(Mandatory)] [ValidatePattern('^[A-Fa-f0-9]{64}$')] [string] $Sha256,
    [switch] $Yes
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'release.ps1')
Confirm-EZCatchRelease -Uri $ReleaseUrl -Sha256 $Sha256 -Yes:$Yes

$session = Join-Path ([IO.Path]::GetTempPath()) ('EZCatch-run-' + [guid]::NewGuid().ToString('N'))
$null = [IO.Directory]::CreateDirectory($session)
$executable = Join-Path $session 'EZCatch.exe'
try {
    Get-VerifiedEZCatch -Uri $ReleaseUrl -Sha256 $Sha256 -Output $executable
    $process = Start-Process -FilePath $executable -WorkingDirectory $session -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "EZCatch salió con código $($process.ExitCode)." }
}
finally {
    if ([IO.File]::Exists($executable)) { [IO.File]::Delete($executable) }
    [IO.Directory]::Delete($session)
}
