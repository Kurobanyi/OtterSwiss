"""Run from the repo root on Windows with WinRAR installed. Only generated files are used."""
from pathlib import Path
import argparse
import random
import statistics
import subprocess

parser = argparse.ArgumentParser()
parser.add_argument("--rar", default=r"C:\Program Files\WinRAR\Rar.exe")
args = parser.parse_args()
root = Path("target/rar-perf").resolve()
if not root.exists():
    root.mkdir(parents=True)
    (root / "src").mkdir()
    rng = random.Random(713)
    pool = [rng.randbytes(2048) for _ in range(256)]
    for i in range(32):
        with (root / "src" / f"f{i:02}.bin").open("xb") as out:
            for _ in range(4096):
                out.write(rng.choice(pool)[:1792] + rng.randbytes(256))
    for name, mode in [("multi", "-s-"), ("solid", "-s")]:
        subprocess.run([args.rar, "a", "-idq", "-ma5", "-m3", "-md4m",
                        mode, "-ep", name + ".rar", r"src\*.bin"], cwd=root, check=True)
for name in ("multi", "solid"):
    if not (root / (name + ".rar")).is_file():
        raise SystemExit(f"Missing {name}.rar in {root}")

result = subprocess.run(["cargo", "test", "--locked", "--config",
                         "profile.test.package.otter_unrar.opt-level=3",
                         "--lib", "format_rar", "--", "--include-ignored",
                         "--nocapture", "--test-threads=1"], stdout=subprocess.PIPE, text=True)
print(result.stdout)
result.check_returncode()
groups = {}
for line in result.stdout.splitlines():
    if "RAR " in line:
        case, action, iteration, workers, ms = line.split("RAR ")[1].split()
        if iteration != "0":
            groups.setdefault((case, action, int(workers)), []).append(float(ms))
assert len(groups) == 14 and all(len(v) == 5 for v in groups.values())
for key, samples in sorted(groups.items()):
    print(*key, statistics.median(samples), "ms")
