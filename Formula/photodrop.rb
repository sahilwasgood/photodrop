# Homebrew formula for photodrop (prebuilt release binaries).
# Mirrors into a tap by copying this file to homebrew-tap/Formula/photodrop.rb
# (tap repo: sahilwasgood/homebrew-tap) — brew audit checks checksums at
# install time, so bump url+sha256 together on every release.
class Photodrop < Formula
  desc "Drop photos and videos into Google Photos from the terminal"
  homepage "https://github.com/sahilwasgood/photodrop"
  version "0.1.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.1.0/photodrop-macos-arm64.tar.gz"
      sha256 "13ff85cadf7dc15fbfe7b6c8c3a776cbd064ba230560dfc5b92c4e1a431ea1d5"
    end
    on_intel do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.1.0/photodrop-macos-x86_64.tar.gz"
      sha256 "675ebc1bd734a36942a5139481d03b35f70e8e497cc73320fffbee50dc14e89e"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.1.0/photodrop-linux-x86_64.tar.gz"
      sha256 "8a19ee30da16bbc0c8899e49eb11a492444955bf3951d42f712fc0dcd63d5aed"
    end
    on_arm do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.1.0/photodrop-linux-aarch64.tar.gz"
      sha256 "cfedd8a8ba6f5367dbb17225a65792d1822fc7cd5541b034e7aac3da0fd53d54"
    end
  end

  def install
    bin.install "photodrop"
  end

  test do
    assert_match "photodrop", shell_output("#{bin}/photodrop version")
  end
end
