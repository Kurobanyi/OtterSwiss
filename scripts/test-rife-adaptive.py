"""Run with target/debug/vs/python.exe scripts/test-rife-adaptive.py."""
import json
import sys
from fractions import Fraction
from pathlib import Path
import vapoursynth as vs

root = Path(__file__).resolve().parents[1]
script = (root / "src/core/player/rife_live.vpy").read_text(encoding="utf8")
model = Path(sys.executable).parent / "models/rife-v4.17_lite_ensembleFalse"
core = vs.core
mode = sys.argv[1] if len(sys.argv) > 1 else "vulkan"
assert mode in ("off", "required", "vulkan")


def check(rate, height=810, cap=False):
    a = core.std.BlankClip(width=1920, height=1080, format=vs.YUV420P10,
                           color=[256, 512, 512], length=240, fpsnum=rate.numerator,
                           fpsden=rate.denominator)
    b = core.std.BlankClip(a, color=[288, 512, 512])
    source = core.std.Interleave([a, b]).std.AssumeFPS(src=a)
    opts = dict(model_path=str(model), inference_height=height, cap_720p=cap, fsr=mode)
    exec(script, dict(video_in=source, user_data=json.dumps(opts), container_fps=float(rate)))
    out = vs.get_output().clip
    expected = 2 * rate if rate == 20 else 60
    size = (1280, 720) if cap else (1920, 1080)
    assert (out.width, out.height) == size
    assert out.fps == expected and out.num_frames == source.num_frames * expected // rate
    for n in (0, 1, 2, 3, 4, 5, 10, 17, 70, 201, 399, 400):
        f = out.get_frame(n)
        assert f.props["_DurationNum"] * expected == f.props["_DurationDen"]
    if not cap:
        for i in (0, 1, 2, 3, 4, 5, 8, 120, 239, 400):
            slot = int(Fraction(i * expected, 1) / rate + Fraction(1, 2))
            for plane in range(3):
                assert bytes(out.get_frame(slot)[plane]) == bytes(source.get_frame(i)[plane])
    print(rate, "->", out.fps, size, height, "OK", flush=True)
    vs.clear_output()


for fps in (Fraction(24000, 1001), 24, 25, Fraction(30000, 1001), 30, 20):
    check(fps)
check(24, 768)
check(24, 720)
check(24, 900)
check(24, None, True)
