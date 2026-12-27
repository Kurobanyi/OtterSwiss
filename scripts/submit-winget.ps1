<#
.SYNOPSIS
Valida el manifiesto WinGet de OtterSwiss y opcionalmente envía el PR a microsoft/winget-pkgs mediante wingetcreate.

.DESCRIPTION
Sin el modificador -Submit solo valida el manifiesto YAML con `winget validate` y muestra los comandos exactos.
Con -Submit ejecuta `wingetcreate submit` (requiere tener wingetcreate instalado y token de GitHub configurado).
#>
[CmdletBinding()]
param(
    [string]$ManifestPath = (Join-Path $PSScriptRoot "..\packaging\winget\Kurobanyi.OtterSwiss.yaml"),
    [switch]$Submit
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$resolved = (Resolve-Path -LiteralPath $ManifestPath).Path
Write-Host "Manifiesto WinGet: $resolved"

$content = Get-Content -LiteralPath $resolved -Raw -Encoding UTF8
if ($content -notmatch "PackageIdentifier:\s*Kurobanyi\.OtterSwiss") {
    throw "PackageIdentifier inesperado en $resolved"
}
if ($content -match "PackageVersion:\s*([0-9]+\.[0-9]+\.[0-9]+)") {
    $version = $Matches[1]
} else {
    throw "No se encontró PackageVersion en $resolved"
}
if ($content -match "InstallerSha256:\s*([0-9A-Fa-f]{64})") {
    $sha = $Matches[1].ToUpperInvariant()
} else {
    throw "InstallerSha256 inválido o vacío en $resolved"
}

Write-Host "Versión detectada: $version"
Write-Host "SHA-256 fijado:    $sha"

if (Get-Command winget -ErrorAction SilentlyContinue) {
    Write-Host "Ejecutando: winget validate --manifest `"$resolved`""
    & winget validate --manifest $resolved
    if ($LASTEXITCODE -ne 0) {
        throw "winget validate falló con código $LASTEXITCODE"
    }
    Write-Host "Validación WinGet superada." -ForegroundColor Green
} else {
    Write-Warning "winget no está disponible en PATH; se omitió 'winget validate'."
}

if (-not $Submit) {
    Write-Host ""
    Write-Host "Modo solo validación. Para publicar en microsoft/winget-pkgs ejecuta:" -ForegroundColor Cyan
    Write-Host "  wingetcreate submit `"$resolved`""
    Write-Host "o vuelve a ejecutar este script con -Submit."
    exit 0
}

if (-not (Get-Command wingetcreate -ErrorAction SilentlyContinue)) {
    throw "No se encontró 'wingetcreate'. Instálalo con: winget install Microsoft.WingetCreate"
}

Write-Host "Enviando manifiesto a microsoft/winget-pkgs con wingetcreate…"
& wingetcreate submit $resolved
if ($LASTEXITCODE -ne 0) {
    throw "wingetcreate submit falló con código $LASTEXITCODE"
}
