#!/bin/sh
# Writes the Homebrew formula, Scoop manifest, AUR package and winget manifests for a release.
#
#   scripts/update-packaging.sh 0.1.0                  checksums from the GitHub release
#   scripts/update-packaging.sh 0.1.0 dist/SHA256SUMS  checksums from a local file
set -eu
cd "$(dirname "$0")/.."

version="${1:?usage: scripts/update-packaging.sh VERSION [SHA256SUMS]}"
version="${version#v}"
repo="https://github.com/OthmaneBlial/whyslow"
base="$repo/releases/download/v$version"
about="Explains in plain English why your computer is slow"

if [ -n "${2:-}" ]; then
  sums="$(cat "$2")"
else
  sums="$(curl -fsSL "$base/SHA256SUMS")"
fi

sum() {
  value="$(printf '%s\n' "$sums" | awk -v f="$1" '$2 == f { print $1 }')"
  if [ -z "$value" ]; then
    echo "no checksum for $1" >&2
    exit 1
  fi
  echo "$value"
}

mac_arm="$(sum whyslow-aarch64-apple-darwin.tar.gz)"
mac_intel="$(sum whyslow-x86_64-apple-darwin.tar.gz)"
linux_arm="$(sum whyslow-aarch64-unknown-linux-musl.tar.gz)"
linux_intel="$(sum whyslow-x86_64-unknown-linux-musl.tar.gz)"
win_arm="$(sum whyslow-aarch64-pc-windows-msvc.zip)"
win_intel="$(sum whyslow-x86_64-pc-windows-msvc.zip)"

mkdir -p Formula bucket packaging/aur packaging/winget

cat > Formula/whyslow.rb <<RUBY
class Whyslow < Formula
  desc "$about"
  homepage "https://othmaneblial.github.io/whyslow/"
  version "$version"
  license "MIT"

  on_macos do
    on_arm do
      url "$base/whyslow-aarch64-apple-darwin.tar.gz"
      sha256 "$mac_arm"
    end
    on_intel do
      url "$base/whyslow-x86_64-apple-darwin.tar.gz"
      sha256 "$mac_intel"
    end
  end

  on_linux do
    on_arm do
      url "$base/whyslow-aarch64-unknown-linux-musl.tar.gz"
      sha256 "$linux_arm"
    end
    on_intel do
      url "$base/whyslow-x86_64-unknown-linux-musl.tar.gz"
      sha256 "$linux_intel"
    end
  end

  def install
    bin.install "whyslow"
    man1.install "whyslow.1"
    bash_completion.install "completions/whyslow.bash" => "whyslow"
    zsh_completion.install "completions/whyslow.zsh" => "_whyslow"
    fish_completion.install "completions/whyslow.fish"
  end

  test do
    assert_match "91/100", shell_output("#{bin}/whyslow --demo --plain")
  end
end
RUBY

cat > bucket/whyslow.json <<JSON
{
    "version": "$version",
    "description": "$about, then offers safe fixes.",
    "homepage": "https://othmaneblial.github.io/whyslow/",
    "license": "MIT",
    "architecture": {
        "64bit": {
            "url": "$base/whyslow-x86_64-pc-windows-msvc.zip",
            "hash": "$win_intel",
            "extract_dir": "whyslow-x86_64-pc-windows-msvc"
        },
        "arm64": {
            "url": "$base/whyslow-aarch64-pc-windows-msvc.zip",
            "hash": "$win_arm",
            "extract_dir": "whyslow-aarch64-pc-windows-msvc"
        }
    },
    "bin": "whyslow.exe",
    "checkver": "github",
    "autoupdate": {
        "architecture": {
            "64bit": {
                "url": "$repo/releases/download/v\$version/whyslow-x86_64-pc-windows-msvc.zip"
            },
            "arm64": {
                "url": "$repo/releases/download/v\$version/whyslow-aarch64-pc-windows-msvc.zip"
            }
        },
        "hash": {
            "url": "\$baseurl/SHA256SUMS"
        }
    }
}
JSON

