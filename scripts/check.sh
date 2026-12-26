#!/bin/sh
# Everything CI checks, in one command. Run it before every commit.
set -eu
cd "$(dirname "$0")/.."
cargo fmt --check
cargo clippy --quiet --all-targets -- -D warnings
cargo test --quiet
for target in x86_64-unknown-linux-musl aarch64-apple-darwin x86_64-pc-windows-msvc; do
  if rustup target list --installed 2>/dev/null | grep -q "$target"; then cargo clippy --quiet --target "$target" --all-targets -- -D warnings; fi
done
if command -v shellcheck >/dev/null; then find . -name '*.sh' -not -path './target/*' -not -path '*/node_modules/*' -exec shellcheck {} +; fi
if command -v actionlint >/dev/null; then actionlint; fi
echo "All checks passed."
