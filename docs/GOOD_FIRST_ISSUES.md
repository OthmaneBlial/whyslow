# Ten good first issues

Drafts, checked against the code on 2026-12-26. `python3 scripts/post-issues.py` creates them on GitHub with their labels.

## Recognise Orion, DuckDuckGo, Tor, Floorp and Waterfox as browsers

Labels: good first issue, rules

whyslow adds up all processes of a browser and counts its tabs, but only for browsers it knows. These five are missing, so their helper processes are counted one by one.

**Where:** the `KNOWN` table in `src/apps.rs`. One line per browser: the name to print, `Browser`, and the names of its processes in lowercase. A `*` at the end matches anything.

**How to find the process names:** start the browser, open a few tabs, run `whyslow --snapshot | grep '"name"' | sort | uniq -c | sort -n | tail`.

One browser per pull request is fine.

## Recognise Veeam, Acronis, Macrium Reflect and Carbon Copy Cloner as backups

Labels: good first issue, rules

The `backup-running` rule explains that a backup is running and will be over soon. It knows Time Machine, Backblaze, Arq, restic, Borg and a few more, but not these four.

**Where:** the `KNOWN` table in `src/apps.rs`, kind `Backup`. Please run a real backup and take the process names from Activity Monitor or Task Manager. Guessed names cause wrong diagnoses.

## Offer to clear the caches of uv, Bun, pnpm and Gradle

Labels: good first issue, fixes

When the disk is nearly full, whyslow offers to clear developer caches that rebuild themselves. npm, Yarn, pip, Go, Cargo, Homebrew, Xcode and CocoaPods are covered. uv, Bun, pnpm and Gradle can hold just as many gigabytes.

**Where:** `CACHES` in `src/fix.rs`.

**Careful:** only folders that the tool can rebuild by itself, and only the cache, never settings or credentials next to it. pnpm links files from its store into projects, so please find out whether deleting the store is safe, and link to its documentation in the pull request.

## Sort the apps in --watch by processor

Labels: good first issue, watch

The live view lists the biggest apps by memory. When the processor is the problem, sorting by processor would show the culprit first.

**Where:** `src/watch.rs`. Add a key `s` next to `r` (roast), a field on `Screen` that remembers the choice, and the key to the line at the bottom. The tests at the end of the file show how to check it without a terminal.

## Suggest a cause for partial names in --explain

Labels: good first issue, cli

`whyslow --explain swap-trash` answers "Did you mean swap-thrash?". `whyslow --explain zomb` only says that there is no such cause, although `zombies` starts with it.

**Where:** `explain` in `src/cli.rs`. If the text is part of exactly one id, or of a title, suggest that. Add a line to `mistakes_get_helpful_answers` in `tests/output.rs`.

## Name the app that keeps the graphics chip busy on Linux

Labels: good first issue, rules, linux

On a Mac, `gpu-busy` says which app keeps the graphics chip busy. On Linux it only says that the chip is busy.

**Measure:** `/proc/<pid>/fdinfo/*` has lines like `drm-engine-render: 123456 ns` for every process that uses the chip through AMD, Intel or Nouveau drivers. The kernel documentation calls this "DRM client usage stats". Two processes can share one client, so count each `drm-client-id` once.

**Where:** fill `gpu_ns` in `src/collect/linux.rs`, the way `src/collect/macos.rs` does. The rule and the report need no change. Please check how long it takes with a few hundred processes: only look at file descriptors that point to `/dev/dri/`.

## New rule: files in /tmp are eating the memory

Labels: good first issue, rules, linux

On many Linux systems `/tmp` lives in memory. A forgotten 6 GB download there takes 6 GB of RAM, and no process list shows it.

**Measure:** the used space of every `tmpfs` mount, from `/proc/mounts` and `statvfs`. `src/collect/linux.rs` already reads inode counts the same way.

**Say:** which folder, how much, and that a restart or deleting the files gives the memory back. This one should be a guide, not an automatic fix, because whyslow never deletes files it doesn't know.

## Describe the --json output

Labels: good first issue, documentation

`whyslow --json` is meant for scripts, but its fields are only documented in the code. A page `docs/JSON.md` should list them with one example, say which can be missing, and explain that `schema` goes up when something changes in a way that breaks scripts.

**Where:** `json` in `src/report.rs` builds it. `whyslow --demo --json` prints a stable example.

## Completions for Nushell

Labels: good first issue, cli

`whyslow completions` supports bash, zsh, fish, PowerShell and Elvish. Nushell needs the crate `clap_complete_nushell` from the clap project.

**Where:** `src/cli.rs`. Please note in the pull request how much bigger the program gets. It should stay under 4 MB.

## Basic support for FreeBSD

Labels: good first issue, platforms

whyslow compiles for other systems with `src/collect/other.rs`, which only knows what the `sysinfo` crate knows: processor, memory, disks and processes. On FreeBSD, `sysctl vm.stats.vm.v_swappgsin` and `v_swappgsout` would add swap traffic, and `sysctl kern.cp_time` the time spent waiting.

**First step:** try it on a FreeBSD machine and post the output of `whyslow doctor`. That alone is a useful contribution.
