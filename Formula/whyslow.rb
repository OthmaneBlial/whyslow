class Whyslow < Formula
  desc "Explains in plain English why your computer is slow"
  homepage "https://othmaneblial.github.io/whyslow/"
  version "0.1.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/OthmaneBlial/whyslow/releases/download/v0.1.0/whyslow-aarch64-apple-darwin.tar.gz"
      sha256 "31e6d8b7c1cd68e3b2d6a047bd89a397ecf3a9cd8a3ef6707e80a1838abd8404"
    end
    on_intel do
      url "https://github.com/OthmaneBlial/whyslow/releases/download/v0.1.0/whyslow-x86_64-apple-darwin.tar.gz"
      sha256 "9746f6113fcb196da5e72fc1134c80caf748a541761ba6f86139bdac535b04c1"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/OthmaneBlial/whyslow/releases/download/v0.1.0/whyslow-aarch64-unknown-linux-musl.tar.gz"
      sha256 "389ae919a2c74e72ec773665b2d43fe5215135862c75eca01b38a9e20ac9d064"
    end
    on_intel do
      url "https://github.com/OthmaneBlial/whyslow/releases/download/v0.1.0/whyslow-x86_64-unknown-linux-musl.tar.gz"
      sha256 "175e5ea0bba076922c222d93fb364711f460451ae2c58d3e5fabdae7e941c23b"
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