cat > packaging/aur/PKGBUILD <<PKG
# Maintainer: Othmane BLIAL <https://github.com/OthmaneBlial>
pkgname=whyslow-bin
pkgver=$version
pkgrel=1
pkgdesc="$about"
arch=('x86_64' 'aarch64')
url="$repo"
license=('MIT')
provides=('whyslow')
conflicts=('whyslow')
source_x86_64=("\$pkgname-\$pkgver-x86_64.tar.gz::\$url/releases/download/v\$pkgver/whyslow-x86_64-unknown-linux-musl.tar.gz")
source_aarch64=("\$pkgname-\$pkgver-aarch64.tar.gz::\$url/releases/download/v\$pkgver/whyslow-aarch64-unknown-linux-musl.tar.gz")
sha256sums_x86_64=('$linux_intel')
sha256sums_aarch64=('$linux_arm')

package() {
  cd "whyslow-\$CARCH-unknown-linux-musl"
  install -Dm755 whyslow "\$pkgdir/usr/bin/whyslow"
  install -Dm644 whyslow.1 "\$pkgdir/usr/share/man/man1/whyslow.1"
  install -Dm644 LICENSE "\$pkgdir/usr/share/licenses/\$pkgname/LICENSE"
  install -Dm644 completions/whyslow.bash "\$pkgdir/usr/share/bash-completion/completions/whyslow"
  install -Dm644 completions/whyslow.zsh "\$pkgdir/usr/share/zsh/site-functions/_whyslow"
  install -Dm644 completions/whyslow.fish "\$pkgdir/usr/share/fish/vendor_completions.d/whyslow.fish"
}
PKG

{
  echo "pkgbase = whyslow-bin"
  printf '\t%s\n' "pkgdesc = $about" "pkgver = $version" "pkgrel = 1" "url = $repo" \
    "arch = x86_64" "arch = aarch64" "license = MIT" "provides = whyslow" "conflicts = whyslow" \
    "source_x86_64 = whyslow-bin-$version-x86_64.tar.gz::$base/whyslow-x86_64-unknown-linux-musl.tar.gz" \
    "sha256sums_x86_64 = $linux_intel" \
    "source_aarch64 = whyslow-bin-$version-aarch64.tar.gz::$base/whyslow-aarch64-unknown-linux-musl.tar.gz" \
    "sha256sums_aarch64 = $linux_arm"
  printf '\npkgname = whyslow-bin\n'
} > packaging/aur/.SRCINFO

id="OthmaneBlial.whyslow"
schema() {
  echo "# yaml-language-server: \$schema=https://aka.ms/winget-manifest.$1.1.10.0.schema.json"
  echo "PackageIdentifier: $id"
  echo "PackageVersion: $version"
}
{
  schema version
  echo "DefaultLocale: en-US"
  echo "ManifestType: version"
  echo "ManifestVersion: 1.10.0"
} > "packaging/winget/$id.yaml"
{
  schema defaultLocale
  cat <<YAML
PackageLocale: en-US
Publisher: Othmane BLIAL
PublisherUrl: https://github.com/OthmaneBlial
PublisherSupportUrl: $repo/issues
PackageName: whyslow
PackageUrl: https://othmaneblial.github.io/whyslow/
License: MIT
LicenseUrl: $repo/blob/main/LICENSE
ShortDescription: $about, then offers safe fixes.
Tags:
- cli
- diagnostics
- performance
- system-monitor
ReleaseNotesUrl: $repo/releases/tag/v$version
ManifestType: defaultLocale
ManifestVersion: 1.10.0
YAML
} > "packaging/winget/$id.locale.en-US.yaml"
{
  schema installer
  cat <<YAML
InstallerType: zip
NestedInstallerType: portable
Installers:
- Architecture: x64
  InstallerUrl: $base/whyslow-x86_64-pc-windows-msvc.zip
  InstallerSha256: $(echo "$win_intel" | tr '[:lower:]' '[:upper:]')
  NestedInstallerFiles:
  - RelativeFilePath: whyslow-x86_64-pc-windows-msvc\\whyslow.exe
    PortableCommandAlias: whyslow
- Architecture: arm64
  InstallerUrl: $base/whyslow-aarch64-pc-windows-msvc.zip
  InstallerSha256: $(echo "$win_arm" | tr '[:lower:]' '[:upper:]')
  NestedInstallerFiles:
  - RelativeFilePath: whyslow-aarch64-pc-windows-msvc\\whyslow.exe
    PortableCommandAlias: whyslow
ManifestType: installer
ManifestVersion: 1.10.0
YAML
} > "packaging/winget/$id.installer.yaml"

echo "Packaging files now point to v$version."
