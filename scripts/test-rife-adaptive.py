"""Run with target/debug/vs/python.exe scripts/test-rife-adaptive.py."""
import json
import sys
from pathlib import Path
from time import perf_counter
import vapoursynth as vs

root = Path(__file__).resolve().parents[1]
script = (root / "src/core/player/rife_live.vpy").read_text(encoding="utf8")
model = Path(sys.executable).parent / "models/rife-v4.6_ensembleFalse"
core = vs.core
a = core.std.BlankClip(width=1920, height=1080, format=vs.YUV420P10,
                       color=[256, 512, 512], length=60, fpsnum=24)
b = core.std.BlankClip(a, color=[288, 512, 512])
source = core.std.Interleave([a, b]).std.AssumeFPS(fpsnum=24)
for height in (None, 900, 810):
    opts = dict(model_path=str(model), inference_height=height)
    exec(script, dict(video_in=source, user_data=json.dumps(opts)))
    out = vs.get_output().clip
    assert (out.width, out.height, out.fps, out.num_frames) == (1920, 1080, 48, 240)
    for i in range(4):
        f = out.get_frame(i)
        assert f.props['_DurationNum'] * 48 == f.props['_DurationDen'], f.props
        if height and i % 2 == 0:
            assert bytes(f[0]) == bytes(source.get_frame(i // 2)[0])
    start = perf_counter()
    for frame in out[4:124].frames(prefetch=4):
        pass
    print(height, round(120 / (perf_counter() - start), 2), "fps", flush=True)
    vs.clear_output()
