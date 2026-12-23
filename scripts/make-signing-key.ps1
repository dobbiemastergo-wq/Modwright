# Makes the key that Modwright's updates are signed with, and helps put it on GitHub.
# Run it once. RELEASING.md explains what the key is for.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$folder = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Modwright signing key'
$key = Join-Path $folder 'modwright-update.key'
$page = 'https://github.com/dobbiemastergo-wq/Modwright/settings/secrets/actions/new'
$tool = 'https://github.com/tauri-apps/tauri/releases/download/tauri-cli-v2.13.1/cargo-tauri-x86_64-pc-windows-msvc.zip'

# A second key would lock out everyone who has the first, so an existing one is kept.
if (-not (Test-Path $key)) {
    $temp = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
    New-Item -ItemType Directory -Force $temp, $folder | Out-Null
    Invoke-WebRequest $tool -OutFile "$temp\tauri.zip" -UseBasicParsing
    Expand-Archive "$temp\tauri.zip" $temp
    & "$temp\cargo-tauri.exe" signer generate --ci -w $key | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "The key couldn't be made." }
    Remove-Item -Recurse -Force $temp
}

# The build machine tests this script up to here.
if (-not $env:CI) {
    Get-Content $key -Raw | Set-Clipboard
    Start-Process "$page"
    Write-Host ''
    Write-Host 'GitHub is opening. The PRIVATE key is on your clipboard.'
    Write-Host '  Name:    TAURI_SIGNING_PRIVATE_KEY'
    Write-Host '  Secret:  press Ctrl+V, then click Add secret'
    Read-Host 'Press Enter here when that is done' | Out-Null
    Get-Content "$key.pub" -Raw | Set-Clipboard
    Write-Host ''
    Write-Host 'Now the PUBLIC key is on your clipboard. Paste that one to Claude.'
    Write-Host "Keep a private backup of this folder: $folder"
}
