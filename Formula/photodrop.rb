# Homebrew formula for photodrop (prebuilt release binaries).
# Mirrors into a tap by copying this file to homebrew-tap/Formula/photodrop.rb
# (tap repo: sahilwasgood/homebrew-tap) — brew audit checks checksums at
# install time, so bump url+sha256 together on every release.
class Photodrop < Formula
  desc "Drop photos and videos into Google Photos from the terminal"
  homepage "https://github.com/sahilwasgood/photodrop"
  version "0.3.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.3.0/photodrop-macos-arm64.tar.gz"
      sha256 "c5067f47c9865b40c5979b1f2eb4bdaa37dca948d53eeeaecf716329479d8f99"
    end
    on_intel do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.3.0/photodrop-macos-x86_64.tar.gz"
      sha256 "f820dc348de11409c8fbb2fd47446a72dddbd220b3e2f3b966da5eecb1b0f61f"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.3.0/photodrop-linux-x86_64.tar.gz"
      sha256 "4370f03a70cc97b56ceac9a5f7b16a2fa210ddfa25f03a6685b82ff9b623b249"
    end
    on_arm do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.3.0/photodrop-linux-aarch64.tar.gz"
      sha256 "2f878d1cf2c2b20519cb30dfc100106d0f153ef454bd6829e0fc4771ded549f3"
    end
  end

  def install
    bin.install "photodrop"
  end

  test do
    assert_match "photodrop", shell_output("#{bin}/photodrop version")
  end
end
