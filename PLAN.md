# whyslow: plan

Started 2026-12-26 13:09 CET. Minimum 8 hours of work. Everything lands on `main`.

## Milestones

- [x] **M0 Setup**: repo, PLAN, DECISIONS, licence, CI skeleton
- [x] **M1 Collector**: CPU, load, thermal, RAM/swap, disk, I/O wait, processes, app grouping, startup, power, network
- [x] **M2 Rules**: 20+ declarative rules, fixtures, unit tests
- [x] **M3 Output**: colour report, `--plain`, `--json`, `--watch`, `--explain`, `--share`, `--card`
- [x] **M4 Fixes**: confirm-first quit/kill, allowlisted caches, startup items, `--dry-run`
- [x] **M5 `--ai`**: anonymised payload shown first, user-configured endpoint
- [x] **M6 Config**: config file, ignore lists, thresholds, completions, man page, `doctor`
- [x] **M7 Hooks**: score, verdicts, `--roast`, `--compare`
- [x] **M8 CI and packaging**: 3 OS CI, release binaries, Homebrew, AUR, winget, scoop, install scripts
- [x] **M9 Video**: 45-60 s MP4 with audio, GIF/WebM loop, 9:16 cut, one-command rebuild
- [x] **M10 Website**: `/docs`, Pages workflow, Lighthouse 95+
- [x] **M11 Launch assets**: README, community files, LAUNCH.md, issue drafts
- [x] **M12 Reviews**: every ~2 h in REVIEW.md, no open high-severity items
- [x] **M13 Release**: v0.1.0 tagged with binaries, everything verified live

## Definition of done

- [x] `cargo build --release`, `clippy -D warnings`, `fmt --check`, `test`: clean
- [x] 20+ tested rules, snapshot tests, every flag works
- [x] Cold start < 300 ms, diagnosis < 3 s, in docs/BENCHMARKS.md
- [x] Video, vertical cut and GIF verified with ffprobe, embedded in README and site
- [x] Site deployed by the Pages workflow, Lighthouse scores in REVIEW.md
- [x] All repo and launch assets exist and are polished
- [x] Everything pushed, v0.1.0 tagged, `git status` clean
- [x] REVIEW.md has no open high-severity items
- [x] 8 h of work spent
