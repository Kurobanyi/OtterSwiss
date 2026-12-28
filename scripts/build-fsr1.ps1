# Build the private x64 FSR bridge from the pinned MIT shader sources.
param([string]$TargetDir = "target\debug")
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$src = Join-Path $root "src\core\player\fsr1"
$target = [IO.Path]::GetFullPath($TargetDir)
$vs = Join-Path $target "vs"
$obj = Join-Path $target "fsr1-build"
New-Item -ItemType Directory -Force -Path $vs,$obj | Out-Null
$kits = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
$fxc = Get-ChildItem -Path "$kits\*\x64\fxc.exe" | Sort-Object FullName -Descending | Select-Object -First 1
if (!$fxc) { throw "Windows SDK fxc.exe not found" }
$shader = Join-Path $src "scale.hlsl"
foreach ($pass in @("easu","rcas")) {
    $extra = if ($pass -eq "easu") { @("/D","EASU=1") } else { @() }
    & $fxc.FullName /nologo /T cs_5_0 /E main /O3 /Fh (Join-Path $obj "${pass}_bytecode.h") /Vn "${pass}_bytecode" @extra $shader
    if ($LASTEXITCODE -ne 0) { throw "FSR shader compilation failed: $pass" }
}
$vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
$install = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (!$install) { throw "Visual Studio C++ tools not found" }
$dev = Join-Path $install "Common7\Tools\VsDevCmd.bat"
$cpp = Join-Path $src "scale.cpp"
$dll = Join-Path $vs "otter-fsr1.dll"
$cmd = 'call "' + $dev + '" -arch=x64 -host_arch=x64 && cl /nologo /std:c++17 /O2 /EHsc /MT /LD /I"' + $obj + '" /Fo"' + (Join-Path $obj 'scale.obj') + '" "' + $cpp + '" /link d3d11.lib /OUT:"' + $dll + '" /IMPLIB:"' + (Join-Path $obj 'scale.lib') + '"'
& cmd.exe /d /c $cmd
if ($LASTEXITCODE -ne 0) { throw "FSR bridge compilation failed" }
