class Whyslow < Formula
  desc "Explains in plain English why your computer is slow"
  homepage "https://othmaneblial.github.io/whyslow/"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/OthmaneBlial/whyslow/releases/download/v0.1.3/whyslow-aarch64-apple-darwin.tar.gz"
      sha256 "431eb4e9b508a979da74b3d77e9fb1bf6a35b3bacb48759d87d8054c796bbb6d"
    end
    on_intel do
      url "https://github.com/OthmaneBlial/whyslow/releases/download/v0.1.3/whyslow-x86_64-apple-darwin.tar.gz"
      sha256 "3ce516801a4794733e5709dc76253b3f041d37c4b4987f8bd608ac2187fb932c"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/OthmaneBlial/whyslow/releases/download/v0.1.3/whyslow-aarch64-unknown-linux-musl.tar.gz"
      sha256 "278defe9fd2a4238d702d7b961d4de150960b64effdcabbca1066a65c6c81ef1"
    end
    on_intel do
      url "https://github.com/OthmaneBlial/whyslow/releases/download/v0.1.3/whyslow-x86_64-unknown-linux-musl.tar.gz"
      sha256 "7f7f9b7faa8519df0067e7ed5f95bc11bf24491faeb726677d5e5b1fb005d6ae"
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
