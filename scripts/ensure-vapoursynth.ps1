<#
.SYNOPSIS
Instala y verifica por SHA-256 el entorno portable de VapourSynth + Python 3.12 + MiscFilters +
VapourSynth-RIFE-ncnn-Vulkan (`r9_mod_v33`, modelo `rife-v4.17_lite_ensembleFalse`) en `<TargetDir>\vs\`.
#>
param(
    [string]$TargetDir = "target\debug"
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
Add-Type -AssemblyName System.IO.Compression.FileSystem

# Versiones y SHA-256 fijados (sin get-pip ni descargas sin hash).
$PythonUrl = "https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip"
$PythonSha256 = "4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3"

$VsUrl = "https://github.com/vapoursynth/vapoursynth/releases/download/R82/VapourSynth64-Portable-R82.zip"
$VsSha256 = "f97ea50c4c9f778eeac4bc4e3e43f86fb3b71787371d06e584e0c47f396874ca"
$VsWheelRel = "wheel/vapoursynth-82-cp312-abi3-win_amd64.whl"

$MiscUrl = "https://github.com/vapoursynth/vs-miscfilters-obsolete/releases/download/R2/miscfilters-r2.7z"
$MiscSha256 = "54cf54c4d66151c01c1c663ed0d47ca99c7f1b0a94927bd99b35362c02172bd2"

$RifePluginUrl = "https://github.com/styler00dollar/VapourSynth-RIFE-ncnn-Vulkan/releases/download/r9_mod_v33/librife_windows_x86-64.dll"
$RifePluginSha256 = "36a25b471be88e6f915320c818022dc8657dd9beac22a8c3158bd7f4260cc410"

$RifeCommit = "c3ec6aabc07c8fa37a4f58d7fed9e2ad1fc1b13f"
$ModelParamUrl = "https://raw.githubusercontent.com/styler00dollar/VapourSynth-RIFE-ncnn-Vulkan/$RifeCommit/models/rife-v4.17_lite_ensembleFalse/flownet.param"
$ModelParamSha256 = "9f1018d743a40d774b5b2276bf7fdcf99417df2ef1486563f61723ae15bc149d"
$ModelBinUrl = "https://raw.githubusercontent.com/styler00dollar/VapourSynth-RIFE-ncnn-Vulkan/$RifeCommit/models/rife-v4.17_lite_ensembleFalse/flownet.bin"
$ModelBinSha256 = "3dfff8bc1bf8b95ea999baa44742d181936edca8b2dfda1231790dd64463c320"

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

$repoRoot = Split-Path -Parent $PSScriptRoot
$srcVpy = Join-Path $repoRoot "src\core\player\rife_live.vpy"
if (-not (Test-Path $srcVpy)) {
    throw "No se encontró el script fuente $srcVpy"
}

$vsDir = Join-Path $TargetDir "vs"
$sitePackages = Join-Path $vsDir "Lib\site-packages"
$vsPkgDir = Join-Path $sitePackages "vapoursynth"
$pluginsDir = Join-Path $vsPkgDir "plugins"
$modelDir = Join-Path $vsDir "models\rife-v4.17_lite_ensembleFalse"

$vsscriptDll = Join-Path $vsPkgDir "vsscript.dll"
$pythonDll = Join-Path $vsDir "python312.dll"
$miscDll = Join-Path $pluginsDir "MiscFilters.dll"
$rifeDll = Join-Path $pluginsDir "librife_windows_x86-64.dll"
$modelParam = Join-Path $modelDir "flownet.param"
$modelBin = Join-Path $modelDir "flownet.bin"
$destVpy = Join-Path $vsDir "rife_live.vpy"

New-Item -ItemType Directory -Force -Path $vsDir, $sitePackages, $pluginsDir, $modelDir | Out-Null
Copy-Item -Path $srcVpy -Destination $destVpy -Force
& (Join-Path $PSScriptRoot "build-fsr1.ps1") -TargetDir $TargetDir

if ((Test-Path $vsscriptDll) -and (Test-Path $pythonDll) -and (Test-Path $miscDll) -and (Test-Path $rifeDll) -and (Test-Path $modelParam) -and (Test-Path $modelBin)) {
    Write-Host "Entorno VapourSynth + RIFE en vivo ya existe en $vsDir"
    exit 0
}

# 1. Python 3.12.10 embeddable x64
if (-not (Test-Path $pythonDll)) {
    Write-Host "Descargando Python 3.12.10 embeddable x64..."
    $pyZip = Join-Path $env:TEMP "otterswiss_py312_embed.zip"
    Invoke-WebRequest -Uri $PythonUrl -OutFile $pyZip
    Assert-Sha256 -FilePath $pyZip -Expected $PythonSha256 -Label "python-3.12.10-embed-amd64.zip"
    $archive = [System.IO.Compression.ZipFile]::OpenRead($pyZip)
    try {
        foreach ($entry in $archive.Entries) {
            if ([string]::IsNullOrEmpty($entry.Name)) { continue }
            $outPath = Join-Path $vsDir $entry.FullName
            $outParent = Split-Path -Parent $outPath
            if ($outParent) { New-Item -ItemType Directory -Force -Path $outParent | Out-Null }
            [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $outPath, $true)
        }
    } finally {
        $archive.Dispose()
    }
    Remove-Item $pyZip -Force -ErrorAction SilentlyContinue
}

# Configura python312._pth sin BOM para aislar sys.path exclusivamente en <vs>\
$pthPath = Join-Path $vsDir "python312._pth"
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($pthPath, "python312.zip`r`n.`r`nLib\site-packages`r`n", $utf8NoBom)

# 2. VapourSynth R82 Portable x64 (extraído directamente desde el wheel cp312-abi3 sin pip)
if (-not (Test-Path $vsscriptDll)) {
    Write-Host "Descargando VapourSynth R82 Portable x64..."
    $vsZip = Join-Path $env:TEMP "otterswiss_vs_r82.zip"
    $whlTmp = Join-Path $env:TEMP "otterswiss_vs_r82.whl"
    Invoke-WebRequest -Uri $VsUrl -OutFile $vsZip
    Assert-Sha256 -FilePath $vsZip -Expected $VsSha256 -Label "VapourSynth64-Portable-R82.zip"

    $outer = [System.IO.Compression.ZipFile]::OpenRead($vsZip)
    try {
        $whlEntry = $outer.Entries | Where-Object { $_.FullName -ieq $VsWheelRel } | Select-Object -First 1
        if (-not $whlEntry) {
            throw "No se encontró $VsWheelRel dentro de VapourSynth64-Portable-R82.zip"
        }
        [System.IO.Compression.ZipFileExtensions]::ExtractToFile($whlEntry, $whlTmp, $true)
    } finally {
        $outer.Dispose()
    }

    $whl = [System.IO.Compression.ZipFile]::OpenRead($whlTmp)
    try {
        foreach ($entry in $whl.Entries) {
            if ([string]::IsNullOrEmpty($entry.Name)) { continue }
            # Omite símbolos .pdb, cabeceras de compilación y pkgconfig para reducir peso del instalador.
            if ($entry.FullName.EndsWith(".pdb", [System.StringComparison]::OrdinalIgnoreCase)) { continue }
            if ($entry.FullName.StartsWith("vapoursynth/include/", [System.StringComparison]::OrdinalIgnoreCase)) { continue }
            if ($entry.FullName.StartsWith("vapoursynth/pkgconfig/", [System.StringComparison]::OrdinalIgnoreCase)) { continue }
            $rel = $entry.FullName.Replace('/', '\')
            $outPath = Join-Path $sitePackages $rel
            $outParent = Split-Path -Parent $outPath
            if ($outParent) { New-Item -ItemType Directory -Force -Path $outParent | Out-Null }
            [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $outPath, $true)
        }
    } finally {
        $whl.Dispose()
    }

    Remove-Item $vsZip -Force -ErrorAction SilentlyContinue
    Remove-Item $whlTmp -Force -ErrorAction SilentlyContinue
}

# 3. MiscFilters R2 (misc.SCDetect)
if (-not (Test-Path $miscDll)) {
    Write-Host "Descargando MiscFilters R2 (LGPL-2.1)..."
    $miscArchive = Join-Path $env:TEMP "otterswiss_miscfilters_r2.7z"
    $miscExt = Join-Path $env:TEMP "otterswiss_miscfilters_r2_ext"
    if (Test-Path $miscExt) { Remove-Item $miscExt -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $miscExt | Out-Null
    Invoke-WebRequest -Uri $MiscUrl -OutFile $miscArchive
    Assert-Sha256 -FilePath $miscArchive -Expected $MiscSha256 -Label "miscfilters-r2.7z"

    if (Get-Command 7z -ErrorAction SilentlyContinue) {
        7z x $miscArchive "-o$miscExt" -y | Out-Null
    } else {
        tar -xf $miscArchive -C $miscExt
    }

    $candidates = Get-ChildItem -Path $miscExt -Filter "*MiscFilters*.dll" -Recurse
    $picked = $candidates | Where-Object { $_.FullName -match "(win64|x64|64)" } | Select-Object -First 1
    if (-not $picked) {
        $picked = $candidates | Select-Object -First 1
    }
    if (-not $picked) {
        Remove-Item $miscArchive -Force -ErrorAction SilentlyContinue
        Remove-Item $miscExt -Recurse -Force -ErrorAction SilentlyContinue
        throw "MiscFilters.dll x64 no se encontró dentro de miscfilters-r2.7z"
    }
    Copy-Item -Path $picked.FullName -Destination $miscDll -Force
    Remove-Item $miscArchive -Force -ErrorAction SilentlyContinue
    Remove-Item $miscExt -Recurse -Force -ErrorAction SilentlyContinue
}

# 4. librife_windows_x86-64.dll (r9_mod_v33)
if (-not (Test-Path $rifeDll)) {
    Write-Host "Descargando librife_windows_x86-64.dll (r9_mod_v33)..."
    $tmpDll = Join-Path $env:TEMP "otterswiss_librife_r9_mod_v33.dll"
    Invoke-WebRequest -Uri $RifePluginUrl -OutFile $tmpDll
    Assert-Sha256 -FilePath $tmpDll -Expected $RifePluginSha256 -Label "librife_windows_x86-64.dll"
    Copy-Item -Path $tmpDll -Destination $rifeDll -Force
    Remove-Item $tmpDll -Force -ErrorAction SilentlyContinue
}

# 5. Modelo rife-v4.17_lite_ensembleFalse (commit fijado de r9_mod_v33)
if (-not (Test-Path $modelParam)) {
    Write-Host "Descargando modelo rife-v4.17_lite_ensembleFalse/flownet.param..."
    $tmpParam = Join-Path $env:TEMP "otterswiss_rife_v417lite_flownet.param"
    Invoke-WebRequest -Uri $ModelParamUrl -OutFile $tmpParam
    Assert-Sha256 -FilePath $tmpParam -Expected $ModelParamSha256 -Label "flownet.param"
    Copy-Item -Path $tmpParam -Destination $modelParam -Force
    Remove-Item $tmpParam -Force -ErrorAction SilentlyContinue
}

if (-not (Test-Path $modelBin)) {
    Write-Host "Descargando modelo rife-v4.17_lite_ensembleFalse/flownet.bin..."
    $tmpBin = Join-Path $env:TEMP "otterswiss_rife_v417lite_flownet.bin"
    Invoke-WebRequest -Uri $ModelBinUrl -OutFile $tmpBin
    Assert-Sha256 -FilePath $tmpBin -Expected $ModelBinSha256 -Label "flownet.bin"
    Copy-Item -Path $tmpBin -Destination $modelBin -Force
    Remove-Item $tmpBin -Force -ErrorAction SilentlyContinue
}

Write-Host "Entorno VapourSynth + RIFE en vivo verificado y listo en $vsDir"
