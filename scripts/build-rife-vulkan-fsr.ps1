<# Build from the pinned RIFE/ncnn sources, without installing system drivers.
   Requires Python, Git, CMake, Ninja and an x64 Visual Studio developer shell.
   Writes the binary in the selected portable vs directory. #>
param([string]$TargetDir = "target\debug")
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$target = [IO.Path]::GetFullPath($TargetDir)
$source = Join-Path $target "rife-vulkan-source"
$build = Join-Path $target "rife-vulkan-build"
$revision = "c3ec6aabc07c8fa37a4f58d7fed9e2ad1fc1b13f"
function Check-Exit { if ($LASTEXITCODE -ne 0) { throw "Command failed: exit $LASTEXITCODE" } }
New-Item -ItemType Directory -Force -Path $target | Out-Null
if (!(Test-Path -LiteralPath $source)) {
    git clone --filter=blob:none --no-checkout https://github.com/styler00dollar/VapourSynth-RIFE-ncnn-Vulkan.git $source
    Check-Exit
    git -C $source sparse-checkout set RIFE subprojects
    Check-Exit
}
git -C $source checkout --detach $revision
Check-Exit
# Reset only the three generated files, inside this disposable pinned checkout.
git -C $source restore --source=$revision -- RIFE/rife.h RIFE/rife.cpp RIFE/plugin.cpp
Check-Exit
git -C $source submodule update --init --recursive
Check-Exit
python (Join-Path $PSScriptRoot "prepare-rife-vulkan-fsr.py") $source
Check-Exit
Copy-Item -LiteralPath (Join-Path $root "src/core/player/fsr1/native-CMakeLists.txt") -Destination (Join-Path $source "CMakeLists.txt") -Force
cmake -S $source -B $build -G Ninja -DCMAKE_BUILD_TYPE=Release
Check-Exit
cmake --build $build --target check-fsr-shaders --parallel 4
Check-Exit
cmake --build $build --target otter-rife-vulkan --parallel 4
Check-Exit
$vs = Join-Path $target "vs"
New-Item -ItemType Directory -Force -Path $vs | Out-Null
$dll = Join-Path $vs "otter-rife-vulkan.dll"
Copy-Item -LiteralPath (Join-Path $build "otter-rife-vulkan.dll") -Destination $dll -Force
$hash = (Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath "$dll.sha256" -Value $hash -Encoding ascii
$notices = Join-Path $vs "third-party"
New-Item -ItemType Directory -Force -Path $notices | Out-Null
Copy-Item -LiteralPath (Join-Path $source "subprojects/ncnn/LICENSE.txt") -Destination (Join-Path $notices "NCNN-LICENSE.txt") -Force
Copy-Item -LiteralPath (Join-Path $source "subprojects/ncnn/glslang/LICENSE.txt") -Destination (Join-Path $notices "GLSLANG-LICENSE.txt") -Force
Write-Host "Native RIFE + FSR: $dll ($hash)"
