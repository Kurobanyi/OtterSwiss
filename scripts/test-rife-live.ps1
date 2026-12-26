<#
.SYNOPSIS
PASO 1 (Prototipo): prueba RIFE en vivo dentro de libmpv-2.dll + VapourSynth R82 en Windows
(p. ej. RX 5600 XT) a 1080p y 720p, midiendo `estimated-vf-fps`, `frame-drop-count` y
`vo-delayed-frame-count` sin escribir fotogramas ni vídeos en disco.

.EXAMPLE
powershell -ExecutionPolicy Bypass -File scripts\test-rife-live.ps1 -VideoPath "C:\Videos\muestra_1080p.mkv" -Seconds 20
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$VideoPath,
    [string]$TargetDir = "target\debug",
    [int]$Seconds = 20
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $VideoPath -PathType Leaf)) {
    throw "No existe el vídeo de prueba: $VideoPath"
}

$repoRoot = Split-Path -Parent $PSScriptRoot
$resolvedTarget = if ([System.IO.Path]::IsPathRooted($TargetDir)) { $TargetDir } else { Join-Path $repoRoot $TargetDir }

# Asegura libmpv-2.dll fijado y <TargetDir>\vs\ con Python 3.12.10 + VapourSynth R82 + MiscFilters + RIFE r9_mod_v33
& (Join-Path $PSScriptRoot "ensure-libmpv.ps1") -TargetDir $resolvedTarget
& (Join-Path $PSScriptRoot "ensure-vapoursynth.ps1") -TargetDir $resolvedTarget

$mpvDll = Join-Path $resolvedTarget "libmpv-2.dll"
$vsDir = Join-Path $resolvedTarget "vs"
$vsscriptDll = Join-Path $vsDir "Lib\site-packages\vapoursynth\vsscript.dll"
$miscDll = Join-Path $vsDir "Lib\site-packages\vapoursynth\plugins\MiscFilters.dll"
$rifeDll = Join-Path $vsDir "Lib\site-packages\vapoursynth\plugins\librife_windows_x86-64.dll"
$modelDir = Join-Path $vsDir "models\rife-v4.6_ensembleFalse"
$vpyPath = Join-Path $vsDir "rife_live.vpy"

foreach ($f in @($mpvDll, $vsscriptDll, $miscDll, $rifeDll, $vpyPath)) {
    if (-not (Test-Path -LiteralPath $f)) {
        throw "Falta archivo requerido: $f"
    }
}

