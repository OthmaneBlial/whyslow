#!/bin/sh
# Everything CI checks, in one command. Run it before every commit.
set -eu
cd "$(dirname "$0")/.."
cargo fmt --check
cargo clippy --quiet --all-targets -- -D warnings
cargo test --quiet
if command -v shellcheck >/dev/null; then find . -name '*.sh' -not -path './target/*' -not -path '*/node_modules/*' -exec shellcheck {} +; fi
if command -v actionlint >/dev/null; then actionlint; fi
echo "All checks passed."
