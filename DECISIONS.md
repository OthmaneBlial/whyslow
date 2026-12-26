# Decisions

Short log of choices made while building whyslow, newest at the bottom of each section.

## Name and distribution

- **D1. Keep the name `whyslow`.** Several small GitHub repos share it, and an unrelated project owns the crates `whyslow-common` and `whyslow-ebpf`. The crate name `whyslow` itself was free on 2026-12-26. The brief asks for this name, so it stays.
- **D2. Install from GitHub, not crates.io, at launch.** `cargo install --git` needs no registry account. Publishing the crate is a manual step for the owner because it is permanent (a crates.io version can never be deleted).
