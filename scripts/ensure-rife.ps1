param(
    [string]$TargetDir = "target\debug"
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
Add-Type -AssemblyName System.IO.Compression.FileSystem

$RifeUrl = "https://github.com/nihui/rife-ncnn-vulkan/releases/download/20221029/rife-ncnn-vulkan-20221029-windows.zip"
$RifeSha256 = "d8e4d772d26cd8006ef0ad0bc82eb191b53c68677d1ae2f42506d74cbbbea606"

$FfmpegUrl = "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-12-23-12-40/ffmpeg-n8.1.4-43-gfc652537fd-win64-lgpl-8.1.zip"
$FfmpegSha256 = "9669430b586a37f44e5f112645f287a01ce668e64b8c20daeb0b64fcbcad1bcb"

function Assert-Sha256 {
    param(
        [string]$FilePath,
        [string]$Expected,
        [string]$Label
    )
    $actual = (Get-FileHash -Path $FilePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $Expected.ToLowerInvariant()) {
        Remove-Item $FilePath -Force -ErrorAction SilentlyContinue
        throw "SHA-256 inválido para ${Label}: esperado $Expected, obtenido $actual"
    }
}

$rifeDir = Join-Path $TargetDir "rife"
$rifeExe = Join-Path $rifeDir "rife-ncnn-vulkan.exe"
$ffmpegExe = Join-Path $rifeDir "ffmpeg.exe"

if ((Test-Path $rifeExe) -and (Test-Path $ffmpegExe)) {
    Write-Host "rife-ncnn-vulkan.exe y ffmpeg.exe ya existen en $rifeDir"
    exit 0
}

New-Item -ItemType Directory -Force -Path $rifeDir | Out-Null

if (-not (Test-Path $rifeExe)) {
    Write-Host "Descargando rife-ncnn-vulkan fijado (20221029)..."
    $zip = Join-Path $env:TEMP "otterswiss_rife_dev.zip"
    $ext = Join-Path $env:TEMP "otterswiss_rife_dev_ext"
    if (Test-Path $ext) { Remove-Item $ext -Recurse -Force }
    Invoke-WebRequest -Uri $RifeUrl -OutFile $zip
    Assert-Sha256 -FilePath $zip -Expected $RifeSha256 -Label "rife-ncnn-vulkan-20221029-windows.zip"
    [System.IO.Compression.ZipFile]::ExtractToDirectory($zip, $ext)
    $inner = Get-ChildItem -Path $ext -Directory | Select-Object -First 1
    $srcRoot = if ($inner -and (Test-Path (Join-Path $inner.FullName "rife-ncnn-vulkan.exe"))) { $inner.FullName } else { $ext }

    # Extrae únicamente ejecutable, DLLs, LICENSE y los dos modelos usados (rife-v4.6 y rife-anime).
    Copy-Item -Path (Join-Path $srcRoot "rife-ncnn-vulkan.exe") -Destination $rifeDir -Force
    Get-ChildItem -Path $srcRoot -File -Filter "*.dll" | Copy-Item -Destination $rifeDir -Force
    $rifeLicense = Join-Path $srcRoot "LICENSE"
    if (Test-Path $rifeLicense) {
        Copy-Item -Path $rifeLicense -Destination $rifeDir -Force
    }
    foreach ($model in @("rife-v4.6", "rife-anime")) {
        $modelSrc = Join-Path $srcRoot $model
        if (Test-Path $modelSrc) {
            Copy-Item -Path $modelSrc -Destination (Join-Path $rifeDir $model) -Recurse -Force
        }
    }

    Remove-Item $zip -Force -ErrorAction SilentlyContinue
    Remove-Item $ext -Recurse -Force -ErrorAction SilentlyContinue
}

if (-not (Test-Path $ffmpegExe)) {
    Write-Host "Descargando ffmpeg.exe LGPL x64 fijado (n8.1.4-43-gfc652537fd)..."
    $zip = Join-Path $env:TEMP "otterswiss_ffmpeg_dev.zip"
    $ext = Join-Path $env:TEMP "otterswiss_ffmpeg_dev_ext"
    if (Test-Path $ext) { Remove-Item $ext -Recurse -Force }
    Invoke-WebRequest -Uri $FfmpegUrl -OutFile $zip
    Assert-Sha256 -FilePath $zip -Expected $FfmpegSha256 -Label "ffmpeg-n8.1.4-43-gfc652537fd-win64-lgpl-8.1.zip"
    [System.IO.Compression.ZipFile]::ExtractToDirectory($zip, $ext)
    $ff = Get-ChildItem -Path $ext -Filter "ffmpeg.exe" -Recurse | Select-Object -First 1
    if (-not $ff) {
        Remove-Item $zip -Force -ErrorAction SilentlyContinue
        Remove-Item $ext -Recurse -Force -ErrorAction SilentlyContinue
        throw "ffmpeg.exe no estaba dentro del archivo descargado"
    }
    Copy-Item $ff.FullName $ffmpegExe -Force
    Remove-Item $zip -Force -ErrorAction SilentlyContinue
    Remove-Item $ext -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host "RIFE + FFmpeg verificados y listos en $rifeDir"
