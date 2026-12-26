# Decisions

Short log of choices made while building whyslow, newest at the bottom of each section.

## Name and distribution

- **D1. Keep the name `whyslow`.** Several small GitHub repos share it, and an unrelated project owns the crates `whyslow-common` and `whyslow-ebpf`. The crate name `whyslow` itself was free on 2026-12-26. The brief asks for this name, so it stays.
- **D2. Install from GitHub, not crates.io, at launch.** `cargo install --git` needs no registry account. Publishing the crate is a manual step for the owner because it is permanent (a crates.io version can never be deleted).

## Dependencies

| Crate | Why it earns its place |
| --- | --- |
| `sysinfo` | CPU, memory, disks and processes on three operating systems. Default features off: no GPU, no user database. |
| `clap` + `clap_complete` + `clap_mangen` | Arguments, shell completions and the man page from one definition. |
| `ratatui` (with crossterm) | The `--watch` screen, and raw single-key input for fixes. |
| `serde`, `serde_json` | `--json`, saved snapshots, `--ai` payload. |
| `toml` | The config file. Parse only. |
| `anyhow` | Error messages with context. |
| `resvg` | Turns the `--card` SVG into a PNG, because social networks do not accept SVG. The heaviest dependency, kept because a card you cannot post is pointless. Text support only, one embedded font. |
| `libc` | Four small calls sysinfo does not cover: user id, page size, `statvfs` inodes, and macOS `proc_pid_rusage` for the memory number Activity Monitor shows. |
| `insta` (dev) | Snapshot tests of the printed output. |

## Collector

- **D3. No HTTP client in the binary.** `--ai` hands the payload to the system's `curl`. This keeps a TLS stack out of the binary and makes "no network" easy to check: there is no networking code to find.
- **D4. macOS processes come from `ps`, not sysinfo.** Without root, sysinfo cannot read the CPU or memory of system processes such as Spotlight or WindowServer. `/bin/ps` can.
- **D5. Slow-changing facts are read before the one-second measuring window**, so our own helper commands do not show up as CPU load.
- **D6. `nettop` (macOS) runs only when there is notable traffic.** It costs over one CPU second.
- **D7. Leak detection needs a longer look than the default run.** A diagnosis must finish in under 3 seconds, but a 5 second sample is the minimum for spotting growth. So growth is measured by `--deep` (5 seconds), by `--watch`, and against the previous run saved on disk.
- **D8. App memory avoids double counting.** Summing RSS over forty Chrome processes counts the shared parts forty times. macOS uses the physical footprint, Linux counts shared pages once per app, Windows uses private bytes.
- **D9. Memory is shown in binary units and disks in decimal units**, matching what each operating system shows for them.

## Rules

- **D10. "Slow because" lists medium severity and above.** Low severity goes under "worth knowing", so whyslow can honestly say "your computer isn't slow".
- **D11. Specific rules hide vague ones** (`hides` in the rule table). "Chrome holds 6 GB across 47 tabs" makes "one app uses most of the memory" redundant.
- **D12. The demo laptop is invented** (`src/demo.rs`). Screenshots, video and website use it, so no real computer's data is published.
