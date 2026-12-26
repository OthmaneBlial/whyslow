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

`whyslow --watch` keeps about 7% of one core busy (1.99 s of processor time in 30 s, helper tools included). It looks every two seconds.

## GitHub's Linux and Windows machines

CI runs the same script on every push. From [this run](https://github.com/OthmaneBlial/whyslow/actions/runs/51959905540) on 2026-12-26 (median, slowest):

| | Ubuntu, x86-64 | Windows Server, x86-64 |
| --- | ---: | ---: |
| Start (`--version`) | 1 ms, 2 ms | 10 ms, 21 ms |
| Rules and report (`--demo`) | 2 ms, 2 ms | 12 ms, 13 ms |
| Full diagnosis | 1.04 s, 1.04 s | 1.36 s, 1.38 s |
| Full diagnosis with `--deep` | 5.04 s, 5.04 s | 5.35 s, 5.36 s |
| Processor time of one diagnosis | 36 ms | not measured |
| Program size | 4.2 MB | 3.7 MB |

These machines run far fewer programs than a laptop does, so expect a real Linux or Windows computer to need a little longer.
