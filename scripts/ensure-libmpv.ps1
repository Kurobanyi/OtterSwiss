<#
.SYNOPSIS
Verifica que `libmpv-2.dll` (LGPL x64) exista en el directorio destino (`target\debug` por defecto)
y lo descarga automáticamente desde `zhongfly/mpv-winbuild` si falta.
#>
param(
    [string]$TargetDir = "target\debug"
)

$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
$dest = Join-Path $TargetDir "libmpv-2.dll"

if (Test-Path $dest) {
    Write-Output "libmpv-2.dll ya existe en $dest ($((Get-Item $dest).Length) bytes)."
    exit 0
}

Write-Output "Descargando libmpv-2.dll (LGPL x64) desde zhongfly/mpv-winbuild..."
$rel = Invoke-RestMethod "https://api.github.com/repos/zhongfly/mpv-winbuild/releases/latest" -Headers @{ "User-Agent" = "OtterSwiss-Dev" }
$asset = $rel.assets | Where-Object { $_.name -match '^mpv-dev-lgpl-x86_64-\d{8}-git-[0-9a-f]+\.7z$' } | Select-Object -First 1
if (-not $asset) {
    throw "No se encontró mpv-dev-lgpl-x86_64 en zhongfly/mpv-winbuild"
}

$tmp = Join-Path $env:TEMP "mpv-dev-lgpl.7z"
$extDir = Join-Path $env:TEMP "mpv-dev-lgpl-ext"
if (Test-Path $extDir) { Remove-Item -Recurse -Force $extDir }
New-Item -ItemType Directory -Force -Path $extDir | Out-Null

Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $tmp
tar -xf $tmp -C $extDir
$dll = Get-ChildItem -Path $extDir -Filter "libmpv-2.dll" -Recurse | Select-Object -First 1
if (-not $dll) {
    throw "libmpv-2.dll no se encontró dentro del archivo descargado"
}

Copy-Item $dll.FullName $dest -Force
Remove-Item $tmp -Force -ErrorAction SilentlyContinue
Remove-Item $extDir -Recurse -Force -ErrorAction SilentlyContinue
Write-Output "libmpv-2.dll listo en $dest ($((Get-Item $dest).Length) bytes)."
