# One-command user install for Windows (PowerShell): builds photodrop with
# cargo and installs it under %LOCALAPPDATA%\Programs\photodrop.
$ErrorActionPreference = "Stop"

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "cargo not found — install Rust from https://rustup.rs first"
}
if (-not (Get-Command curl.exe -ErrorAction SilentlyContinue)) {
    Write-Warning "curl.exe not found — photodrop uploads need curl (Windows 10 1803+ ships it)"
}

Push-Location $PSScriptRoot
try {
    Write-Host "building photodrop..."
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    $dest = Join-Path $env:LOCALAPPDATA "Programs\photodrop"
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    Copy-Item "target\release\photodrop.exe" (Join-Path $dest "photodrop.exe") -Force
    Write-Host "installed to $dest\photodrop.exe"
    Write-Host "next: photodrop creds add -   (paste an oauth_token, see README)"
    Write-Host "note: add $dest to your PATH if 'photodrop' is not recognized"
} finally {
    Pop-Location
}
