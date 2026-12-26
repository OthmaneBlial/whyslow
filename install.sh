#!/bin/sh
# Installs the latest whyslow release for macOS and Linux. No root, no package manager.
#
#   curl -fsSL https://othmaneblial.github.io/whyslow/install.sh | sh
#
# WHYSLOW_INSTALL_DIR   where to put the binary   (default: ~/.local/bin)
# WHYSLOW_VERSION       which release to install  (default: the latest)
set -eu

repo="https://github.com/OthmaneBlial/whyslow"

fail() {
  echo "whyslow: $1" >&2
  exit 1
}

fetch() {
  if command -v curl >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -fsSL "$1" -o "$2"
  elif command -v wget >/dev/null 2>&1; then
    wget -q "$1" -O "$2"
  else
    fail "please install curl or wget first"
  fi
}

# Everything runs from here, so a half-downloaded script does nothing.
main() {
  dir="${WHYSLOW_INSTALL_DIR:-$HOME/.local/bin}"

  case "$(uname -s)" in
    Darwin) os=apple-darwin ;;
    Linux) os=unknown-linux-musl ;;
    *) fail "no binary for $(uname -s). Build it with: cargo install --git $repo" ;;
  esac
  case "$(uname -m)" in
    x86_64 | amd64) arch=x86_64 ;;
    arm64 | aarch64) arch=aarch64 ;;
    *) fail "no binary for $(uname -m). Build it with: cargo install --git $repo" ;;
  esac
  # A shell running under Rosetta says x86_64 on Apple silicon.
  if [ "$os" = apple-darwin ] && [ "$(sysctl -n hw.optional.arm64 2>/dev/null || echo 0)" = 1 ]; then
    arch=aarch64
  fi

  name="whyslow-$arch-$os"
  if [ -n "${WHYSLOW_VERSION:-}" ]; then
    base="$repo/releases/download/v${WHYSLOW_VERSION#v}"
  else
    base="$repo/releases/latest/download"
  fi

  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  trap 'exit 1' INT TERM

  echo "Downloading $name"
  fetch "$base/$name.tar.gz" "$tmp/$name.tar.gz" || fail "download failed"
  fetch "$base/SHA256SUMS" "$tmp/SHA256SUMS" || fail "could not download the checksums"

  want="$(awk -v f="$name.tar.gz" '$2 == f { print $1 }' "$tmp/SHA256SUMS")"
  if command -v sha256sum >/dev/null 2>&1; then
    got="$(sha256sum "$tmp/$name.tar.gz" | cut -d ' ' -f 1)"
  else
    got="$(shasum -a 256 "$tmp/$name.tar.gz" | cut -d ' ' -f 1)"
  fi
  if [ -z "$want" ] || [ "$want" != "$got" ]; then
    fail "the download does not match its checksum, so nothing was installed"
  fi

  tar -xzf "$tmp/$name.tar.gz" -C "$tmp"
  mkdir -p "$dir"
  # Copy next to the old binary and rename, so a running whyslow is never overwritten in place.
  cp "$tmp/$name/whyslow" "$dir/.whyslow.new"
  chmod 755 "$dir/.whyslow.new"
  mv -f "$dir/.whyslow.new" "$dir/whyslow"

  echo "Installed $("$dir/whyslow" --version) in $dir"
  case ":$PATH:" in
    *":$dir:"*) echo "Now run: whyslow" ;;
    *)
      echo "$dir is not in your PATH yet. Run it with: $dir/whyslow"
      echo "Or add this line to your shell profile: export PATH=\"$dir:\$PATH\""
      ;;
  esac
}

main "$@"
