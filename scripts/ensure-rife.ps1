param(
    [string]$TargetDir = "target\debug"
)

$ErrorActionPreference = "Stop"

$rifeDir = Join-Path $TargetDir "rife"
$rifeExe = Join-Path $rifeDir "rife-ncnn-vulkan.exe"
$ffmpegExe = Join-Path $rifeDir "ffmpeg.exe"

if ((Test-Path $rifeExe) -and (Test-Path $ffmpegExe)) {
    Write-Host "rife-ncnn-vulkan.exe y ffmpeg.exe ya existen en $rifeDir"
    exit 0
}

New-Item -ItemType Directory -Force -Path $rifeDir | Out-Null

if (-not (Test-Path $rifeExe)) {
    Write-Host "Descargando rife-ncnn-vulkan (nihui/rife-ncnn-vulkan)..."
    $rel = Invoke-RestMethod "https://api.github.com/repos/nihui/rife-ncnn-vulkan/releases/latest" -Headers @{ "User-Agent" = "OtterSwiss-Dev" }
    $asset = $rel.assets | Where-Object { $_.name -like "*windows.zip" } | Select-Object -First 1
    if (-not $asset) {
        throw "No se encontró el asset windows.zip en nihui/rife-ncnn-vulkan"
    }
    $zip = Join-Path $env:TEMP "otterswiss_rife_dev.zip"
    $ext = Join-Path $env:TEMP "otterswiss_rife_dev_ext"
    if (Test-Path $ext) { Remove-Item $ext -Recurse -Force }
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zip
    Expand-Archive -Path $zip -DestinationPath $ext -Force
    $inner = Get-ChildItem -Path $ext -Directory | Select-Object -First 1
    $srcRoot = if ($inner -and (Test-Path (Join-Path $inner.FullName "rife-ncnn-vulkan.exe"))) { $inner.FullName } else { $ext }
    Copy-Item -Path (Join-Path $srcRoot "*") -Destination $rifeDir -Recurse -Force
    Remove-Item $zip -Force -ErrorAction SilentlyContinue
    Remove-Item $ext -Recurse -Force -ErrorAction SilentlyContinue
}

if (-not (Test-Path $ffmpegExe)) {
    Write-Host "Descargando ffmpeg.exe LGPL x64 (BtbN/FFmpeg-Builds)..."
    $rel = Invoke-RestMethod "https://api.github.com/repos/BtbN/FFmpeg-Builds/releases/latest" -Headers @{ "User-Agent" = "OtterSwiss-Dev" }
    $asset = $rel.assets | Where-Object { $_.name -like "*win64-lgpl.zip" } | Select-Object -First 1
    if (-not $asset) {
        throw "No se encontró el asset win64-lgpl.zip en BtbN/FFmpeg-Builds"
    }
    $zip = Join-Path $env:TEMP "otterswiss_ffmpeg_dev.zip"
    $ext = Join-Path $env:TEMP "otterswiss_ffmpeg_dev_ext"
    if (Test-Path $ext) { Remove-Item $ext -Recurse -Force }
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zip
    Expand-Archive -Path $zip -DestinationPath $ext -Force
    $ff = Get-ChildItem -Path $ext -Filter "ffmpeg.exe" -Recurse | Select-Object -First 1
    if (-not $ff) {
        throw "ffmpeg.exe no estaba dentro del archivo descargado"
    }
    Copy-Item $ff.FullName $ffmpegExe -Force
    Remove-Item $zip -Force -ErrorAction SilentlyContinue
    Remove-Item $ext -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host "RIFE + FFmpeg listos en $rifeDir"
