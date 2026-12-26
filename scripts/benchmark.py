#!/usr/bin/env python3
"""Measures how fast whyslow is on this computer: python3 scripts/benchmark.py [path to whyslow]"""
import os, statistics, subprocess, sys, time

whyslow = sys.argv[1] if len(sys.argv) > 1 else "target/release/whyslow"
if os.name == "nt" and not whyslow.endswith(".exe"):
    whyslow = os.path.normpath(whyslow) + ".exe"


def run(args):
    start = time.perf_counter()
    pid = subprocess.Popen([whyslow, *args], stdout=subprocess.DEVNULL, stdin=subprocess.DEVNULL)
    if not hasattr(os, "wait4"):  # Windows
        pid.wait()
        return time.perf_counter() - start, None, None
    _, status, usage = os.wait4(pid.pid, 0)
    pid.returncode = os.waitstatus_to_exitcode(status)
    memory = usage.ru_maxrss / (1 if sys.platform == "darwin" else 1 / 1024)
    return time.perf_counter() - start, usage.ru_utime + usage.ru_stime, memory


print(f"{'':34}{'median':>9}{'slowest':>10}{'CPU time':>11}{'memory':>10}")
for name, args, times in [
    ("Start (--version)", ["--version"], 50),
    ("Rules and report (--demo)", ["--demo"], 50),
    ("Full diagnosis", ["--json"], 15),
    ("Full diagnosis, --deep", ["--json", "--deep"], 3),
]:
    runs = [run(args) for _ in range(times)]
    wall = [r[0] for r in runs]
    line = f"{name:34}{statistics.median(wall) * 1000:6.0f} ms{max(wall) * 1000:7.0f} ms"
    if runs[0][1] is not None:
        line += f"{statistics.median(r[1] for r in runs) * 1000:8.0f} ms{max(r[2] for r in runs) / 1e6:7.0f} MB"
    print(line)
print(f"\nBinary: {os.path.getsize(whyslow) / 1e6:.1f} MB")
