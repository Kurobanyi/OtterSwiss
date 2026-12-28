"""Compare real held-out frames: alternate 1080p frames are hidden from RIFE.

Run under portable Python with arguments FFMPEG VIDEO [START_SECONDS].
The source is 12 fps when the original is 24 fps; the test is a controlled
2x interpolation experiment, not a measure of actual 60 Hz missing ground truth.
"""
import ctypes
import json
import math
import subprocess
import sys
from pathlib import Path
import vapoursynth as vs

ffmpeg, video = sys.argv[1:3]
start = sys.argv[3] if len(sys.argv) > 3 else "420"
fsr_mode = sys.argv[4] if len(sys.argv) > 4 else "vulkan"
assert fsr_mode in ("required", "vulkan")
root = Path(__file__).resolve().parents[1]
script = (root / "src/core/player/rife_live.vpy").read_text(encoding="utf8")
model = Path(sys.executable).parent / "models/rife-v4.17_lite_ensembleFalse"
core = vs.core
w, h, count = 1920, 1080, 24
plane_sizes = [(w, h), (w // 2, h // 2), (w // 2, h // 2)]
frame_bytes = sum(pw * ph * 2 for pw, ph in plane_sizes)
raw = subprocess.check_output([ffmpeg, "-v", "error", "-ss", start, "-i", video,
                               "-an", "-sn", "-frames:v", str(count), "-pix_fmt",
                               "yuv420p10le", "-f", "rawvideo", "-"])
assert len(raw) == frame_bytes * count, "Expected 24 complete 1080p frames"
storage = ctypes.create_string_buffer(raw)
blank = core.std.BlankClip(width=w, height=h, format=vs.YUV420P10, length=count,
                           fpsnum=24000, fpsden=1001, keep=True)

def decode(n, f):
    dst = f.copy()
    offset = n * frame_bytes
    for p, (pw, ph) in enumerate(plane_sizes):
        for y in range(ph):
            ctypes.memmove(dst.get_write_ptr(p).value + y * dst.get_stride(p),
                           ctypes.addressof(storage) + offset + y * pw * 2, pw * 2)
        offset += pw * ph * 2
    return dst

reference = core.std.ModifyFrame(blank, blank, decode)
source = core.std.SelectEvery(reference, cycle=2, offsets=[0])
truth = core.std.SelectEvery(reference, cycle=2, offsets=[1])

def luminance(clip):
    return core.resize.Point(core.std.ShufflePlanes(clip, 0, vs.GRAY), format=vs.GRAYS)

for height in (810, 900):
    for mode in ("off", fsr_mode):
        opts = dict(model_path=str(model), inference_height=height, fsr=mode, matrix="bt.709")
        exec(script, dict(video_in=source, user_data=json.dumps(opts), container_fps=float(source.fps)))
        predicted = core.std.SelectEvery(vs.get_output().clip, cycle=2, offsets=[1])
        # Exclude final frame, which lacks a right-hand source frame.
        a, b = luminance(predicted[:-1]), luminance(truth[:-1])
        squared = core.std.Expr([a,b], "x y - dup *")
        score = core.std.PlaneStats(squared)
        mse = sum(score.get_frame(n).props["PlaneStatsAverage"] for n in range(score.num_frames)) / score.num_frames
        print(f"{height}p {mode}: luma PSNR={-10*math.log10(max(mse,1e-12)):.3f} dB ({score.num_frames} held-out frames)", flush=True)
        vs.clear_output()
