Set-StrictMode -Version Latest

function Get-VerifiedEZCatch {
    param(
        [Parameter(Mandatory)] [uri] $Uri,
        [Parameter(Mandatory)] [ValidatePattern('^[A-Fa-f0-9]{64}$')] [string] $Sha256,
        [Parameter(Mandatory)] [string] $Output
    )
    if ($Uri.Scheme -ne 'https' -or $Uri.Host -ne 'github.com' -or
        $Uri.UserInfo -or $Uri.Query -or $Uri.Fragment -or -not $Uri.IsDefaultPort -or
        $Uri.AbsolutePath -notmatch '^/[^/]+/[^/]+/releases/download/[^/]+/EZCatch\.exe$') {
        throw 'Indica una URL HTTPS de un EZCatch.exe publicado en una release concreta de GitHub.'
    }

    Add-Type -AssemblyName System.Net.Http
    $handler = [Net.Http.HttpClientHandler]::new()
    $handler.AllowAutoRedirect = $false
    $client = [Net.Http.HttpClient]::new($handler)
    $timeout = [Threading.CancellationTokenSource]::new([TimeSpan]::FromMinutes(3))
    $response = $null
    $stream = $null
    $file = $null
    $limit = 180MB
    try {
        $current = $Uri
        for ($redirect = 0; $redirect -lt 5; $redirect++) {
            $response = $client.GetAsync($current, [Net.Http.HttpCompletionOption]::ResponseHeadersRead, $timeout.Token).GetAwaiter().GetResult()
            $status = [int]$response.StatusCode
            if ($status -lt 300 -or $status -ge 400) { break }
            if (-not $response.Headers.Location) { throw "Redirección HTTP $status sin destino." }
            $current = [uri]::new($current, $response.Headers.Location)
            if ($current.Scheme -ne 'https' -or $current.UserInfo -or -not $current.IsDefaultPort -or
                $current.Host -notin @('github.com', 'release-assets.githubusercontent.com', 'objects.githubusercontent.com')) {
                throw 'Redirección fuera de los hosts de releases de GitHub.'
            }
            $response.Dispose()
            $response = $null
        }
        if (-not $response -or -not $response.IsSuccessStatusCode) { throw 'GitHub no entregó el ejecutable de la release.' }
        $expectedBytes = $response.Content.Headers.ContentLength
        if ($null -ne $expectedBytes -and ($expectedBytes -gt $limit -or $expectedBytes -lt 1)) {
            throw 'Tamaño de descarga fuera del límite.'
        }
        $stream = $response.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
        $file = [IO.File]::Open($Output, 'CreateNew', 'Write', 'None')
        $buffer = [byte[]]::new(65536)
        $total = 0L
        while (($count = $stream.ReadAsync($buffer, 0, $buffer.Length, $timeout.Token).GetAwaiter().GetResult()) -gt 0) {
            $total += $count
            if ($total -gt $limit) { throw 'Tamaño de descarga fuera del límite.' }
            $file.Write($buffer, 0, $count)
        }
        $file.Dispose()
        $file = $null
        if ($total -eq 0 -or ($null -ne $expectedBytes -and $total -ne $expectedBytes)) {
            throw 'Descarga incompleta.'
        }
        $actual = (Get-FileHash -LiteralPath $Output -Algorithm SHA256).Hash
        if ($actual -ne $Sha256) { throw 'El SHA-256 del ejecutable no coincide con el valor confiable.' }
    }
    finally {
        if ($null -ne $file) { $file.Dispose() }
        if ($null -ne $stream) { $stream.Dispose() }
        if ($null -ne $response) { $response.Dispose() }
        $timeout.Dispose()
        $client.Dispose()
    }
}

function Confirm-EZCatchRelease {
    param([uri] $Uri, [string] $Sha256, [switch] $Yes)
    Write-Host "Origen: $Uri"
    Write-Host "SHA-256 esperado: $Sha256"
    if (-not $Yes -and (Read-Host 'Escribe SI para continuar') -cne 'SI') {
        throw 'Operación cancelada.'
    }
}
