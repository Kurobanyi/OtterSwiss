#!/usr/bin/env python3
"""Benchmark reproducible de extracción RAR sobre vendor/otter-unrar.

Mide tres escenarios en modo release respetando la configuración actual de
OtterSwiss (opt-level, feature `accelerated` y presencia de `sync_all()` en
`src/core/archive/format_rar.rs`):
  1. 128 MiB almacenado (CRC32 + I/O secuencial).
  2. 3 000 archivos pequeños de 1 KiB (impacto de `sync_all()` por archivo).
  3. 16 MiB cifrado RAR5 si está disponible (AES-256-CBC + SHA-256) o 64 MiB stored.
"""

from __future__ import annotations

import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VENDOR_UNRAR = ROOT / "vendor" / "otter-unrar"
FORMAT_RAR = ROOT / "src" / "core" / "archive" / "format_rar.rs"
SWISS_CARGO = ROOT / "Cargo.toml"
UNRAR_TESTDATA = ROOT.parent / "unrar-rs" / "testdata"


def encode_vint(value: int) -> bytes:
    out = bytearray()
    while True:
        b = value & 0x7F
        value >>= 7
        if value:
            out.append(b | 0x80)
        else:
            out.append(b)
            break
    return bytes(out)


def rar5_block(head_type: int, head_flags: int, body: bytes, data: bytes = b"") -> bytes:
    inner = bytearray()
    inner += encode_vint(head_type)
    flags = head_flags | (0x0002 if data else 0)
    inner += encode_vint(flags)
    if data:
        inner += encode_vint(len(data))
    inner += body
    hdr = encode_vint(len(inner)) + bytes(inner)
    crc = zlib.crc32(hdr) & 0xFFFFFFFF
    return struct.pack("<I", crc) + hdr + data


