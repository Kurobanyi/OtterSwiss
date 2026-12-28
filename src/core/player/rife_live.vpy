# OtterSwiss Player — RIFE en vivo por VapourSynth (100% en memoria, sin escritura en disco).
# Recibe rutas y opciones en JSON mediante la variable `user_data` de mpv.

import json
import os
import vapoursynth as vs

core = vs.core

raw_ud = globals().get("user_data", "")
if isinstance(raw_ud, (bytes, bytearray)):
    raw_ud = raw_ud.decode("utf-8", errors="replace")
opts = json.loads(raw_ud) if raw_ud else {}

model_path = opts.get("model_path", "")
misc_dll = opts.get("misc_dll", "")
rife_dll = opts.get("rife_dll", "")
cap_720p = bool(opts.get("cap_720p", False))
matrix_hint = str(opts.get("matrix", "")).strip().lower()
gpu_thread = int(opts.get("gpu_thread", 2))

if not hasattr(core, "misc") and misc_dll and os.path.isfile(misc_dll):
    core.std.LoadPlugin(path=misc_dll)
if not hasattr(core, "rife") and rife_dll and os.path.isfile(rife_dll):
    core.std.LoadPlugin(path=rife_dll)

clip = video_in
inference_height = opts.get("inference_height")

# Mapeo de matriz de color (mpv video-params/colormatrix -> estándar zimg/VapourSynth).
MATRIX_MAP = {
    "bt.709": 1,
    "709": 1,
    "fcc": 4,
    "bt.470bg": 5,
    "470bg": 5,
    "bt.601": 6,
    "smpte170m": 6,
    "170m": 6,
    "smpte-240m": 7,
    "240m": 7,
    "bt.2020-ncl": 9,
    "bt.2020": 9,
    "2020ncl": 9,
    "bt.2020-cl": 10,
}

if matrix_hint in MATRIX_MAP:
    matrix = MATRIX_MAP[matrix_hint]
else:
    matrix = 1 if (clip.width >= 1280 or clip.height >= 720) else 6

# Opción de interpolar a 720p manteniendo relación de aspecto y dimensiones pares.
if cap_720p and clip.height > 720:
    target_h = 720
    target_w = max(2, int(round(clip.width * (720.0 / float(clip.height)) / 2.0)) * 2)
    clip = core.resize.Bicubic(clip, width=target_w, height=target_h)

# En modo adaptativo solo los cuadros sintetizados pasan por el escalado.
original = None
if not cap_720p and inference_height in (900, 810) and clip.height > inference_height:
    original = clip
    target_w = max(2, round(clip.width * inference_height / clip.height / 2) * 2)
    clip = core.resize.Bicubic(clip, width=target_w, height=inference_height)

# misc.SCDetect requiere formato YUV o Gray.
if clip.format is None or clip.format.color_family == vs.RGB:
    clip = core.resize.Bicubic(clip, format=vs.YUV420P10, matrix=matrix)

# Detección de cortes de escena (propiedad _SceneChangeNext usada por core.rife.RIFE con sc=True).
clip = core.misc.SCDetect(clip=clip, threshold=0.15)

# Conversión a RGBS respetando la matriz de color de entrada.
clip = core.resize.Bicubic(clip, format=vs.RGBS, matrix_in=matrix)

# Interpolación 2x en GPU Vulkan con el modelo fijado.
clip = core.rife.RIFE(
    clip,
    model_path=model_path,
    factor_num=2,
    factor_den=1,
    gpu_thread=max(1, min(gpu_thread, 4)),
    sc=True,
)

# Regreso a YUV420P10 preservando la matriz de color original.
clip = core.resize.Bicubic(clip, format=vs.YUV420P10, matrix=matrix)

if original is not None:
    # SelectEvery e Interleave ajustan las duraciones de forma inversa.
    mid = core.std.SelectEvery(clip, cycle=2, offsets=[1])
    mid = core.resize.Spline36(mid, width=original.width, height=original.height)
    rgb = original.format is not None and original.format.color_family == vs.RGB
    base = core.resize.Bicubic(original, format=vs.YUV420P10, **({"matrix": matrix} if rgb else {}))
    clip = core.std.Interleave([base, mid])

clip.set_output()
