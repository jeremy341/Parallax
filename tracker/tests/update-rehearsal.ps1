[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$trackerRoot = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$tmpPrefix = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
$sandbox = [IO.Path]::GetFullPath((Join-Path $tmpPrefix ('parallax-update-rehearsal-' + [guid]::NewGuid().ToString('N'))))
if (-not $sandbox.StartsWith($tmpPrefix, [StringComparison]::OrdinalIgnoreCase)) {
    throw "Refusing to use a rehearsal path outside the OS temp directory: $sandbox"
}

$envNames = @(
    'PARALLAX_SIGNING_KEY',
    'PARALLAX_RELEASE_PUBKEY',
    'PARALLAX_SERVER',
    'PARALLAX_DIR',
    'PARALLAX_REHEARSAL_SERVER',
    'PARALLAX_REHEARSAL_PUBKEY',
    'PARALLAX_REHEARSAL_INSTALL_DIR',
    'PARALLAX_REHEARSAL_DATA_DIR',
    'PARALLAX_REHEARSAL_SCENARIO',
    'PARALLAX_FAKE_NAME',
    'PARALLAX_FAKE_VERSION'
)
$savedEnv = @{}
foreach ($name in $envNames) {
    $savedEnv[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
}

$serverJob = $null
$failed = $false
$pushedLocation = $false

function Invoke-Checked {
    param([string]$Label, [scriptblock]$Action)
    Write-Host "RUN  $Label"
    & $Action | Out-Host
    if ($LASTEXITCODE -ne 0) {
        Write-Host "FAIL $Label (exit $LASTEXITCODE)" -ForegroundColor Red
        throw "$Label failed with exit code $LASTEXITCODE"
    }
}

function Invoke-RehearsalTest {
    param([string]$Scenario)
    $env:PARALLAX_REHEARSAL_SCENARIO = $Scenario
    Invoke-Checked "core updater scenario: $Scenario" {
        cargo test --locked -p parallax-core --features client --test update_rehearsal signed_local_release_rehearsal_scenario -- --ignored --nocapture
    }
}

function Compile-FakeBinary {
    param([string]$Name, [string]$Version, [string]$OutputPath, [string]$SourcePath)
    $env:PARALLAX_FAKE_NAME = $Name
    $env:PARALLAX_FAKE_VERSION = $Version
    Invoke-Checked "compile $Name $Version" {
        rustc --edition=2021 -C opt-level=2 $SourcePath -o $OutputPath
    }
}

function Set-LatestRelease {
    param([string]$Version, [string]$SignedRoot)
    $latest = Join-Path $script:sandbox 'webroot/download/latest'
    New-Item -ItemType Directory -Path $latest -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $SignedRoot 'manifest.json') -Destination (Join-Path $latest 'manifest.json') -Force
    Copy-Item -LiteralPath (Join-Path $SignedRoot 'manifest.json.sig') -Destination (Join-Path $latest 'manifest.json.sig') -Force
}

function Build-SignedFakeRelease {
    param([string]$Version, [string]$SourcePath, [string]$ReleaseTool, [string]$Pubkey)
    $dist = Join-Path $script:sandbox "signed-$Version"
    $targetDir = Join-Path $dist 'windows-x86_64'
    New-Item -ItemType Directory -Path $targetDir -Force | Out-Null
    Compile-FakeBinary 'parallax' $Version (Join-Path $targetDir 'parallax.exe') $SourcePath
    Compile-FakeBinary 'parallaxd' $Version (Join-Path $targetDir 'parallaxd.exe') $SourcePath
    Invoke-Checked "sign fake release $Version" {
        & $ReleaseTool sign --dist $dist --version $Version
    }
    Invoke-Checked "verify fake release $Version against throwaway public key" {
        & $ReleaseTool verify --dist $dist --version $Version --pubkey $Pubkey
    }

    $webVersion = Join-Path $script:sandbox "webroot/download/$Version/windows-x86_64"
    New-Item -ItemType Directory -Path $webVersion -Force | Out-Null
    Copy-Item -Path (Join-Path $targetDir '*.exe') -Destination $webVersion -Force
    return $dist
}

try {
    Push-Location $trackerRoot
    $pushedLocation = $true
    New-Item -ItemType Directory -Path $sandbox | Out-Null
    $installDir = Join-Path $sandbox 'sandbox/install'
    $dataDir = Join-Path $sandbox 'sandbox/data'
    $webRoot = Join-Path $sandbox 'webroot'
    $target = Join-Path $sandbox 'target'
    New-Item -ItemType Directory -Path $installDir, $dataDir, $webRoot, $target | Out-Null
    $installFull = [IO.Path]::GetFullPath($installDir)
    $dataFull = [IO.Path]::GetFullPath($dataDir)
    if (-not $installFull.StartsWith($sandbox, [StringComparison]::OrdinalIgnoreCase) -or
        -not $dataFull.StartsWith($sandbox, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Sandbox path escaped the unique rehearsal directory'
    }

    $cargo = Get-Command cargo -ErrorAction Stop
    $rustc = Get-Command rustc -ErrorAction Stop
    $releaseTool = Join-Path $trackerRoot 'target/release/parallax-release.exe'
    $seed = New-Object byte[] 32
    $random = [Security.Cryptography.RandomNumberGenerator]::Create()
    try {
        $random.GetBytes($seed)
    } finally {
        $random.Dispose()
    }
    $env:PARALLAX_SIGNING_KEY = [Convert]::ToBase64String($seed)
    Invoke-Checked 'build parallax-release tooling' {
        cargo build --locked --release -p parallax-release
    }
    $pubkey = (& $releaseTool pubkey).Trim()
    if ($LASTEXITCODE -ne 0 -or -not $pubkey) {
        throw 'parallax-release pubkey failed'
    }
    $env:PARALLAX_RELEASE_PUBKEY = $pubkey
    $env:PARALLAX_REHEARSAL_PUBKEY = $pubkey
    $env:PARALLAX_REHEARSAL_INSTALL_DIR = $installDir
    $env:PARALLAX_REHEARSAL_DATA_DIR = $dataDir
    $env:PARALLAX_DIR = $dataDir

    $fakeSource = Join-Path $sandbox 'fake.rs'
    $source = @'
use std::env;

fn main() {
    if env::args().nth(1).as_deref() == Some("--version") {
        println!("{} {}", env!("PARALLAX_FAKE_NAME"), env!("PARALLAX_FAKE_VERSION"));
    }
}
'@
    [IO.File]::WriteAllText($fakeSource, $source, [Text.UTF8Encoding]::new($false))

    $oldRelease = Build-SignedFakeRelease '9.9.1' $fakeSource $releaseTool $pubkey
    $newRelease = Build-SignedFakeRelease '9.9.2' $fakeSource $releaseTool $pubkey
    Set-LatestRelease '9.9.2' $newRelease

    foreach ($name in @('parallax.exe', 'parallaxd.exe')) {
        Copy-Item -LiteralPath (Join-Path $oldRelease "windows-x86_64/$name") -Destination (Join-Path $installDir $name) -Force
    }
    $latestDir = Join-Path $webRoot 'download/latest'
    $latestManifest = Join-Path $latestDir 'manifest.json'
    $latestSignature = Join-Path $latestDir 'manifest.json.sig'
    $newCli = Join-Path $webRoot 'download/9.9.2/windows-x86_64/parallax.exe'
    $newDaemon = Join-Path $webRoot 'download/9.9.2/windows-x86_64/parallaxd.exe'

    $portFile = Join-Path $sandbox 'server-port.txt'
    $serverJob = Start-Job -ArgumentList $webRoot, $portFile -ScriptBlock {
        param([string]$Root, [string]$PortFile)
        $base = [IO.Path]::GetFullPath($Root).TrimEnd([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
        $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
        $listener.Start()
        [IO.File]::WriteAllText($PortFile, [string]$listener.LocalEndpoint.Port)
        $crlf = [string][char]13 + [string][char]10
        try {
            while ($true) {
                if (-not $listener.Pending()) {
                    Start-Sleep -Milliseconds 50
                    continue
                }
                $client = $listener.AcceptTcpClient()
                try {
                    $stream = $client.GetStream()
                    $reader = [IO.StreamReader]::new($stream, [Text.Encoding]::ASCII, $false, 1024, $true)
                    $request = $reader.ReadLine()
                    while ($null -ne ($line = $reader.ReadLine()) -and $line.Length -gt 0) {}
                    $parts = if ($request) { $request.Split(' ') } else { @() }
                    $status = '404 Not Found'
                    $body = [byte[]]@()
                    if ($parts.Length -ge 2 -and $parts[0] -eq 'GET') {
                        $relative = [Uri]::UnescapeDataString(($parts[1].Split('?')[0]).TrimStart('/')).Replace('/', [IO.Path]::DirectorySeparatorChar)
                        $candidate = [IO.Path]::GetFullPath([IO.Path]::Combine($base, $relative))
                        if ($candidate.StartsWith($base, [StringComparison]::OrdinalIgnoreCase) -and
                            [IO.File]::Exists($candidate)) {
                            $status = '200 OK'
                            $body = [IO.File]::ReadAllBytes($candidate)
                        }
                    }
                    $header = "HTTP/1.1 $status$crlf" +
                        "Content-Length: $($body.Length)$crlf" +
                        "Connection: close$crlf" +
                        "Content-Type: application/octet-stream$crlf$crlf"
                    $headerBytes = [Text.Encoding]::ASCII.GetBytes($header)
                    $stream.Write($headerBytes, 0, $headerBytes.Length)
                    if ($body.Length -gt 0) {
                        $stream.Write($body, 0, $body.Length)
                    }
                    $stream.Flush()
                    $reader.Dispose()
                } catch {
                } finally {
                    $client.Close()
                }
            }
        } finally {
            $listener.Stop()
        }
    }
    $readyUntil = [DateTime]::UtcNow.AddSeconds(15)
    while (-not (Test-Path -LiteralPath $portFile) -and [DateTime]::UtcNow -lt $readyUntil) {
        if ($serverJob.State -eq 'Failed') {
            Receive-Job -Job $serverJob | Out-Host
            throw 'local static server failed to start'
        }
        Start-Sleep -Milliseconds 100
    }
    if (-not (Test-Path -LiteralPath $portFile)) {
        throw 'local static server did not report its ephemeral port'
    }
    $server = 'http://127.0.0.1:' + [IO.File]::ReadAllText($portFile).Trim()
    $env:PARALLAX_SERVER = $server
    $env:PARALLAX_REHEARSAL_SERVER = $server

    $reachable = $false
    for ($i = 0; $i -lt 30 -and -not $reachable; $i++) {
        try {
            $null = Invoke-WebRequest -Uri "$server/download/latest/manifest.json" -UseBasicParsing -TimeoutSec 2
            $reachable = $true
        } catch {
            Start-Sleep -Milliseconds 150
        }
    }
    if (-not $reachable) {
        throw 'local static server did not answer on loopback'
    }
    Write-Host "PASS local static release server listening at $server"

    Invoke-RehearsalTest 'check'

    $newCliBytes = [IO.File]::ReadAllBytes($newCli)
    $tampered = [byte[]]$newCliBytes.Clone()
    $tampered[0] = $tampered[0] -bxor 1
    [IO.File]::WriteAllBytes($newCli, $tampered)
    Invoke-RehearsalTest 'tampered-binary'
    [IO.File]::WriteAllBytes($newCli, $newCliBytes)

    $goodSignature = [IO.File]::ReadAllText($latestSignature)
    $replacement = if ($goodSignature[0] -eq 'A') { 'B' } else { 'A' }
    [IO.File]::WriteAllText($latestSignature, $replacement + $goodSignature.Substring(1), [Text.UTF8Encoding]::new($false))
    Invoke-RehearsalTest 'bad-signature'
    [IO.File]::WriteAllText($latestSignature, $goodSignature, [Text.UTF8Encoding]::new($false))

    $newDaemonBytes = [IO.File]::ReadAllBytes($newDaemon)
    [IO.File]::WriteAllBytes($newDaemon, $newDaemonBytes[0..([Math]::Max(0, [int]($newDaemonBytes.Length / 2) - 1))])
    Invoke-RehearsalTest 'interrupted'
    [IO.File]::WriteAllBytes($newDaemon, $newDaemonBytes)

    Invoke-RehearsalTest 'install'
    Set-LatestRelease '9.9.1' $oldRelease
    Invoke-RehearsalTest 'rollback'

    # Exercise the automatic worker's real check/install function directly. The timed process restart is a separate
    # boundary: it calls the installed CLI to refresh Windows registration, which this machine must not modify.
    foreach ($name in @('parallax.exe', 'parallaxd.exe')) {
        Copy-Item -LiteralPath (Join-Path $oldRelease "windows-x86_64/$name") -Destination (Join-Path $installDir $name) -Force
    }
    foreach ($name in @('parallax.old.exe', 'parallaxd.old.exe', 'parallax.old-trial.json', 'parallaxd.old-trial.json')) {
        $leftover = Join-Path $installDir $name
        if (Test-Path -LiteralPath $leftover) {
            Remove-Item -LiteralPath $leftover -Force
        }
    }
    Set-LatestRelease '9.9.2' $newRelease
    $env:PARALLAX_REHEARSAL_SCENARIO = ''
    Invoke-Checked 'daemon automatic check/install worker path' {
        cargo test --locked -p parallax-agent --bin parallaxd automatic_worker_check_installs_without_interactive_input -- --ignored --nocapture
    }

    Write-Host 'SKIP parallax update --check / parallax update: Windows install_dir resolves through the OS Known Folder API. No supported install-directory override exists; this script will not touch the real install.'
    Write-Host 'SKIP full daemon timer/restart: restart refreshes the Windows Run/Apps registration through the installed CLI. The automatic worker check/install function passed above without starting a daemon or editing registry state.'
    Write-Host 'PASS offline update rehearsal completed; all created files and processes were confined to the temporary sandbox.'
} catch {
    $failed = $true
    Write-Host "FAIL rehearsal: $($_.Exception.Message)" -ForegroundColor Red
    throw
} finally {
    if ($serverJob) {
        Stop-Job -Job $serverJob -ErrorAction SilentlyContinue
        Remove-Job -Job $serverJob -Force -ErrorAction SilentlyContinue
    }
    if ($pushedLocation) {
        Pop-Location
    }
    foreach ($name in $envNames) {
        if ($null -eq $savedEnv[$name]) {
            Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue
        } else {
            Set-Item -LiteralPath "Env:$name" -Value $savedEnv[$name]
        }
    }
    if (Test-Path -LiteralPath $sandbox) {
        $resolved = [IO.Path]::GetFullPath($sandbox)
        if ($resolved.StartsWith($tmpPrefix, [StringComparison]::OrdinalIgnoreCase) -and
            $resolved -like '*parallax-update-rehearsal-*') {
            Remove-Item -LiteralPath $resolved -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

if ($failed) {
    exit 1
}
