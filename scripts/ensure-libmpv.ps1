<#
.SYNOPSIS
Verifica que `libmpv-2.dll` (LGPL x64) exista en el directorio destino (`target\debug` por defecto)
y descarga la versión fijada verificada por SHA-256 si falta.
#>
param(
    [string]$TargetDir = "target\debug"
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$LibmpvUrl = "https://github.com/zhongfly/mpv-winbuild/releases/download/2026-12-23-af4a2cd749/mpv-dev-lgpl-x86_64-20261223-git-af4a2cd749.7z"
$LibmpvSha256 = "832335f33d41f659cd246e0497b931c7ce3c315dd6cb76718ba999bedf9c7774"

New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
$dest = Join-Path $TargetDir "libmpv-2.dll"

if (Test-Path $dest) {
    Write-Output "libmpv-2.dll ya existe en $dest ($((Get-Item $dest).Length) bytes)."
    exit 0
}

Write-Output "Descargando libmpv-2.dll fijado (2026-12-23-af4a2cd749, LGPL x64)..."
$tmp = Join-Path $env:TEMP "mpv-dev-lgpl.7z"
$extDir = Join-Path $env:TEMP "mpv-dev-lgpl-ext"
if (Test-Path $extDir) { Remove-Item -Recurse -Force $extDir }
New-Item -ItemType Directory -Force -Path $extDir | Out-Null

Invoke-WebRequest -Uri $LibmpvUrl -OutFile $tmp
$actual = (Get-FileHash -Path $tmp -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actual -ne $LibmpvSha256) {
    Remove-Item $tmp -Force -ErrorAction SilentlyContinue
    throw "SHA-256 inválido para libmpv-dev-lgpl: esperado $LibmpvSha256, obtenido $actual"
}

if (Get-Command 7z -ErrorAction SilentlyContinue) {
    7z e $tmp "-o$extDir" "libmpv-2.dll" -r -y | Out-Null
} else {
    tar -xf $tmp -C $extDir
}
$dll = Get-ChildItem -Path $extDir -Filter "libmpv-2.dll" -Recurse | Select-Object -First 1
if (-not $dll) {
    Remove-Item $tmp -Force -ErrorAction SilentlyContinue
    Remove-Item $extDir -Recurse -Force -ErrorAction SilentlyContinue
    throw "libmpv-2.dll no se encontró dentro del archivo descargado"
}

Copy-Item $dll.FullName $dest -Force
Remove-Item $tmp -Force -ErrorAction SilentlyContinue
Remove-Item $extDir -Recurse -Force -ErrorAction SilentlyContinue
Write-Output "libmpv-2.dll listo en $dest ($((Get-Item $dest).Length) bytes)."
