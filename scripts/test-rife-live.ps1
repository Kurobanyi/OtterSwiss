<#
.SYNOPSIS
Comprueba la salida 1080p60 de libmpv y el avance real con audio silenciado (TST-03).
Usar una fuente CFR 1080p de 23,976, 24, 25, 29,97 o 30 FPS.

.EXAMPLE
powershell -ExecutionPolicy Bypass -File scripts\test-rife-live.ps1 -VideoPath "C:\Videos\muestra_1080p.mkv" -Seconds 20
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$VideoPath,
    [string]$TargetDir = "target\debug",
    [ValidateRange(8, 3600)][int]$Seconds = 30,
    [ValidateRange(0, 86400)][int]$StartAt = 0,
    [ValidateSet(720,768,810,900,1080)][int]$Height = 810,
    [ValidateSet("off","required","vulkan")][string]$Fsr = "vulkan"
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
$modelDir = Join-Path $vsDir "models\rife-v4.17_lite_ensembleFalse"
$vpyPath = Join-Path $vsDir "rife_live.vpy"

foreach ($f in @($mpvDll, $vsscriptDll, $miscDll, $rifeDll, $vpyPath)) {
    if (-not (Test-Path -LiteralPath $f)) {
        throw "Falta archivo requerido: $f"
    }
}

