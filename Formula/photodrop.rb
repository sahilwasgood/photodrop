# Homebrew formula for photodrop (prebuilt release binaries).
# Mirrors into a tap by copying this file to homebrew-tap/Formula/photodrop.rb
# (tap repo: sahilwasgood/homebrew-tap) — brew audit checks checksums at
# install time, so bump url+sha256 together on every release.
class Photodrop < Formula
  desc "Drop photos and videos into Google Photos from the terminal"
  homepage "https://github.com/sahilwasgood/photodrop"
  version "0.2.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.2.0/photodrop-macos-arm64.tar.gz"
      sha256 "e4bfc21cd90ea791580dfb55fd183361bc68730f632fc23f46602de1b996e666"
    end
    on_intel do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.2.0/photodrop-macos-x86_64.tar.gz"
      sha256 "29f473f1fce10207b1abdefb34834a5150416cb2bfde5e0c015fd549a7b83dd7"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.2.0/photodrop-linux-x86_64.tar.gz"
      sha256 "9f6332ed412428be30cea0afaab649592491fdd475da00eddd319eaf9d39816c"
    end
    on_arm do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.2.0/photodrop-linux-aarch64.tar.gz"
      sha256 "27471bd6cb4e14607f9dccc2f240e1db29c6d2c8a84b037544a1f7c8b82bb4b7"
    end
  end

  def install
    bin.install "photodrop"
  end

  test do
    assert_match "photodrop", shell_output("#{bin}/photodrop version")
  end
end
