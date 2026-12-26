# Changelog

All notable changes to whyslow. Versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

- macOS: whyslow can offer to quit Safari while the system looks for updates. The update service shows web pages too, and those were counted as Safari.

## [0.1.3] - 2026-12-26

Tested with real browsers, which showed how much a stand-in can hide. Version 0.1.2 was never published.

**Browsers**

- Linux: tabs of Chrome and its relatives are counted. whyslow found none before, because these browsers rewrite their command line, and so it also missed apps that are secretly browsers.
- macOS: tabs of Chrome 159 and later are counted. Its helpers have a new name.
- macOS: whyslow can offer to quit Safari. It took it for a part of the system before.
- macOS: Safari is no longer blamed for web pages that other apps show.
- macOS and Windows: tabs of Firefox are counted too.
- macOS and Windows: an app has quit when its windows are gone. A crash reporter that takes longer no longer leads to the question about force.

**Linux**

- A network drive that stopped answering is reported by name. Before, whyslow could wait for it forever.
- An app that opens or quits is no longer taken for a script that starts programs all the time.
- Programs only count as frozen when they make no progress at all.
- With compressed swap, a program that hits its own memory limit no longer means "memory is full".

**Everywhere**

- A cause that whyslow can't fix for you now says what you can do yourself.
- Clearer words in rare cases: who is to blame for swapping, flooded logs, and dead processes left by process 1.

## [0.1.1] - 2026-12-26

Fewer false alarms, and Windows catches up. New to whyslow? Start with the [website](https://othmaneblial.github.io/whyslow/).

**Windows**

- Notices a disk that can't keep up, swapping, and a processor that is held back by its firmware.
- Can turn off startup apps, with the same switch as Task Manager.
- Quitting asks every window of an app to close. When a program has none, whyslow says so at once.
- `svchost` and its relatives are called "Windows itself".

**Linux**

- The file cache of ZFS and of containers no longer counts as used memory.
- One high reading from an AMD graphics chip is no longer enough to call it busy.
- A QEMU virtual machine is no longer called "Android emulator", and long program names are shown in full.

**Everywhere**

- A disk counts as full from 90%, but only with less than 100 GB free. Big drives are fine at 92%.
- One busy second no longer means that an app "can only use one core".
- The answer to `--ai` can't contain terminal codes.
- `whyslow doctor | head -1` ends quietly, and `--watch` without a terminal says what is wrong.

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
