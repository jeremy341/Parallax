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
$releaseP256Pubkey = '__PARALLAX_RELEASE_P256_PUBKEY__'
$tmp = Join-Path ([IO.Path]::GetTempPath()) ('parallax-' + [guid]::NewGuid().ToString('N'))
$tempCreated = $false

try {
    # Checked before anything is downloaded: the released programs do not run on these.
    if ([Environment]::OSVersion.Version.Major -lt 10) {
        throw 'Parallax needs Windows 10 or later.'
    }
    # The computer's own architecture. A program running under emulation is told a different one.
    $machine = (Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment' -ErrorAction SilentlyContinue).PROCESSOR_ARCHITECTURE
    if (-not $machine) { $machine = $env:PROCESSOR_ARCHITEW6432 }
    if (-not $machine) { $machine = $env:PROCESSOR_ARCHITECTURE }
    if ($machine -eq 'x86') {
        throw 'Parallax needs a 64-bit version of Windows.'
    }
    if ($machine -eq 'ARM64' -and [Environment]::OSVersion.Version.Build -lt 22000) {
        throw 'Parallax does not run on Windows 10 for ARM. It runs on ARM computers with Windows 11.'
    }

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
    # Windows 11 on ARM runs the x64 build through emulation.
    $target = 'windows-x86_64'

    New-Item -ItemType Directory -Path $tmp -ErrorAction Stop | Out-Null
    $tempCreated = $true
    Write-Host 'Looking up the latest Parallax...'
    $ed25519Pinned = $releasePubkey -cmatch '^[A-Za-z0-9+/]{43}=$'
    # A P-256 public key in the form openssl writes it, with its fixed beginning.
    $p256Pinned = $releaseP256Pubkey -cmatch '^MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE[A-Za-z0-9+/]{86}==$'
    if (-not $ed25519Pinned -and -not $p256Pinned) {
        throw 'this installer has no pinned release key, so it cannot verify downloads.'
    }
    $manifestFile = Join-Path $tmp 'manifest.json'
    try {
        Invoke-WebRequest -UseBasicParsing -Uri "$server/download/latest/manifest.json" -OutFile $manifestFile
    } catch {
        throw "Parallax could not reach $server. Check your internet connection and try again."
    }
    $manifestBytes = [IO.File]::ReadAllBytes($manifestFile)
    $unsigned = 'the release manifest is not signed by a trusted Parallax key, so nothing was installed.'
    $verified = $false

    # P-256 first: Windows checks it by itself.
    if ($p256Pinned) {
        $p256SigFile = Join-Path $tmp 'manifest.json.p256.sig'
        $downloaded = $true
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$server/download/latest/manifest.json.p256.sig" -OutFile $p256SigFile
        } catch {
            $downloaded = $false
        }
        if ($downloaded) {
            try { $der = [Convert]::FromBase64String((Get-Content -Raw $p256SigFile).Trim()) } catch { throw 'the release signature from the server is not valid.' }
            # The signature is two numbers in DER. Windows takes them as 32 bytes each, side by side.
            $raw = New-Object byte[] 64
            $at = 2
            $wellFormed = $der.Length -ge 8 -and $der[0] -eq 0x30 -and $der[1] -eq ($der.Length - 2)
            foreach ($offset in 0, 32) {
                if (-not $wellFormed -or ($at + 2) -gt $der.Length -or $der[$at] -ne 0x02) { $wellFormed = $false; break }
                $length = [int]$der[$at + 1]
                $start = $at + 2
                $at = $start + $length
                if ($length -lt 1 -or $at -gt $der.Length) { $wellFormed = $false; break }
                while ($length -gt 1 -and $der[$start] -eq 0) { $start++; $length-- }
                if ($length -gt 32) { $wellFormed = $false; break }
                [Array]::Copy($der, $start, $raw, $offset + 32 - $length, $length)
            }
            if (-not $wellFormed -or $at -ne $der.Length) { throw 'the release signature from the server is not valid.' }
            # A CNG public key: "ECS1", the size of a coordinate, then the two coordinates.
            $blob = New-Object byte[] 72
            [Array]::Copy([byte[]](0x45, 0x43, 0x53, 0x31, 32, 0, 0, 0), $blob, 8)
            [Array]::Copy([Convert]::FromBase64String($releaseP256Pubkey), 27, $blob, 8, 64)
            $key = [Security.Cryptography.CngKey]::Import($blob, [Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)
            $ecdsa = New-Object Security.Cryptography.ECDsaCng($key)
            $sha = [Security.Cryptography.SHA256]::Create()
            try {
                $verified = $ecdsa.VerifyHash($sha.ComputeHash($manifestBytes), $raw)
            } finally {
                $sha.Dispose()
                $ecdsa.Dispose()
                $key.Dispose()
            }
            if (-not $verified) { throw $unsigned }
        }
    }

    # Otherwise the Ed25519 signature, which takes OpenSSL 3.
    if (-not $verified) {
        $manifestSigFile = Join-Path $tmp 'manifest.json.sig'
        if (-not $ed25519Pinned) { throw "the release signature could not be downloaded from $server, so nothing was installed." }
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$server/download/latest/manifest.json.sig" -OutFile $manifestSigFile
        } catch {
            throw "the release signature could not be downloaded from $server, so nothing was installed."
        }
        try { $sigBytes = [Convert]::FromBase64String((Get-Content -Raw $manifestSigFile).Trim()) } catch { throw 'the release signature from the server is not valid.' }
        if ($sigBytes.Length -ne 64) { throw 'the release signature from the server is not valid.' }

        # The one on PATH, or else the one Git for Windows carries.
        $candidates = @(Get-Command openssl -CommandType Application -ErrorAction SilentlyContinue | ForEach-Object { $_.Source })
        $gitRoots = @()
        $git = Get-Command git -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($git) { $gitRoots += Split-Path (Split-Path $git.Source) }
        foreach ($base in $env:ProgramW6432, $env:ProgramFiles, ${env:ProgramFiles(x86)}) {
            if ($base) { $gitRoots += Join-Path $base 'Git' }
        }
        if ($env:LOCALAPPDATA) { $gitRoots += Join-Path $env:LOCALAPPDATA 'Programs\Git' }
        foreach ($root in $gitRoots) {
            $candidates += Join-Path $root 'mingw64\bin\openssl.exe'
            $candidates += Join-Path $root 'usr\bin\openssl.exe'
        }
        $openssl = $null
        foreach ($candidate in $candidates) {
            if (-not (Test-Path -LiteralPath $candidate -PathType Leaf)) { continue }
            # openssl writes to stderr, which Windows PowerShell would otherwise treat as a failure.
            $help = & { $ErrorActionPreference = 'Continue'; & $candidate pkeyutl -help 2>&1 | Out-String }
            if ($help -match '-rawin') { $openssl = $candidate; break }
        }
        if (-not $openssl) {
            throw 'this computer cannot check the release signature: that takes OpenSSL 3, which Git for Windows includes. Nothing was installed.'
        }
        $pubPem = Join-Path $tmp 'release.pub.pem'
        $sigBin = Join-Path $tmp 'manifest.json.sig.bin'
        [IO.File]::WriteAllText($pubPem, "-----BEGIN PUBLIC KEY-----`nMCowBQYDK2VwAyEA$releasePubkey`n-----END PUBLIC KEY-----`n")
        [IO.File]::WriteAllBytes($sigBin, $sigBytes)
        & { $ErrorActionPreference = 'Continue'; & $openssl pkeyutl -verify -pubin -inkey $pubPem -rawin -in $manifestFile -sigfile $sigBin *> $null }
        if ($LASTEXITCODE -ne 0) { throw $unsigned }
    }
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
