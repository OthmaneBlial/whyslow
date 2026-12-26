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
- **D8. App memory avoids double counting.** Summing RSS over forty Chrome processes counts the shared parts forty times. macOS uses the physical footprint, Linux counts shared pages once per app and adds what the app has in swap, Windows uses private bytes.
- **D9. Memory is shown in binary units and disks in decimal units**, matching what each operating system shows for them.

## Rules

- **D10. "Slow because" lists medium severity and above.** Low severity goes under "worth knowing", so whyslow can honestly say "your computer isn't slow".
- **D11. Specific rules hide vague ones** (`hides` in the rule table). "Chrome holds 6 GB across 47 tabs" makes "one app uses most of the memory" redundant.
- **D12. The demo laptop is invented** (`src/demo.rs`). Screenshots, video and website use it, so no real computer's data is published.
- **D13. "Slow because" shows at most five causes.** The rest move to "worth knowing". A list nobody finishes helps nobody.
- **D14. The computer is always described by a score from 0 (fast) to 100.** Each cause slows down whatever speed the others left, so scores never need clamping and one critical problem alone lands around 66.

## Fixes

- **D15. Two ways to fix.** After the report, one key picks a cause, then "Fix it? [y/N]" confirms that exact change. `--fix` walks through all of them. Enter always means no.
- **D16. macOS apps quit through `NSRunningApplication.terminate`** (via `osascript`), by pid. It is the same as choosing Quit in the menu, so the app can still ask to save, and it needs no Automation permission.
- **D17. If macOS refuses to pass on the quit request, whyslow stops there** instead of falling back to a signal, because a signal would skip the "save changes?" question.
- **D18. A process is only signalled if its pid and start time still match** what was measured. Recycled pids are left alone.
- **D19. Cache folders come from an allowlist compiled into the binary.** The path is looked up again when the fix runs, symlinks are refused, and nothing outside the list can ever be deleted.
- **D20. Never offered for quitting:** system services, window managers, anything owned by another user, and the terminal whyslow runs in.
- **D21. `--replay` and `--demo` never change anything**, whatever is typed.

## Privacy

- **D22. Anonymize first, diagnose second.** `--share`, `--card` and `--ai` clean the snapshot before any text is written, so there is no private name left to leak. Unknown apps become "App A".
- **D23. The last report is saved locally** (`~/.local/state/whyslow/last-run.json`, readable only by the user) for `--compare` and leak detection. `history.save = false` turns it off.
- **D24. `--ai` speaks the OpenAI-compatible chat format**, the one most local and hosted model servers understand. Plain `http` is only allowed to this computer.

## Distribution

- **D25. This repository is its own Homebrew tap and Scoop bucket** (`Formula/`, `bucket/`), so no second repository is needed. Homebrew only trusts other people's formulas when they are installed by their full name, so the command says `othmaneblial/whyslow/whyslow`.
- **D26. Linux binaries are static (musl).** One file runs on every distribution.
- **D27. GitHub Actions are pinned by commit**, and release files get checksums and build provenance attestations.

## Video

- **D28. The video is a web page filmed by headless Chrome**, driven by 100 lines of our own code. Remotion needs a licence for companies and hundreds of packages, VHS can't do anything but terminals. This needs Node, Chrome and ffmpeg, and no packages at all.
- **D29. The terminal text in the video is recorded from the real program** (`video/capture.py`), so it can't promise something whyslow doesn't print.
- **D30. Idea: the video itself is slow.** Music, snail and motion run at half speed until the fixes land, then reach full speed.
- **D31. The voice is Kokoro, running locally.** The spoken lines are committed, so a rebuild needs no speech model. The soundtrack is synthesised in code, so there is nothing to license.
- **D32. Videos are compressed to 7 MB or less** because `cargo install --git` downloads the whole repository.

## Website

- **D33. The page continues the film.** Same snail, colours, typefaces and the stuck dialog that leaves copies of itself. One idea everywhere is easier to remember than a new look for each medium.
- **D34. Everything on the page that claims to be output is output.** `scripts/build-site.mjs` fills the terminal, the list of causes, the captions and `docs/RULES.md` from the real program and its recordings. For this, `whyslow --explain list --json` prints the rules as data. Nobody can forget to update the website, only to run the script.
- **D35. No build step for the website.** `docs/` is plain HTML, CSS and JavaScript that works when opened from disk, and generated parts are committed. CSS stays unminified: Lighthouse would save 3 KB, readers of the source would lose more.
- **D36. `COLUMNS` is honoured.** Long lines wrap to the terminal width, and `COLUMNS` overrides it. Tests need it on Windows, where a pipe still reports the width of the console behind it.
- **D37. Linux disks are looked up by device number.** `/dev/root` on cloud machines is a name that no kernel statistics use. `/sys/dev/block/<major>:<minor>` always leads to the real disk.

