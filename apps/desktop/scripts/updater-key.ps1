# Makes the key that signs desktop updates, once. Run it yourself: .\apps\desktop\scripts\updater-key.ps1
# The private key goes to your home folder and to the repository's GitHub secrets. The public key goes into
# tauri.conf.json, which you then commit. Keep a copy of the private key somewhere safe: installed apps accept only
# updates signed with it, so losing it means everyone has to install the next version by hand.
$ErrorActionPreference = 'Stop'
$app = Split-Path $PSScriptRoot -Parent
$key = Join-Path $HOME '.tauri\parallax-updater.key'
$config = Join-Path $app 'src-tauri\tauri.conf.json'

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw 'The GitHub CLI (gh) is needed to store the secrets.' }
if (Test-Path $key) { throw "$key exists already. It is not overwritten: installed apps may depend on it." }
if (-not (Get-Content -Raw $config).Contains('"pubkey": ""')) { throw 'tauri.conf.json already has an updater key.' }
New-Item -ItemType Directory -Force (Split-Path $key) | Out-Null

Push-Location $app
try {
    if (-not (Test-Path 'node_modules\@tauri-apps\cli')) { npm ci --no-audit --no-fund }
    Write-Host 'The next step asks for a password for the key. Enter alone means none.'
    npm run --silent tauri -- signer generate -w $key
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $key)) { throw 'The key was not made.' }
} finally {
    Pop-Location
}

Get-Content -Raw $key | gh secret set TAURI_SIGNING_PRIVATE_KEY
if ($LASTEXITCODE -ne 0) { throw 'The secret TAURI_SIGNING_PRIVATE_KEY was not stored.' }
$secure = Read-Host -AsSecureString 'Type that password once more for GitHub (Enter if none)'
$password = [System.Net.NetworkCredential]::new('', $secure).Password
if ($password) {
    $password | gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD
    if ($LASTEXITCODE -ne 0) { throw 'The secret TAURI_SIGNING_PRIVATE_KEY_PASSWORD was not stored.' }
}

$public = (Get-Content -Raw "$key.pub").Trim()
$text = (Get-Content -Raw $config).Replace('"pubkey": ""', "`"pubkey`": `"$public`"")
Set-Content -Path $config -Value $text -NoNewline
Write-Host "Done. Private key: $key (back it up). Now commit tauri.conf.json."