$csharp = @"
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class RifeLiveBench {
    private const uint LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR = 0x00000100;
    private const uint LOAD_LIBRARY_SEARCH_SYSTEM32 = 0x00000800;

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr LoadLibraryExW(string lpLibFileName, IntPtr hFile, uint dwFlags);

    [DllImport("kernel32.dll", CharSet = CharSet.Ansi, SetLastError = true)]
    private static extern IntPtr GetProcAddress(IntPtr hModule, string procName);

    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate IntPtr MpvCreateFn();
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate int MpvInitializeFn(IntPtr ctx);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate void MpvTerminateDestroyFn(IntPtr ctx);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate int MpvSetOptionStringFn(IntPtr ctx, byte[] name, byte[] value);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate int MpvCommandFn(IntPtr ctx, IntPtr[] args);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate IntPtr MpvGetPropertyStringFn(IntPtr ctx, byte[] name);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate void MpvFreeFn(IntPtr data);

    private static byte[] Utf8Z(string s) {
        var bytes = Encoding.UTF8.GetBytes(s);
        var res = new byte[bytes.Length + 1];
        Buffer.BlockCopy(bytes, 0, res, 0, bytes.Length);
        return res;
    }

    private static string MpvLenQuote(string s) {
        int len = Encoding.UTF8.GetByteCount(s);
        return "%" + len.ToString(CultureInfo.InvariantCulture) + "%" + s;
    }

    private static string GetProp(MpvGetPropertyStringFn getFn, MpvFreeFn freeFn, IntPtr ctx, string name) {
        IntPtr ptr = getFn(ctx, Utf8Z(name));
        if (ptr == IntPtr.Zero) return "";
        try {
            int len = 0;
            while (Marshal.ReadByte(ptr, len) != 0) len++;
            var buf = new byte[len];
            Marshal.Copy(ptr, buf, 0, len);
            return Encoding.UTF8.GetString(buf);
        } finally {
            freeFn(ptr);
        }
    }

    private static int RunCmd(MpvCommandFn cmdFn, IntPtr ctx, params string[] parts) {
        var ptrs = new IntPtr[parts.Length + 1];
        try {
            for (int i = 0; i < parts.Length; i++) {
                var b = Utf8Z(parts[i]);
                ptrs[i] = Marshal.AllocHGlobal(b.Length);
                Marshal.Copy(b, 0, ptrs[i], b.Length);
            }
            ptrs[parts.Length] = IntPtr.Zero;
            return cmdFn(ctx, ptrs);
        } finally {
            for (int i = 0; i < parts.Length; i++) {
                if (ptrs[i] != IntPtr.Zero) Marshal.FreeHGlobal(ptrs[i]);
            }
        }
    }

    public static string RunCase(
        string mpvDll,
        string vsDir,
        string vsscriptDll,
        string vpyPath,
        string userDataJson,
        string videoPath,
        int durationSecs
    ) {
        uint flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
        if (LoadLibraryExW(System.IO.Path.Combine(vsDir, "python312.dll"), IntPtr.Zero, flags) == IntPtr.Zero) {
            throw new Exception("LoadLibraryExW falló para python312.dll (Win32=" + Marshal.GetLastWin32Error() + ")");
        }
        if (LoadLibraryExW(System.IO.Path.Combine(vsDir, "python3.dll"), IntPtr.Zero, flags) == IntPtr.Zero) {
            throw new Exception("LoadLibraryExW falló para python3.dll (Win32=" + Marshal.GetLastWin32Error() + ")");
        }
        IntPtr vsMod = LoadLibraryExW(vsscriptDll, IntPtr.Zero, flags);
        if (vsMod == IntPtr.Zero) {
            throw new Exception("LoadLibraryExW falló para VSScript.dll (Win32=" + Marshal.GetLastWin32Error() + ")");
        }
        IntPtr mpvMod = LoadLibraryExW(mpvDll, IntPtr.Zero, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
        if (mpvMod == IntPtr.Zero) {
            throw new Exception("LoadLibraryExW falló para libmpv-2.dll (Win32=" + Marshal.GetLastWin32Error() + ")");
        }

        var mpvCreate = Marshal.GetDelegateForFunctionPointer<MpvCreateFn>(GetProcAddress(mpvMod, "mpv_create"));
        var mpvInit = Marshal.GetDelegateForFunctionPointer<MpvInitializeFn>(GetProcAddress(mpvMod, "mpv_initialize"));
        var mpvDestroy = Marshal.GetDelegateForFunctionPointer<MpvTerminateDestroyFn>(GetProcAddress(mpvMod, "mpv_terminate_destroy"));
        var mpvSetOpt = Marshal.GetDelegateForFunctionPointer<MpvSetOptionStringFn>(GetProcAddress(mpvMod, "mpv_set_option_string"));
        var mpvCmd = Marshal.GetDelegateForFunctionPointer<MpvCommandFn>(GetProcAddress(mpvMod, "mpv_command"));
        var mpvGetProp = Marshal.GetDelegateForFunctionPointer<MpvGetPropertyStringFn>(GetProcAddress(mpvMod, "mpv_get_property_string"));
        var mpvFree = Marshal.GetDelegateForFunctionPointer<MpvFreeFn>(GetProcAddress(mpvMod, "mpv_free"));

        IntPtr ctx = mpvCreate();
        if (ctx == IntPtr.Zero) throw new Exception("mpv_create falló");
        try {
            mpvSetOpt(ctx, Utf8Z("vo"), Utf8Z("gpu-next,gpu"));
            mpvSetOpt(ctx, Utf8Z("gpu-api"), Utf8Z("d3d11"));
            mpvSetOpt(ctx, Utf8Z("hwdec"), Utf8Z("auto-copy-safe"));
            mpvSetOpt(ctx, Utf8Z("video-sync"), Utf8Z("display-vdrop"));
            mpvSetOpt(ctx, Utf8Z("interpolation"), Utf8Z("yes"));
            mpvSetOpt(ctx, Utf8Z("tscale"), Utf8Z("oversample"));
            mpvSetOpt(ctx, Utf8Z("mute"), Utf8Z("yes"));
            mpvSetOpt(ctx, Utf8Z("ytdl"), Utf8Z("no"));
            mpvSetOpt(ctx, Utf8Z("load-scripts"), Utf8Z("no"));
            mpvSetOpt(ctx, Utf8Z("osc"), Utf8Z("no"));

            int rc = mpvInit(ctx);
            if (rc < 0) throw new Exception("mpv_initialize falló: " + rc);

            string vfSpec = "@rife:vapoursynth=file=" + MpvLenQuote(vpyPath)
                + ":buffered-frames=4:concurrent-frames=4:user-data=" + MpvLenQuote(userDataJson);
            int vfRc = RunCmd(mpvCmd, ctx, "vf", "add", vfSpec);
            if (vfRc < 0) throw new Exception("vf add @rife falló: " + vfRc);

            int loadRc = RunCmd(mpvCmd, ctx, "loadfile", videoPath);
            if (loadRc < 0) throw new Exception("loadfile falló: " + loadRc);

            // Calentamiento inicial (compilación de shaders Vulkan + llenado de buffer)
            Thread.Sleep(4000);

            double srcFps = 0.0;
            double.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "container-fps"), NumberStyles.Float, CultureInfo.InvariantCulture, out srcFps);
            var samples = new List<double>();
            long startDrops = 0;
            long.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "frame-drop-count"), NumberStyles.Integer, CultureInfo.InvariantCulture, out startDrops);

            for (int i = 0; i < durationSecs; i++) {
                Thread.Sleep(1000);
                double vfFps = 0.0;
                if (double.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "estimated-vf-fps"), NumberStyles.Float, CultureInfo.InvariantCulture, out vfFps) && vfFps > 0.1) {
                    samples.Add(vfFps);
                }
            }

            long endDrops = 0;
            long.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "frame-drop-count"), NumberStyles.Integer, CultureInfo.InvariantCulture, out endDrops);
            long delayed = 0;
            long.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "vo-delayed-frame-count"), NumberStyles.Integer, CultureInfo.InvariantCulture, out delayed);
            string vfActive = GetProp(mpvGetProp, mpvFree, ctx, "vf");

            double avgFps = 0.0;
            double minFps = 0.0;
            if (samples.Count > 0) {
                minFps = samples[0];
                foreach (var v in samples) {
                    avgFps += v;
                    if (v < minFps) minFps = v;
                }
                avgFps /= samples.Count;
            }
            double targetFps = srcFps > 1.0 ? srcFps * 2.0 : 48.0;
            long deltaDrops = Math.Max(0, endDrops - startDrops);
            bool ok = vfActive.IndexOf("vapoursynth", StringComparison.OrdinalIgnoreCase) >= 0
                && avgFps >= targetFps * 0.92
                && deltaDrops <= Math.Max(3, durationSecs / 5);

            return string.Format(
                CultureInfo.InvariantCulture,
                "estado={0} | src_fps={1:F3} | objetivo_2x={2:F3} | avg_vf_fps={3:F2} | min_vf_fps={4:F2} | drops={5} | vo_delayed={6} | vf={7}",
                ok ? "OK" : "INSUFICIENTE",
                srcFps,
                targetFps,
                avgFps,
                minFps,
                deltaDrops,
                delayed,
                vfActive
            );
        } finally {
            mpvDestroy(ctx);
        }
    }
}
"@

Add-Type -TypeDefinition $csharp -Language CSharp

foreach ($case in @(
    @{ Name = "1080p (nativo)"; Cap720p = $false },
    @{ Name = "720p (cap_720p)"; Cap720p = $true }
)) {
    Write-Host ""
    Write-Host "=== Probando RIFE en vivo: $($case.Name) durante ${Seconds}s ===" -ForegroundColor Cyan
    $ud = @{
        model_path = $modelDir
        misc_dll   = $miscDll
        rife_dll   = $rifeDll
        cap_720p   = $case.Cap720p
        matrix     = "bt.709"
        gpu_thread = 2
    } | ConvertTo-Json -Compress

    $res = [RifeLiveBench]::RunCase($mpvDll, $vsDir, $vsscriptDll, $vpyPath, $ud, (Resolve-Path -LiteralPath $VideoPath).Path, $Seconds)
    Write-Host $res
}