## Found in review

- **D38. whyslow asks the terminal for its background colour** (OSC 11) and uses darker colours on light ones. The first version printed cream text on white, which nobody can read. Text in the main colour now uses whatever colour the reader's terminal uses. A terminal that doesn't answer gets the 16 basic colours, which follow its theme.
- **D39. Compressed swap (zram) isn't swapping to disk.** Fedora and others use it by default, and heavy traffic there is normal. On such systems only the time programs spend waiting for memory counts.
- **D40. A startup item is something that starts by itself.** macOS lists every registered job, but most only run when something asks for them. Only jobs marked "run at load" or "keep alive", and login items, count. On Linux, entries the desktop hides from its own settings don't count, and neither do system-wide services.
- **D41. Terminals and shells are never offered for quitting.** whyslow recognises the terminal it was started from by its parent processes, but tmux breaks that chain. A fixed list is simple and safe.
- **D42. The live view looks every two seconds, and each look starts where the last one ended.** Listing all processes is the expensive part, and this halves it twice. `--watch` went from 16% to 7% of one core.
- **D43. Six more causes, 42 in total:** a busy graphics chip, a script that keeps starting programs, Intel apps on Apple silicon, a charger that is too weak, a flooded system log, and weak Wi-Fi. All of them are real, and none of them is visible in `top`. Three were tested under a real load on a Mac: graphics chip, storm and Intel app. The others only with recorded or made-up data.
- **D44. Weak Wi-Fi is only checked on Linux.** macOS needs three seconds to answer, and Windows wants location access.
- **D45. Linux process names are cut off after 15 characters**, so every list of names also accepts the cut-off form. Without this, `gnome-session-binary` wasn't protected.
- **D46. Memory in use on a Mac is what Activity Monitor calls "Memory Used".** The number sysinfo calls available also counts memory that is in use but could be compressed, so quitting a 1.7 GB program changed nothing in it.
- **D47. Names are cleaned when they come in.** Anybody on a computer can start a program whose name contains terminal codes, and those could draw a fake question. Control characters and characters that turn text around become a question mark, in live measurements and in snapshot files from other people.
- **D48. CI lets whyslow really fix things.** `scripts/e2e.py` clears a cache, quits a program and turns off a startup item on throwaway macOS and Linux machines, through a pretend terminal. It found D46 and three smaller mistakes on its first day.
- **D49. Windows measurements come from its performance counters** (PDH, part of every Windows). They show how busy the system disk is, what goes out to the page file, and whether the firmware holds the processor back. None of it needs admin rights or another dependency. The counter for pages coming in also counts programs being started, so it isn't used, and pages going out only count when memory is tight.
- **D50. Every way to install is tested on fresh machines** by `.github/workflows/install.yml`, started by hand after a release. It showed that current Homebrew refuses formulas from other people's repositories unless they are installed by their full name.
- **D51. CI makes real computers slow and asks why.** Fixtures only prove that a rule reads a snapshot correctly, not that the snapshot is right. `scripts/slow.py` causes the problem for real: 5 kinds on Windows, 6 on macOS, 15 on Linux, and a few cases that must not be mistaken for a problem. The first run found a wrong name that no fixture would have found. `scripts/e2e.py` does the same for fixes and the live view, through a pretend terminal.
- **D52. Real browsers in CI.** A stand-in only has the properties its author thought of. Three of the worst mistakes so far were invisible until a real Chrome with ten heavy tabs ran next to whyslow.
- **D53. whyslow lists Linux drives itself.** The library asks every mounted drive for its size, one after the other, and a dead one never answers. Local drives are now read directly. Network drives get a thread each, started at the first look, and whoever hasn't answered at the second look is the finding. On macOS and Windows, the whole list has two seconds.
- **D54. On a Mac, WebKit processes belong to the app macOS names as responsible.** The function for this isn't documented, so whyslow looks it up while running and does without it if it is gone.
- **D55. GitHub's Macs run macOS 15, not "latest".** On the evening of v0.1.3, jobs for `macos-latest` waited 15 minutes and were then cancelled "due to capacity constraints", while `macos-15` started at once.
- **D56. An app has quit when every process that was asked to quit is gone.** On macOS and Windows only processes with a window are asked. Crash reporters and updaters may take longer. They have nothing to save, so whyslow doesn't offer to force them.
