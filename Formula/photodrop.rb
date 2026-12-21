# Homebrew formula for photodrop (prebuilt release binaries).
# Mirrors into a tap by copying this file to homebrew-tap/Formula/photodrop.rb
# (tap repo: sahilwasgood/homebrew-tap) — brew audit checks checksums at
# install time, so bump url+sha256 together on every release.
class Photodrop < Formula
  desc "Drop photos and videos into Google Photos from the terminal"
  homepage "https://github.com/sahilwasgood/photodrop"
  version "0.7.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.7.0/photodrop-macos-arm64.tar.gz"
      sha256 "c802e97c788066275bedbe99570d3644a7f68d32a6d3f2398433929317399210"
    end
    on_intel do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.7.0/photodrop-macos-x86_64.tar.gz"
      sha256 "3d7abe55d85dcbe0713e4bb42ff1b78d09cce3bea42f09a13ec071dadbd9d1d1"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.7.0/photodrop-linux-x86_64.tar.gz"
      sha256 "7611ab613e459eff8368fb323538ae54bb1ab2784a6727918f96107e4cf66366"
    end
    on_arm do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.7.0/photodrop-linux-aarch64.tar.gz"
      sha256 "1ea2f74dc37548fb781d1a22ff6a256b545cbef98eceec130c9590cdd1807afd"
    end
  end

  def install
    bin.install "photodrop"
  end

  test do
    assert_match "photodrop", shell_output("#{bin}/photodrop version")
  end
end