def build_many_small_rar5(path: Path, count: int = 3000, file_size: int = 1024) -> int:
    sig = b"Rar!\x1a\x07\x01\x00"
    main_hdr = rar5_block(1, 0, encode_vint(0))
    payload = (b"OtterSwiss-bench-small-file-data" * ((file_size // 32) + 1))[:file_size]
    payload_crc = zlib.crc32(payload) & 0xFFFFFFFF
    total_bytes = 0
    with path.open("wb") as f:
        f.write(sig)
        f.write(main_hdr)
        for i in range(count):
            name = f"dir_{i // 100:02d}/file_{i:04d}.txt".encode("utf-8")
            body = bytearray()
            body += encode_vint(0x0004)  # FHFL_CRC32
            body += encode_vint(len(payload))
            body += encode_vint(0)  # attrs
            body += struct.pack("<I", payload_crc)
            body += encode_vint(0)  # comp_info: method=0 (stored), v5
            body += encode_vint(0)  # host_os
            body += encode_vint(len(name))
            body += name
            f.write(rar5_block(2, 0, bytes(body), payload))
            total_bytes += len(payload)
        f.write(rar5_block(5, 0, encode_vint(0)))
    return total_bytes


def detect_config() -> tuple[bool, bool, str]:
    swiss_toml = SWISS_CARGO.read_text(encoding="utf-8")
    accelerated = 'features = ["accelerated"]' in swiss_toml
    opt3 = "[profile.release.package.otter_unrar]" in swiss_toml
    opt_level = "3" if opt3 else "z"
    sync_all = ".sync_all()" in FORMAT_RAR.read_text(encoding="utf-8")
    return accelerated, sync_all, opt_level


HARNESS_MAIN = r'''
use otter_unrar::{RarArchive, RarEvent};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: bench_harness <archive.rar> <out_dir> <sync_all:0|1>");
        std::process::exit(2);
    }
    let archive_path = Path::new(&args[1]);
    let out_dir = Path::new(&args[2]);
    let sync_all = args[3] == "1";

    let t0 = Instant::now();
    let archive = RarArchive::open(archive_path, None).expect("open rar");
    let mut active: Option<File> = None;
    let mut files = 0usize;
    let mut bytes = 0u64;

    let res = archive.extract_all(
        |ev| match ev {
            RarEvent::Begin { entry, .. } => {
                if entry.is_link {
                    return Ok(false);
                }
                let target = out_dir.join(&entry.name);
                if entry.is_dir {
                    std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
                    return Ok(false);
                }
                if let Some(p) = target.parent() {
                    std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
                let f = File::create(&target).map_err(|e| e.to_string())?;
                active = Some(f);
                files += 1;
                Ok(true)
            }
            RarEvent::Chunk { data, .. } => {
                if let Some(ref mut f) = active {
                    f.write_all(data).map_err(|e| e.to_string())?;
                }
                bytes += data.len() as u64;
                Ok(true)
            }
            RarEvent::End { .. } => {
                if let Some(f) = active.take() {
                    if sync_all {
                        f.sync_all().map_err(|e| e.to_string())?;
                    }
                }
                Ok(true)
            }
        },
        |e| e,
    );
    drop(active);
    res.expect("extract rar");
    let elapsed = t0.elapsed().as_secs_f64();
    println!("{elapsed:.4} {files} {bytes}");
}
'''


def build_harness(work: Path, accelerated: bool, opt_level: str) -> Path:
    proj = work / "harness"
    (proj / "src").mkdir(parents=True, exist_ok=True)
    feat = ', features = ["accelerated"]' if accelerated else ""
    opt_val = f'"{opt_level}"' if opt_level == "z" else opt_level
    pkg_profiles = ""
    if opt_level == "3":
        pkg_profiles = """
[profile.release.package.otter_unrar]
opt-level = 3
[profile.release.package.crc32fast]
opt-level = 3
[profile.release.package.aes]
opt-level = 3
[profile.release.package.cbc]
opt-level = 3
[profile.release.package.sha2]
opt-level = 3
[profile.release.package.blake2s_simd]
opt-level = 3
"""
    (proj / "Cargo.toml").write_text(
        f"""[package]
name = "bench_harness"
version = "0.1.0"
edition = "2021"

[dependencies]
otter_unrar = {{ path = "{VENDOR_UNRAR.as_posix()}"{feat} }}

[profile.release]
opt-level = {opt_val}
lto = "thin"
{pkg_profiles}
""",
        encoding="utf-8",
    )
    (proj / "src" / "main.rs").write_text(HARNESS_MAIN, encoding="utf-8")
    subprocess.run(
        ["cargo", "build", "--release", "--quiet"],
        cwd=proj,
        check=True,
    )
    return proj / "target" / "release" / "bench_harness"


def run_case(exe: Path, label: str, rar_path: Path, sync_all: bool, runs: int = 3) -> None:
    times = []
    files = 0
    total_bytes = 0
    for _ in range(runs):
        with tempfile.TemporaryDirectory(prefix="otter_bench_out_") as out:
            proc = subprocess.run(
                [str(exe), str(rar_path), out, "1" if sync_all else "0"],
                capture_output=True,
                text=True,
                check=True,
            )
            parts = proc.stdout.strip().split()
            times.append(float(parts[0]))
            files = int(parts[1])
            total_bytes = int(parts[2])
    times.sort()
    med = times[len(times) // 2]
    mib = total_bytes / (1024 * 1024)
    rate = mib / med if med > 0 else 0.0
    print(f"  {label:32s} | med={med:7.4f}s | {files:5d} files | {mib:7.2f} MiB | {rate:8.1f} MiB/s")


def main() -> int:
    accelerated, sync_all, opt_level = detect_config()
    print(
        f"Config detectada: accelerated={accelerated}, sync_all={sync_all}, opt-level={opt_level}"
    )
    with tempfile.TemporaryDirectory(prefix="otter_rar_bench_") as tmp:
        work = Path(tmp)
        exe = build_harness(work, accelerated, opt_level)

        small_rar = work / "many_small_3000.rar"
        build_many_small_rar5(small_rar, count=3000, file_size=1024)
        run_case(exe, "3000 archivos pequeños (1 KiB)", small_rar, sync_all, runs=3)

        store_128 = UNRAR_TESTDATA / "store_128mb.rar"
        if store_128.exists():
            run_case(exe, "store_128mb.rar (128 MiB)", store_128, sync_all, runs=3)

        multiblock = UNRAR_TESTDATA / "rar5_multiblock.rar"
        if multiblock.exists():
            run_case(exe, "rar5_multiblock.rar (compr.)", multiblock, sync_all, runs=5)

    return 0


if __name__ == "__main__":
    sys.exit(main())
