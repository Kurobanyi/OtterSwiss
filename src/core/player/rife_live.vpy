# OtterSwiss Player — RIFE en vivo por VapourSynth (100% en memoria, sin escritura en disco).
# Recibe rutas y opciones en JSON mediante la variable `user_data` de mpv.

import json
import os
import ctypes
import threading
from fractions import Fraction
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
gpu_thread = int(opts.get("gpu_thread", 3))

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

# mpv puede entregar video_in sin FPS. Usar las tasas CFR habituales sin
# redondear 24000/1001 a 24. Para tiempos desconocidos se mantiene el 2x.
fps = globals().get("container_fps") or float(clip.fps)
rates = (Fraction(24000, 1001), 24, 25, Fraction(30000, 1001), 30)
source_rate = next((rate for rate in rates if abs(fps - rate) < 0.002), None)
ratio = Fraction(60, 1) / source_rate if source_rate else Fraction(2, 1)

if cap_720p and clip.height > 720:
    width = max(2, round(clip.width * 360 / clip.height) * 2)
    clip = core.resize.Bicubic(clip, width=width, height=720)

original = clip
if not cap_720p and inference_height in (900, 810, 768, 720) and clip.height > inference_height:
    width = max(2, round(clip.width * inference_height / clip.height / 2) * 2)
    clip = core.resize.Bicubic(clip, width=width, height=inference_height)

# misc.SCDetect requiere formato YUV o Gray.
if clip.format is None or clip.format.color_family == vs.RGB:
    clip = core.resize.Bicubic(clip, format=vs.YUV420P10, matrix=matrix)

# Detección de cortes de escena (propiedad _SceneChangeNext usada por core.rife.RIFE con sc=True).
clip = core.misc.SCDetect(clip=clip, threshold=0.15)

# Conversión a RGBS respetando la matriz de color de entrada.
clip = core.resize.Bicubic(clip, format=vs.RGBS, matrix_in=matrix)

fsr_mode = opts.get("fsr", "off")
reduced = (clip.width, clip.height) != (original.width, original.height)
native = fsr_mode == "vulkan" and reduced
if native:
    portable_dir = os.path.realpath(os.path.dirname(os.path.dirname(model_path)))
    plugin_path = os.path.realpath(os.path.join(portable_dir, "otter-rife-vulkan.dll"))
    if os.path.normcase(os.path.dirname(plugin_path)) != os.path.normcase(portable_dir):
        raise RuntimeError("FSR Vulkan: DLL fuera del entorno portable")
    if not hasattr(core, "otterrife"):
        core.std.LoadPlugin(path=plugin_path)
    rife_filter = core.otterrife.RIFE
    native_dims = dict(fsr_width=original.width, fsr_height=original.height)
else:
    rife_filter = core.rife.RIFE
    native_dims = {}

# Interpolación en GPU Vulkan con el modelo fijado.
clip = rife_filter(
    clip,
    model_path=model_path,
    factor_num=ratio.numerator,
    factor_den=ratio.denominator,
    gpu_thread=max(1, min(gpu_thread, 4)),
    sc=True,
    **native_dims,
)
if native and (clip.width, clip.height) != (original.width, original.height):
    raise RuntimeError("FSR Vulkan: dimensiones de salida incorrectas")

# Regreso a YUV420P10 preservando la matriz de color original.
def fsr_upscale(synth, width, height):
    # El puente recibe RGB48 planar, ejecuta los dos shaders oficiales de AMD
    # en D3D11 y solo se evalúa en los huecos seleccionados por FrameEval.
    mode = opts.get("fsr", "auto")
    if mode == "off":
        return None
    synth = core.resize.Point(synth, format=vs.RGB48)
    portable_dir = os.path.realpath(os.path.dirname(os.path.dirname(model_path)))
    dll_path = os.path.realpath(os.path.join(portable_dir, "otter-fsr1.dll"))
    try:
        if os.path.normcase(os.path.dirname(dll_path)) != os.path.normcase(portable_dir):
            raise RuntimeError("FSR 1.0: DLL fuera del entorno portable")
        dll = ctypes.CDLL(dll_path, winmode=0x1100)
        ptr = ctypes.c_void_p
        uint = ctypes.c_uint32
        dll.fsr_create.argtypes = [uint, uint, uint, uint, ctypes.c_float]
        dll.fsr_create.restype = ptr
        dll.fsr_run.argtypes = [ptr, ctypes.POINTER(ptr), ctypes.POINTER(uint),
                                ctypes.POINTER(ptr), ctypes.POINTER(uint)]
        dll.fsr_run.restype = ctypes.c_int
        dll.fsr_destroy.argtypes = [ptr]
        dll.fsr_destroy.restype = None

        class Scaler:
            def __init__(self):
                self.handle = dll.fsr_create(synth.width, synth.height, width, height, 1.0)
                if not self.handle:
                    raise RuntimeError("FSR 1.0: D3D11 no disponible")
                self.lock = threading.Lock()

            def __del__(self):
                if getattr(self, "handle", None):
                    dll.fsr_destroy(self.handle)

            def frame(self, n, f):
                template, src = f
                dst = template.copy()
                src_ptr = (ptr * 3)(*(src.get_read_ptr(i) for i in range(3)))
                dst_ptr = (ptr * 3)(*(dst.get_write_ptr(i) for i in range(3)))
                src_stride = (uint * 3)(*(src.get_stride(i) for i in range(3)))
                dst_stride = (uint * 3)(*(dst.get_stride(i) for i in range(3)))
                with self.lock:
                    if not dll.fsr_run(self.handle, src_ptr, src_stride, dst_ptr, dst_stride):
                        raise RuntimeError("FSR 1.0: error de procesamiento D3D11")
                dst.props.update(src.props)
                return dst

        scaler = Scaler()
        blank = core.std.BlankClip(synth, width=width, height=height, keep=True)
        return core.std.ModifyFrame(blank, clips=[blank, synth], selector=scaler.frame)
    except (OSError, RuntimeError):
        if mode == "required":
            raise
        return None

if clip.height != original.height:
    # FSR 1 trabaja en SDR RGB; si no está disponible, mantener Dev 2.
    scaled = fsr_upscale(clip, original.width, original.height)
    if scaled is not None:
        clip = core.resize.Bicubic(scaled, format=vs.YUV420P10, matrix=matrix)
    else:
        clip = core.resize.Bicubic(clip, format=vs.YUV420P10, matrix=matrix)
        clip = core.resize.Bicubic(clip, width=original.width, height=original.height)
else:
    clip = core.resize.Bicubic(clip, format=vs.YUV420P10, matrix=matrix)

rgb = original.format is not None and original.format.color_family == vs.RGB
base = core.resize.Bicubic(original, format=vs.YUV420P10, **({"matrix": matrix} if rgb else {}))
if source_rate:
    # Reservar la ranura de 60 Hz más cercana a cada original. FrameEval
    # pide a Vulkan solo los huecos restantes (unos 36/s en cine de 24 fps).
    synth = clip

    def pick_frame(n):
        num, den = ratio.numerator, ratio.denominator
        index = (n * den + num // 2) // num
        slot = (index * num + den // 2) // den
        if slot == n and index < base.num_frames:
            return base[index]
        return synth

    clip = core.std.FrameEval(synth, eval=pick_frame, clip_src=[base, synth])
    clip = core.std.AssumeFPS(clip, fpsnum=60, fpsden=1)
else:
    # Conservar las duraciones variables del origen.
    mid = core.std.SelectEvery(clip, cycle=2, offsets=[1])
    clip = core.std.Interleave([base, mid])

clip.set_output()
