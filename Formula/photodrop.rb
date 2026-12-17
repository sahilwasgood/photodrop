# Homebrew formula for photodrop (prebuilt release binaries).
# Mirrors into a tap by copying this file to homebrew-tap/Formula/photodrop.rb
# (tap repo: sahilwasgood/homebrew-tap) — brew audit checks checksums at
# install time, so bump url+sha256 together on every release.
class Photodrop < Formula
  desc "Drop photos and videos into Google Photos from the terminal"
  homepage "https://github.com/sahilwasgood/photodrop"
  version "0.5.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.5.0/photodrop-macos-arm64.tar.gz"
      sha256 "976b8075a7551ae6054ef2516575ff6e5081a777ec9b47c366f3821b09feff87"
    end
    on_intel do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.5.0/photodrop-macos-x86_64.tar.gz"
      sha256 "6feda6d1f1dd7483932c7f7a649a4e9e6b7843510cf8b4fdb2e13c4f6d2c8702"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.5.0/photodrop-linux-x86_64.tar.gz"
      sha256 "77928f993cd13b23ae5505c782dd3590a9c1fee42e134285a6ddb5344d9b0b5b"
    end
    on_arm do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.5.0/photodrop-linux-aarch64.tar.gz"
      sha256 "08bfb4f278df672d5af3e9fd025e3d038115e48bf868056c0bf1437a60a64c1c"
    end
  end

  def install
    bin.install "photodrop"
  end

  test do
    assert_match "photodrop", shell_output("#{bin}/photodrop version")
  end
end
