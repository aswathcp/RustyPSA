<#
.SYNOPSIS
    Packages RustyPSA into a portable release archive and optionally a Velopack modern installer.
#>
param(
    [string]$Version = "0.1.0",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$Cargo = if (Get-Command cargo -ErrorAction SilentlyContinue) { "cargo" } else { "$env:USERPROFILE\.cargo\bin\cargo.exe" }
$Root = Split-Path -Parent $PSScriptRoot
$DistDir = Join-Path $Root "dist\releases"
$StageDir = Join-Path $DistDir "RustyPSA-v$Version-win64-portable"

if (-not $SkipBuild) {
    Write-Host "Building RustyPSA v$Version (release)..." -ForegroundColor Cyan
    & $Cargo build --release -p rustypsa-ui
    if ($LASTEXITCODE -ne 0) { throw "Cargo build failed." }
}

if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

Copy-Item "$Root\target\release\rustypsa.exe" "$StageDir\rustypsa.exe"
Copy-Item "$Root\assets\icon.ico" "$StageDir\icon.ico"
Copy-Item "$Root\assets\icon.png" "$StageDir\icon.png"
Copy-Item "$Root\README.md" "$StageDir\README.md"
Copy-Item "$Root\LICENSE-MIT" "$StageDir\LICENSE-MIT"
Copy-Item "$Root\LICENSE-APACHE" "$StageDir\LICENSE-APACHE"

$ZipPath = Join-Path $DistDir "RustyPSA-v$Version-win64-portable.zip"
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path "$StageDir\*" -DestinationPath $ZipPath
Write-Host "Portable archive created: $ZipPath" -ForegroundColor Green

# Optional Velopack modern auto-updating installer (dark/animated setup with delta updates)
if (Get-Command vpk -ErrorAction SilentlyContinue) {
    Write-Host "Velopack CLI detected! Packaging modern installer..." -ForegroundColor Cyan
    vpk pack `
        --packId "RustyPSA" `
        --packTitle "RustyPSA - Power System Analysis Suite" `
        --packVersion $Version `
        --packDir $StageDir `
        --mainExe "rustypsa.exe" `
        --icon "$Root\assets\icon.ico" `
        --outputDir "$DistDir\velopack"
    if ($LASTEXITCODE -ne 0) { throw "Velopack packaging failed." }
    Write-Host "Velopack installer created in: $DistDir\velopack" -ForegroundColor Green
} else {
    Write-Host "Tip: Install Velopack CLI ('dotnet tool install -g vpk') to build the animated auto-updating Setup.exe installer." -ForegroundColor Yellow
}
