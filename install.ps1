#requires -Version 5.1
[CmdletBinding()]
param(
    [Alias('Destination')][string] $InstallPath,
    [switch] $ChoosePath,
    [switch] $CreateFolder,
    [Alias('Yes')][switch] $Confirmed,
    [switch] $NoLaunch
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Assert-OrdinaryPath {
    param([string] $Path, [bool] $Directory)
    try { $attributes = [IO.File]::GetAttributes($Path) }
    catch [IO.FileNotFoundException] { return }
    catch [IO.DirectoryNotFoundException] { return }
    if (($attributes -band [IO.FileAttributes]::ReparsePoint) -or
        ([bool]($attributes -band [IO.FileAttributes]::Directory) -ne $Directory)) {
        throw "The path $Path cannot be used for installation."
    }
}

function Get-InstallTarget {
    param([string] $Path, [bool] $Subfolder)
    if ($Path -notmatch '^[A-Za-z]:[\\/]' -or $Path.Substring(2) -match '[\x00-\x1f*?:]') {
        throw 'Enter an absolute path on a Windows drive.'
    }
    $target = [IO.Path]::GetFullPath($Path)
    if ($Subfolder) { $target = [IO.Path]::Combine($target, 'EZCatch') }
    $target = $target.TrimEnd('\', '/')
    if ($target -match '^[A-Za-z]:$') { throw 'Choose a folder or select Create an EZCatch subfolder.' }
    for ($parent = $target; $parent; $parent = [IO.Path]::GetDirectoryName($parent)) {
        Assert-OrdinaryPath $parent $true
    }
    $installed = $false
    if ([IO.Directory]::Exists($target)) {
        $exe = [IO.Path]::Combine($target, 'EZCatch.exe')
        Assert-OrdinaryPath $exe $false
        if ([IO.File]::Exists($exe)) {
            $version = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe)
            $installed = $version.ProductName -eq 'EZCatch' -and $version.OriginalFilename -eq 'EZCatch.dll'
        }
        if (-not $installed) {
            $entries = [IO.Directory]::EnumerateFileSystemEntries($target).GetEnumerator()
            try {
                if ($entries.MoveNext()) {
                    throw 'The folder contains other files. Choose an empty folder or create an EZCatch subfolder.'
                }
            } finally { $entries.Dispose() }
        }
        foreach ($name in @('dictionary.json', 'THIRD-PARTY-NOTICES.txt')) {
            Assert-OrdinaryPath ([IO.Path]::Combine($target, $name)) $false
        }
    }
    [pscustomobject]@{ Path = $target; Existing = $installed }
}

function Show-Setup {
    param([string] $Default, [bool] $BrowseFirst, [bool] $Subfolder)
    $dialog = {
        param($Suggested, $OpenBrowser, $MakeSubfolder, $Validators)
        $ErrorActionPreference = 'Stop'
        . ([ScriptBlock]::Create($Validators))
        Add-Type -AssemblyName System.Windows.Forms
        [Windows.Forms.Application]::EnableVisualStyles()
        $form = [Windows.Forms.Form]::new()
        $form.Text = 'Install EZCatch'
        $form.StartPosition = 'CenterScreen'
        $form.FormBorderStyle = 'FixedDialog'
        $form.MaximizeBox = $false
        $form.MinimizeBox = $false
        $form.ShowIcon = $false
        $form.Font = [Drawing.Font]::new('Segoe UI', 10)
        $form.AutoScaleDimensions = [Drawing.SizeF]::new(96, 96)
        $form.AutoScaleMode = 'Dpi'
        $form.ClientSize = [Drawing.Size]::new(560, 272)
        $form.BackColor = [Drawing.Color]::FromArgb(245, 248, 243)
        $form.ForeColor = [Drawing.Color]::FromArgb(23, 38, 28)

        function Add-Control($Type, $Text, $X, $Y, $Width, $Height) {
            $control = New-Object "Windows.Forms.$Type"
            $control.Text = $Text
            $control.SetBounds($X, $Y, $Width, $Height)
            $control.ForeColor = $form.ForeColor
            if ($control -is [Windows.Forms.Button]) {
                $control.UseVisualStyleBackColor = $false
                $control.FlatStyle = 'Flat'
                $control.FlatAppearance.BorderColor = [Drawing.Color]::FromArgb(112, 139, 119)
                $control.BackColor = [Drawing.Color]::White
            }
            $form.Controls.Add($control)
            return $control
        }

        $banner = Add-Control Label 'EZCatch' 0 0 560 62
        $banner.Dock = 'Top'
        $banner.Padding = [Windows.Forms.Padding]::new(18, 0, 0, 0)
        $banner.TextAlign = 'MiddleLeft'
        $banner.Font = [Drawing.Font]::new('Segoe UI Semibold', 20)
        $banner.ForeColor = [Drawing.Color]::White
        $banner.BackColor = [Drawing.Color]::FromArgb(23, 45, 29)
        $null = Add-Control Label 'Installation folder' 20 77 510 24
        $folder = Add-Control TextBox $Suggested 20 104 399 26
        $folder.AccessibleName = 'Installation folder'
        $folder.BackColor = [Drawing.Color]::White
        $folder.BorderStyle = 'FixedSingle'
        $browse = Add-Control Button '&Browse...' 429 101 110 30
        $sub = Add-Control CheckBox 'Create an EZCatch &subfolder' 20 138 515 25
        $sub.Checked = $MakeSubfolder
        $message = Add-Control Label '' 20 168 520 47
        $install = Add-Control Button '&Install' 312 222 110 33
        $install.BackColor = [Drawing.Color]::FromArgb(170, 210, 148)
        $cancel = Add-Control Button 'Cancel' 429 222 110 33
        $cancel.DialogResult = 'Cancel'
        $form.AcceptButton = $install
        $form.CancelButton = $cancel

        function Update-Target {
            try {
                $target = Get-InstallTarget $folder.Text $sub.Checked
                $message.Text = if ($target.Existing) { 'EZCatch will be updated and your dictionary will be kept.' }
                    elseif ($sub.Checked) { $target.Path }
                    else { 'Ready to install in this folder.' }
                $message.ForeColor = [Drawing.Color]::FromArgb(47, 74, 52)
                $install.Enabled = $true
            } catch {
                $message.Text = $_.Exception.Message
                $message.ForeColor = [Drawing.Color]::FromArgb(143, 43, 42)
                $install.Enabled = $false
            }
        }

        $folder.Add_TextChanged({ Update-Target })
        $sub.Add_CheckedChanged({ Update-Target })
        $browse.Add_Click({
            $picker = [Windows.Forms.FolderBrowserDialog]::new()
            try {
                $picker.Description = 'Choose or create a folder for EZCatch.'
                $picker.ShowNewFolderButton = $true
                if ([IO.Directory]::Exists($folder.Text)) { $picker.SelectedPath = $folder.Text }
                if ($picker.ShowDialog($form) -eq 'OK') { $folder.Text = $picker.SelectedPath }
            } finally { $picker.Dispose() }
        })
        $install.Add_Click({
            Update-Target
            if ($install.Enabled) { $form.DialogResult = 'OK' }
        })
        $form.Add_Shown({
            $form.Activate()
            if ($OpenBrowser) { $browse.PerformClick() } else { $null = $folder.Focus() }
        })
        try {
            Update-Target
            if ($form.ShowDialog() -eq 'OK') { Get-InstallTarget $folder.Text $sub.Checked }
            else { [pscustomobject]@{ Cancelled = $true } }
        } finally { $form.Dispose() }
    }

    $validators = @('Assert-OrdinaryPath', 'Get-InstallTarget') | ForEach-Object {
        'function {0} {{ {1} }}' -f $_, (Get-Item "Function:\$_").Definition
    }
    $runspace = [RunspaceFactory]::CreateRunspace()
    $shell = [PowerShell]::Create()
    try {
        $runspace.ApartmentState = 'STA'
        $runspace.ThreadOptions = 'ReuseThread'
        $runspace.Open()
        $shell.Runspace = $runspace
        $arguments = $shell.AddScript($dialog.ToString()).AddArgument($Default).AddArgument($BrowseFirst)
        $null = $arguments.AddArgument($Subfolder).AddArgument(($validators -join [Environment]::NewLine))
        $result = $shell.Invoke()
        if ($shell.HadErrors) { throw $shell.Streams.Error[0] }
        if ($result.Count -ne 1) { throw 'Setup did not return an installation folder.' }
        return $result[0]
    } finally {
        $shell.Dispose()
        $runspace.Dispose()
    }
}

function Get-LatestBundle {
    $metadataUri = 'https://api.github.com/repos/saturnus25/EZCatch/releases/latest'
    $headers = @{ Accept = 'application/vnd.github+json'; 'User-Agent' = 'EZCatch-Installer' }
    $release = Invoke-RestMethod -UseBasicParsing -MaximumRedirection 0 -TimeoutSec 25 -Uri $metadataUri -Headers $headers
    if ($release.tag_name -notmatch '^v[0-9]+\.[0-9]+\.[0-9]+$' -or $release.draft -or $release.prerelease) {
        throw 'GitHub did not return a stable EZCatch release.'
    }
    $assets = @($release.assets | Where-Object { $_.name -ceq 'EZCatch-win-x64.zip' })
    if ($assets.Count -ne 1) { throw 'The release must contain exactly one EZCatch ZIP.' }
    $asset = $assets[0]
    $url = "https://github.com/saturnus25/EZCatch/releases/download/$($release.tag_name)/EZCatch-win-x64.zip"
    if ($asset.browser_download_url -cne $url -or $asset.state -ne 'uploaded' -or
        $asset.digest -notmatch '^sha256:[a-fA-F0-9]{64}$' -or $asset.size -lt 1 -or $asset.size -gt 160MB) {
        throw 'The published ZIP is missing a valid URL, size, or SHA-256 hash.'
    }
    [pscustomobject]@{ Url = [uri] $url; Length = [long] $asset.size
        Sha256 = $asset.digest.Substring(7); Version = $release.tag_name.Substring(1) }
}

function Save-VerifiedBundle {
    param($Bundle, [string] $Path)
    Add-Type -AssemblyName System.Net.Http
    $handler = [Net.Http.HttpClientHandler]::new()
    $handler.AllowAutoRedirect = $false
    $client = [Net.Http.HttpClient]::new($handler)
    $client.DefaultRequestHeaders.UserAgent.ParseAdd('EZCatch-Installer')
    $timeout = [Threading.CancellationTokenSource]::new([TimeSpan]::FromMinutes(5))
    $response = $null
    $inputStream = $null
    $outputStream = $null
    try {
        $uri = $Bundle.Url
        for ($redirect = 0; $redirect -lt 5; $redirect++) {
            $response = $client.GetAsync($uri, [Net.Http.HttpCompletionOption]::ResponseHeadersRead, $timeout.Token).GetAwaiter().GetResult()
            $status = [int] $response.StatusCode
            if ($status -lt 300 -or $status -ge 400) { break }
            if (-not $response.Headers.Location) { throw 'The redirect did not specify a destination.' }
            $uri = [uri]::new($uri, $response.Headers.Location)
            if ($uri.Scheme -ne 'https' -or $uri.UserInfo -or -not $uri.IsDefaultPort -or
                $uri.Host -notin @('github.com', 'release-assets.githubusercontent.com', 'objects.githubusercontent.com')) {
                throw 'The download was redirected outside the allowed GitHub Releases hosts.'
            }
            $response.Dispose()
            $response = $null
        }
        if (-not $response -or -not $response.IsSuccessStatusCode) { throw 'GitHub did not return the ZIP.' }
        $length = $response.Content.Headers.ContentLength
        if ($null -ne $length -and $length -ne $Bundle.Length) { throw 'Unexpected download size.' }
        $inputStream = $response.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
        $outputStream = [IO.File]::Open($Path, 'CreateNew', 'Write', 'None')
        $buffer = [byte[]]::new(65536)
        $total = 0L
        while (($count = $inputStream.ReadAsync($buffer, 0, $buffer.Length, $timeout.Token).GetAwaiter().GetResult()) -gt 0) {
            $total += $count
            if ($total -gt $Bundle.Length) { throw 'The ZIP exceeds the published size.' }
            $outputStream.Write($buffer, 0, $count)
        }
        $outputStream.Dispose()
        $outputStream = $null
        if ($total -ne $Bundle.Length -or (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ine $Bundle.Sha256) {
            throw 'The downloaded ZIP does not match the published size and SHA-256 hash.'
        }
    } finally {
        if ($outputStream) { $outputStream.Dispose() }
        if ($inputStream) { $inputStream.Dispose() }
        if ($response) { $response.Dispose() }
        $timeout.Dispose()
        $client.Dispose()
    }
}

function Expand-VerifiedBundle {
    param([string] $Zip, [string] $Stage, [string] $Version, [hashtable] $Limits)
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($Zip)
    try {
        if ($archive.Entries.Count -ne $Limits.Count) { throw 'Unexpected contents in the EZCatch ZIP.' }
        foreach ($name in $Limits.Keys) {
            $entries = @($archive.Entries | Where-Object { $_.FullName -ceq $name })
            if ($entries.Count -ne 1 -or $entries[0].Length -lt 1 -or $entries[0].Length -gt $Limits[$name]) {
                throw "The ZIP contains an unexpected file named $name."
            }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entries[0], [IO.Path]::Combine($Stage, $name))
        }
    } finally { $archive.Dispose() }
    $app = [Diagnostics.FileVersionInfo]::GetVersionInfo([IO.Path]::Combine($Stage, 'EZCatch.exe'))
    if ($app.ProductName -ne 'EZCatch' -or $app.ProductVersion -ne $Version) {
        throw 'The executable does not match the published version.'
    }
}

function Install-Bundle {
    param($Target, $Bundle)
    $directory = $Target.Path
    $parent = [IO.Path]::GetDirectoryName($directory)
    $null = [IO.Directory]::CreateDirectory($parent)
    $lockPath = [IO.Path]::Combine($parent, '.' + [IO.Path]::GetFileName($directory) + '.ezcatch-lock')
    Assert-OrdinaryPath $lockPath $false
    $lock = [IO.FileStream]::new($lockPath, 'OpenOrCreate', 'ReadWrite', 'None', 1, 'DeleteOnClose')
    $stage = [IO.Path]::Combine($parent, '.EZCatch-' + [guid]::NewGuid().ToString('N'))
    $zip = [IO.Path]::Combine($stage, 'bundle.zip')
    $limits = @{ 'dictionary.json' = 4MB; 'THIRD-PARTY-NOTICES.txt' = 2MB; 'EZCatch.exe' = 220MB }
    $names = @('dictionary.json', 'THIRD-PARTY-NOTICES.txt', 'EZCatch.exe')
    $keepStage = $false
    try {
        $null = Get-InstallTarget $directory $false
        $null = [IO.Directory]::CreateDirectory($stage)
        Write-Host "Downloading EZCatch $($Bundle.Version)..."
        Save-VerifiedBundle $Bundle $zip
        Expand-VerifiedBundle $zip $stage $Bundle.Version $limits
        [IO.File]::Delete($zip)
        $null = Get-InstallTarget $directory $false
        if (-not [IO.Directory]::Exists($directory)) {
            [IO.Directory]::Move($stage, $directory)
            return
        }
        $changes = [Collections.Generic.List[object]]::new()
        try {
            foreach ($name in $names) {
                $destination = [IO.Path]::Combine($directory, $name)
                $source = [IO.Path]::Combine($stage, $name)
                if ($name -eq 'dictionary.json' -and [IO.File]::Exists($destination)) { continue }
                $backup = [IO.Path]::Combine($stage, "$name.backup")
                $replacing = [IO.File]::Exists($destination)
                if ($replacing) { [IO.File]::Replace($source, $destination, $backup) }
                else { [IO.File]::Move($source, $destination) }
                $changes.Add([pscustomobject]@{ Destination = $destination; Backup = $backup; Replaced = $replacing })
            }
        } catch {
            for ($i = $changes.Count - 1; $i -ge 0; $i--) {
                $change = $changes[$i]
                try {
                    if ($change.Replaced) { [IO.File]::Replace($change.Backup, $change.Destination, [NullString]::Value) }
                    else { [IO.File]::Delete($change.Destination) }
                } catch { $keepStage = $true }
            }
            if ($keepStage) { Write-Warning "Recovery files were kept in $stage" }
            throw
        }
    } finally {
        try {
            if (-not $keepStage -and [IO.Directory]::Exists($stage)) {
                foreach ($name in ($names + @('bundle.zip') + @($names | ForEach-Object { "$_.backup" }))) {
                    [IO.File]::Delete([IO.Path]::Combine($stage, $name))
                }
                [IO.Directory]::Delete($stage)
            }
        } finally { $lock.Dispose() }
    }
}

if ($env:OS -ne 'Windows_NT') { throw 'EZCatch setup requires Windows.' }
if ($ChoosePath -and ($InstallPath -or $Confirmed)) { throw 'Use -ChoosePath without -InstallPath or -Confirmed.' }
$local = [Environment]::GetFolderPath('LocalApplicationData')
if (-not $local -and -not $InstallPath) { throw 'Specify a folder with -InstallPath.' }
$default = if ($local) {
    $programs = [IO.Path]::Combine($local, 'Programs')
    if ($CreateFolder) { $programs } else { [IO.Path]::Combine($programs, 'EZCatch') }
}
if ($InstallPath -or $Confirmed) {
    $destination = if ($InstallPath) { $InstallPath } else { $default }
    $target = Get-InstallTarget $destination ([bool] $CreateFolder)
    if (-not $Confirmed -and (Read-Host "Install EZCatch in $($target.Path)? [y/N]") -notmatch '^(s|si|y|yes)$') { return }
} else {
    try { $target = Show-Setup $default ([bool] $ChoosePath) ([bool] $CreateFolder) }
    catch {
        Write-Warning 'The setup window could not open. Choose the folder in PowerShell.'
        $entered = Read-Host "Absolute path (press Enter for $default)"
        $destination = if ($entered) { $entered } else { $default }
        $target = Get-InstallTarget $destination ([bool] $CreateFolder)
        if ((Read-Host "Install EZCatch in $($target.Path)? [y/N]") -notmatch '^(s|si|y|yes)$') { return }
    }
    if ($target.PSObject.Properties['Cancelled']) { return }
}

$protocol = [Net.ServicePointManager]::SecurityProtocol
try {
    if ($PSVersionTable.PSEdition -eq 'Desktop') {
        [Net.ServicePointManager]::SecurityProtocol = $protocol -bor [Net.SecurityProtocolType]::Tls12
    }
    $bundle = Get-LatestBundle
    Install-Bundle $target $bundle
} finally {
    if ($PSVersionTable.PSEdition -eq 'Desktop') { [Net.ServicePointManager]::SecurityProtocol = $protocol }
}

Write-Host "EZCatch $($bundle.Version) installed in $($target.Path)"
if (-not $NoLaunch) {
    Start-Process -FilePath ([IO.Path]::Combine($target.Path, 'EZCatch.exe')) -WorkingDirectory $target.Path
}
