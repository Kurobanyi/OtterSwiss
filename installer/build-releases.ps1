<#
.SYNOPSIS
Compila las dos ediciones oficiales de OtterSwiss:
  1. GitHub (default): con auto-actualizador de GitHub e instalador Inno Setup.
  2. Microsoft Store (--features ms-store): sin auto-actualizador, lista para empaquetar en MSIX.
#>
$ErrorActionPreference = "Stop"

$cargoToml = Get-Content -Raw "Cargo.toml"
if ($cargoToml -notmatch 'version\s*=\s*"([^"]+)"') {
    throw "No se pudo leer la versión en Cargo.toml"
}
$version = $Matches[1]

New-Item -ItemType Directory -Force -Path "dist" | Out-Null

Write-Host "==> [1/2] Compilando build GitHub (v$version)..." -ForegroundColor Cyan
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if (Get-Command iscc -ErrorAction SilentlyContinue) {
    Write-Host "==> Generando instalador Inno Setup..." -ForegroundColor Cyan
    iscc installer\otterswiss.iss
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} else {
    Write-Warning "Inno Setup (iscc) no encontrado en PATH; binarios listos en target\release."
}

Write-Host "==> [2/2] Compilando build Microsoft Store (v$version, --features ms-store)..." -ForegroundColor Cyan
cargo build --release --locked --features ms-store --target-dir target-store
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$stage = Join-Path "dist" "OtterSwiss-Store-v$version-x64"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force -Path $stage | Out-Null

Copy-Item "target-store\release\otter_swiss.exe" $stage
Copy-Item "target-store\release\otterswiss-player.exe" $stage
Copy-Item "target-store\release\otterswiss-audio.exe" $stage
if (Test-Path "target-store\release\libmpv-2.dll") {
    Copy-Item "target-store\release\libmpv-2.dll" $stage
} elseif (Test-Path "target\release\libmpv-2.dll") {
    Copy-Item "target\release\libmpv-2.dll" $stage
}
if (Test-Path "THIRD_PARTY_NOTICES.md") { Copy-Item "THIRD_PARTY_NOTICES.md" $stage }
if (Test-Path "docs\STORE.md") { Copy-Item "docs\STORE.md" $stage }

$storeZip = "dist\OtterSwiss-Store-v$version-x64.zip"
Compress-Archive -Path "$stage\*" -DestinationPath $storeZip -Force

if (Get-Command iscc -ErrorAction SilentlyContinue) {
    Write-Host "==> Generando instalador silencioso Microsoft Store..." -ForegroundColor Cyan
    iscc /DStoreEdition installer\otterswiss.iss
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

Write-Host "Listo:" -ForegroundColor Green
Write-Host "  GitHub:          target\release\ (y dist\OtterSwiss-Setup-v$version.exe si iscc está disponible)"
Write-Host "  Microsoft Store: $storeZip (y dist\OtterSwiss-Store-Setup-v$version.exe si iscc está disponible)"
