# Benchmarks

Goals: start in under 300 ms, diagnose in under 3 s. Measured with `python3 scripts/benchmark.py`, which you can run on your own computer.

## MacBook with M2, 16 GB, macOS 26.6

586 processes running, on 2026-12-26, with Low Power Mode on, which slows the processor down.

| | Median | Slowest | Processor time | Memory |
| --- | ---: | ---: | ---: | ---: |
| Start (`--version`) | 6 ms | 9 ms | 5 ms | 7 MB |
| Rules and report (`--demo`) | 13 ms | 15 ms | 11 ms | 8 MB |
| Full diagnosis | 1.21 s | 1.22 s | 405 ms | 14 MB |
| Full diagnosis with `--deep` | 5.21 s | 5.21 s | 398 ms | 14 MB |

A slow computer is where it matters, so here is the same Mac while it rendered a video on all cores, load average 33: 1.45 s, 1.46 s and 1.48 s in three runs.

1.0 s of the diagnosis (5.0 s with `--deep`) is whyslow watching the counters, on purpose. The rest is mostly waiting for system tools like `vm_stat`. The program is 3.3 MB, without any other files.

`whyslow --watch` keeps about 7% of one core busy (1.99 s of processor time in 30 s, helper tools included). It looks every two seconds.

## GitHub's Linux and Windows machines

CI runs the same script on every push. From [this run](https://github.com/OthmaneBlial/whyslow/actions/runs/51979868668) on 2026-12-26 (median, slowest):

| | Ubuntu, x86-64 | Windows Server, x86-64 |
| --- | ---: | ---: |
| Start (`--version`) | 1 ms, 2 ms | 11 ms, 14 ms |
| Rules and report (`--demo`) | 2 ms, 2 ms | 12 ms, 15 ms |
| Full diagnosis | 1.03 s, 1.03 s | 1.39 s, 1.41 s |
| Full diagnosis with `--deep` | 5.03 s, 5.03 s | 5.40 s, 5.41 s |
| Processor time of one diagnosis | 37 ms | not measured |
| Program size | 4.3 MB | 3.8 MB |

These machines run far fewer programs than a laptop does, so expect a real Linux or Windows computer to need a little longer.
