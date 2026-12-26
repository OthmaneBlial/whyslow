# Changelog

All notable changes to whyslow. Versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

- Windows: notices a disk that can't keep up, swapping, and a processor that is held back by its firmware.
- Windows: can turn off startup apps, with the same switch as Task Manager.
- Windows: quitting asks every window of an app to close, and says so at once when a program has none.
- Windows: `svchost` and its relatives are called "Windows itself".
- `--ai`: the answer can't contain terminal codes.
- `whyslow doctor | head -1` and the like end quietly.
- Linux: the file cache of ZFS and of containers no longer counts as used memory.
- Linux: one high reading from an AMD graphics chip is no longer enough to call it busy.
- Linux: a QEMU virtual machine is no longer called "Android emulator", and long program names are shown in full.
- A disk counts as full from 90%, but only with less than 100 GB free. Big drives are fine at 92%.
- One busy second no longer means that an app "can only use one core".

## [0.1.0] - 2026-12-26

The first release.

- Tells you why your computer is slow, in plain English, in about one second.
- 42 rules: swapping, memory leaks, browser tabs, runaway programs, full disks, heat, power saving, indexing, backups, Docker, startup items and more. `whyslow --explain list` shows them all.
- Offers fixes and asks before each one. `--dry-run` shows what they would do.
- `--watch` keeps watching, for slowness that comes and goes.
- `--compare` shows what got better since your last run.
- `--share` and `--card` make a summary or a picture without anything personal in it.
- `--roast` gives the same diagnosis with less respect.
- `--ai` asks a language model you configured, after showing you exactly what it would send.
- macOS, Linux and Windows. No telemetry, no root, no network.
