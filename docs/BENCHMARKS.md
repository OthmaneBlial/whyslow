# Benchmarks

Goals: start in under 300 ms, diagnose in under 3 s. Measured with `python3 scripts/benchmark.py`, which you can run on your own computer.

## MacBook with M2, 16 GB, macOS 26.6

577 processes running, load average 3.4, on 2026-12-26.

| | Median | Slowest | Processor time | Memory |
| --- | ---: | ---: | ---: | ---: |
| Start (`--version`) | 7 ms | 15 ms | 6 ms | 7 MB |
| Rules and report (`--demo`) | 12 ms | 16 ms | 10 ms | 8 MB |
| Full diagnosis | 1.22 s | 2.18 s | 232 ms | 13 MB |
| Full diagnosis with `--deep` | 5.22 s | 5.78 s | 232 ms | 13 MB |

1.0 s of the diagnosis (5.0 s with `--deep`) is whyslow watching the counters, on purpose. The rest is mostly waiting for system tools like `vm_stat`. The program is 3.3 MB, without any other files.
