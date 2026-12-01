# Installs Parallax for the current user: irm https://parallax.example/install.ps1 | iex
[CmdletBinding()]
param(
    [switch]$NoLogin,
    [switch]$KeepWakaTime
)

$previousErrorActionPreference = $ErrorActionPreference
$previousProgressPreference = $ProgressPreference
$previousSecurityProtocol = [Net.ServicePointManager]::SecurityProtocol
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$server = 'https://parallax.example'
if ($env:PARALLAX_SERVER) { $server = $env:PARALLAX_SERVER.TrimEnd('/') }
$releasePubkey = '__PARALLAX_RELEASE_PUBKEY__'
$tmp = Join-Path ([IO.Path]::GetTempPath()) ('parallax-' + [guid]::NewGuid().ToString('N'))
$tempCreated = $false

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $serverUri = $null
    if (-not [Uri]::TryCreate($server, [UriKind]::Absolute, [ref]$serverUri)) {
        throw 'PARALLAX_SERVER must be a valid HTTPS URL.'
    }
    if ($serverUri.Scheme -ne 'https' -and -not ($serverUri.Scheme -eq 'http' -and $serverUri.IsLoopback)) {
        throw 'PARALLAX_SERVER must use HTTPS (HTTP is allowed only for loopback tests).'
    }
    if ($serverUri.UserInfo -or $serverUri.Query -or $serverUri.Fragment -or $serverUri.AbsolutePath -ne '/') {
        throw 'PARALLAX_SERVER must be an origin URL without credentials, path, query, or fragment.'
    }
    $hostName = $serverUri.DnsSafeHost.ToLowerInvariant()
    if ($hostName -eq 'parallax.example' -or $hostName.EndsWith('.example') -or $hostName -eq 'example.com' -or $hostName.EndsWith('.example.com')) {
        throw 'PARALLAX_SERVER is still an example placeholder. Set it to the server that receives Parallax data.'
    }
    if ($env:PROCESSOR_ARCHITECTURE -eq 'x86' -and -not $env:PROCESSOR_ARCHITEW6432) {
        throw 'Parallax needs a 64-bit version of Windows.'
    }
    # Windows on ARM runs the x64 build through emulation.
    $target = 'windows-x86_64'

    New-Item -ItemType Directory -Path $tmp -ErrorAction Stop | Out-Null
    $tempCreated = $true
    Write-Host 'Looking up the latest Parallax...'
    if ([string]::IsNullOrWhiteSpace($releasePubkey) -or $releasePubkey -eq '__PARALLAX_RELEASE_PUBKEY__' -or $releasePubkey -notmatch '^[A-Za-z0-9+/=]+$') {
        throw 'this installer has no pinned release key, so it cannot verify downloads.'
    }
    $manifestFile = Join-Path $tmp 'manifest.json'
    $manifestSigFile = Join-Path $tmp 'manifest.json.sig'
    try {
        Invoke-WebRequest -UseBasicParsing -Uri "$server/download/latest/manifest.json" -OutFile $manifestFile
    } catch {
        throw "Parallax could not reach $server. Check your internet connection and try again."
    }
    try {
        Invoke-WebRequest -UseBasicParsing -Uri "$server/download/latest/manifest.json.sig" -OutFile $manifestSigFile
    } catch {
        throw "the release signature could not be downloaded from $server, so nothing was installed."
    }
    $sigText = (Get-Content -Raw $manifestSigFile).Trim()
    try { $sigBytes = [Convert]::FromBase64String($sigText) } catch { throw 'the release signature from the server is not valid.' }
    if ($sigBytes.Length -ne 64) { throw 'the release signature from the server is not valid.' }
    $pubBytes = [Convert]::FromBase64String($releasePubkey)
    if ($pubBytes.Length -ne 32) { throw 'this installer has an invalid pinned release key, so it cannot verify downloads.' }
    $manifestBytes = [IO.File]::ReadAllBytes($manifestFile)
    $verified = $false
    $attempted = $false
    $openssl = Get-Command openssl -ErrorAction SilentlyContinue
    if ($openssl) {
        $attempted = $true
        $pubPem = Join-Path $tmp 'release.pub.pem'
        $sigBin = Join-Path $tmp 'manifest.json.sig.bin'
        [IO.File]::WriteAllText($pubPem, "-----BEGIN PUBLIC KEY-----`nMCowBQYDK2VwAyEA$releasePubkey`n-----END PUBLIC KEY-----`n")
        [IO.File]::WriteAllBytes($sigBin, $sigBytes)
        & $openssl.Source pkeyutl -verify -pubin -inkey $pubPem -rawin -in $manifestFile -sigfile $sigBin *> $null
        if ($LASTEXITCODE -eq 0) { $verified = $true }
    }
    if (-not $verified) {
        $ed25519 = [Type]::GetType('System.Security.Cryptography.Ed25519')
        if ($ed25519) {
            $pk = $ed25519.GetMethod('ImportPublicKey')
            $v = $ed25519.GetMethod('VerifyData', [Type[]]@([byte[]],[byte[]],[byte[]]))
            if ($pk -and $v) {
                $attempted = $true
                $keyObj = $pk.Invoke($null, @($pubBytes))
                try { $verified = [bool]$v.Invoke($null, @($manifestBytes, $sigBytes, $pubBytes)) } finally { if ($keyObj -is [IDisposable]) { $keyObj.Dispose() } }
            }
        }
    }
    if (-not $verified) {
        if ($attempted) { throw 'the release manifest is not signed by a trusted Parallax key, so nothing was installed.' }
        throw 'this installer could not verify the release signature (needs openssl or PowerShell 7+), so nothing was installed.'
    }
    if (-not $verified) { throw 'the release manifest is not signed by a trusted Parallax key, so nothing was installed.' }
    try {
        $manifest = Get-Content -Raw $manifestFile | ConvertFrom-Json -ErrorAction Stop
    } catch {
        throw "the download list from $server is not valid JSON. Try again in a few minutes."
    }
    $version = [string]$manifest.version
    if ($version -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
        throw "the download list from $server has an invalid version. Try again in a few minutes."
    }
    $targetInfo = $manifest.targets.PSObject.Properties[$target].Value
    if (-not $targetInfo -or -not $targetInfo.files) { throw "Parallax $version has no download for $target." }

    Write-Host "Downloading Parallax $version for $target..."
    foreach ($name in 'parallax.exe', 'parallaxd.exe') {
        $property = $targetInfo.files.PSObject.Properties[$name]
        if (-not $property) { throw "Parallax $version has no $name for $target." }
        $info = $property.Value
        if (-not $info -or [string]$info.sha256 -cnotmatch '^[0-9a-f]{64}$') {
            throw "the download list from $server has an invalid checksum for $name."
        }
        $size = 0L
        if (-not [int64]::TryParse([string]$info.size, [ref]$size) -or $size -le 0) {
            throw "the download list from $server has an invalid size for $name."
        }
        $file = Join-Path $tmp $name
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$server/download/$version/$target/$name" -OutFile $file
        } catch {
            throw "$name could not be downloaded. Try again in a few minutes."
        }
        if ((Get-Item -LiteralPath $file).Length -ne $size) {
            throw "the downloaded $name is incomplete, so nothing was installed. Try again."
        }
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash -cne $info.sha256.ToUpperInvariant()) {
            throw "the downloaded $name does not match its checksum, so nothing was installed."
        }
    }

    $installArgs = @('install', '--server', $server)
    if ($NoLogin) { $installArgs += '--no-login' }
    if ($KeepWakaTime) { $installArgs += '--keep-wakatime' }
    & (Join-Path $tmp 'parallax.exe') @installArgs
    if ($LASTEXITCODE -ne 0) { throw 'the install did not finish.' }

    $parallaxDir = Join-Path $env:LOCALAPPDATA 'Programs\Parallax'
    if (($env:Path -split ';').TrimEnd('\') -notcontains $parallaxDir) { $env:Path = $env:Path.TrimEnd(';') + ';' + $parallaxDir }
    Write-Host 'Parallax is installed. Open a new terminal to use the parallax command.'
} catch {
    throw "Parallax install failed: $($_.Exception.Message)"
} finally {
    if ($tempCreated -and (Test-Path -LiteralPath $tmp -PathType Container)) {
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
    [Net.ServicePointManager]::SecurityProtocol = $previousSecurityProtocol
    $ErrorActionPreference = $previousErrorActionPreference
    $ProgressPreference = $previousProgressPreference
}
