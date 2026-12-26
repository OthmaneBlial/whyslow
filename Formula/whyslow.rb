class Whyslow < Formula
  desc "Explains in plain English why your computer is slow"
  homepage "https://othmaneblial.github.io/whyslow/"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/OthmaneBlial/whyslow/releases/download/v0.1.1/whyslow-aarch64-apple-darwin.tar.gz"
      sha256 "1109721eef32c847454ddda9eb550affd0a03aee01fce28bdc0f02290979707f"
    end
    on_intel do
      url "https://github.com/OthmaneBlial/whyslow/releases/download/v0.1.1/whyslow-x86_64-apple-darwin.tar.gz"
      sha256 "bbebd52d3f9a5820d61770f86dcfd16abeb87681317ec8c55c89d0e9835b0308"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/OthmaneBlial/whyslow/releases/download/v0.1.1/whyslow-aarch64-unknown-linux-musl.tar.gz"
      sha256 "5b7f9abdd67ad4a9d9b370cdd6b2cadb85c7dcd5431f5150bd15dcec3da9f713"
    end
    on_intel do
      url "https://github.com/OthmaneBlial/whyslow/releases/download/v0.1.1/whyslow-x86_64-unknown-linux-musl.tar.gz"
      sha256 "f0d2639eb20f2cc03627d0cfad18dae67727cc8a322b00f152000cac5b5f8690"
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