$csharp = @"
using System;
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
            mpvSetOpt(ctx, Utf8Z("video-sync"), Utf8Z("audio"));
            mpvSetOpt(ctx, Utf8Z("interpolation"), Utf8Z("no"));
            mpvSetOpt(ctx, Utf8Z("start"), Utf8Z("$StartAt"));
            mpvSetOpt(ctx, Utf8Z("mute"), Utf8Z("yes"));
            mpvSetOpt(ctx, Utf8Z("ytdl"), Utf8Z("no"));
            mpvSetOpt(ctx, Utf8Z("load-scripts"), Utf8Z("no"));
            mpvSetOpt(ctx, Utf8Z("osc"), Utf8Z("no"));

            int rc = mpvInit(ctx);
            if (rc < 0) throw new Exception("mpv_initialize falló: " + rc);

            string vfSpec = "@rife:vapoursynth=file=" + MpvLenQuote(vpyPath)
                + ":buffered-frames=8:concurrent-frames=8:user-data=" + MpvLenQuote(userDataJson);
            int vfRc = RunCmd(mpvCmd, ctx, "vf", "add", vfSpec);
            if (vfRc < 0) throw new Exception("vf add @rife falló: " + vfRc);

            int loadRc = RunCmd(mpvCmd, ctx, "loadfile", videoPath);
            if (loadRc < 0) throw new Exception("loadfile falló: " + loadRc);

            // Calentamiento inicial (compilación de shaders Vulkan + llenado de buffer)
            Thread.Sleep(4000);

            double srcFps = 0.0;
            double.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "container-fps"), NumberStyles.Float, CultureInfo.InvariantCulture, out srcFps);

            var sw = System.Diagnostics.Stopwatch.StartNew();
            bool hasBaseline = false;
            double prevWall = 0.0;
            double prevPos = 0.0;
            long prevDrops = 0;

            double expectedMediaSecs = 0.0;
            double actualMediaSecs = 0.0;
            double slowStreakSecs = 0.0;
            double maxSlowStreakSecs = 0.0;
            long activeDrops = 0;
            int valid = 0;
            double maxSync = 0, fps = 0;
            string size = "";
            long firstDecoderDrops = -1, decoderDrops = 0;

            for (int i = 0; i < durationSecs; i++) {
                Thread.Sleep(1000);
                double nowWall = sw.Elapsed.TotalSeconds;

                bool paused = GetProp(mpvGetProp, mpvFree, ctx, "pause") == "yes";
                bool seeking = GetProp(mpvGetProp, mpvFree, ctx, "seeking") == "yes";
                bool buffering = GetProp(mpvGetProp, mpvFree, ctx, "paused-for-cache") == "yes"
                    || GetProp(mpvGetProp, mpvFree, ctx, "core-idle") == "yes";
                bool eofReached = GetProp(mpvGetProp, mpvFree, ctx, "eof-reached") == "yes";

                double pos = 0.0;
                bool hasPos = double.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "time-pos"), NumberStyles.Float, CultureInfo.InvariantCulture, out pos);
                double dur = 0.0;
                bool hasDur = double.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "duration"), NumberStyles.Float, CultureInfo.InvariantCulture, out dur);
                double speed = 1.0;
                if (!double.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "speed"), NumberStyles.Float, CultureInfo.InvariantCulture, out speed) || speed <= 0.05) {
                    speed = 1.0;
                }
                long drops = 0;
                long.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "frame-drop-count"), NumberStyles.Integer, CultureInfo.InvariantCulture, out drops);

                bool nearEof = eofReached || (hasPos && hasDur && dur > 0.5 && pos >= dur - 0.5);
                if (paused || seeking || buffering || nearEof || !hasPos) {
                    hasBaseline = false;
                    slowStreakSecs = 0.0;
                    continue;
                }

                size = GetProp(mpvGetProp, mpvFree, ctx, "video-out-params/w") + "x" +
                    GetProp(mpvGetProp, mpvFree, ctx, "video-out-params/h");
                double sync;
                bool hasDecoder = long.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "decoder-frame-drop-count"), out decoderDrops);
                if (hasDecoder && firstDecoderDrops < 0) firstDecoderDrops = decoderDrops;
                if (hasDecoder && size == "1920x1080"
                    && double.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "estimated-vf-fps"), NumberStyles.Float, CultureInfo.InvariantCulture, out fps)
                    && Math.Abs(fps - 60) < 0.1
                    && double.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "avsync"), NumberStyles.Float, CultureInfo.InvariantCulture, out sync)) {
                    valid++;
                    maxSync = Math.Max(maxSync, Math.Abs(sync));
                }
                if (!hasBaseline) {
                    hasBaseline = true;
                    prevWall = nowWall;
                    prevPos = pos;
                    prevDrops = drops;
                    continue;
                }

                double dt = nowWall - prevWall;
                double dPos = pos - prevPos;
                long dDrops = Math.Max(0, drops - prevDrops);
                double expected = dt * speed;

                prevWall = nowWall;
                prevPos = pos;
                prevDrops = drops;

                // Salto discontinuo en time-pos: reanclar sin penalizar.
                if (dPos < -0.25 || dPos > expected * 2.5 + 1.0) {
                    slowStreakSecs = 0.0;
                    continue;
                }

                expectedMediaSecs += expected;
                actualMediaSecs += dPos;
                activeDrops += dDrops;

                bool progressTooSlow = dPos < expected * 0.85;
                bool dropsGrowing = dDrops >= Math.Max(1, (long)Math.Floor(dt));
                if (progressTooSlow || dropsGrowing) {
                    slowStreakSecs += dt;
                    if (slowStreakSecs > maxSlowStreakSecs) {
                        maxSlowStreakSecs = slowStreakSecs;
                    }
                } else {
                    slowStreakSecs = 0.0;
                }
            }

            long delayed = 0;
            long.TryParse(GetProp(mpvGetProp, mpvFree, ctx, "vo-delayed-frame-count"), NumberStyles.Integer, CultureInfo.InvariantCulture, out delayed);
            string vfActive = GetProp(mpvGetProp, mpvFree, ctx, "vf");

            double progressRatio = expectedMediaSecs > 0.1 ? (actualMediaSecs / expectedMediaSecs) : 0.0;
            bool ok = vfActive.IndexOf("vapoursynth", StringComparison.OrdinalIgnoreCase) >= 0
                && expectedMediaSecs >= 5.0
                && valid == durationSecs && maxSync < 0.050
                && activeDrops == 0 && decoderDrops == firstDecoderDrops
                && Math.Abs(progressRatio - 1) < 0.01
                && maxSlowStreakSecs < 5.0;

            return string.Format(
                CultureInfo.InvariantCulture,
                "estado={0} | src_fps={1:F3} | avance={2:F1}% ({3:F2}s/{4:F2}s) | max_racha_lenta={5:F1}s | drops={6} | vo_delayed={7} | salida={8}@{9:F3} | max_av_ms={10:F2} | decoder_drops={11} | muestras_60={12}",
                ok ? "OK" : "INSUFICIENTE",
                srcFps,
                progressRatio * 100.0,
                actualMediaSecs,
                expectedMediaSecs,
                maxSlowStreakSecs,
                activeDrops,
                delayed,
                size, fps, maxSync * 1000, decoderDrops - firstDecoderDrops, valid
            );
        } finally {
            mpvDestroy(ctx);
        }
    }
}
"@

Add-Type -TypeDefinition $csharp -Language CSharp

$ud = @{
    model_path = $modelDir
    misc_dll   = $miscDll
    rife_dll   = $rifeDll
    cap_720p   = $false
    inference_height = $Height
    fsr = $Fsr
    matrix     = "bt.709"
    gpu_thread = 3
} | ConvertTo-Json -Compress

Write-Host "RIFE Lite, inferencia ${Height}p, FSR=$Fsr, inicio ${StartAt}s"
$res = [RifeLiveBench]::RunCase($mpvDll, $vsDir, $vsscriptDll, $vpyPath, $ud, (Resolve-Path -LiteralPath $VideoPath).Path, $Seconds)
Write-Host $res
if (-not $res.StartsWith("estado=OK")) { exit 1 }
