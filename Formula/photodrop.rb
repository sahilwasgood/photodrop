# Homebrew formula for photodrop (prebuilt release binaries).
# Mirrors into a tap by copying this file to homebrew-tap/Formula/photodrop.rb
# (tap repo: sahilwasgood/homebrew-tap) — brew audit checks checksums at
# install time, so bump url+sha256 together on every release.
class Photodrop < Formula
  desc "Drop photos and videos into Google Photos from the terminal"
  homepage "https://github.com/sahilwasgood/photodrop"
  version "0.6.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.6.0/photodrop-macos-arm64.tar.gz"
      sha256 "a4d20dd445f0f45127d58c50b981c63a55a0b72abc2b55d5a995a154acfee240"
    end
    on_intel do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.6.0/photodrop-macos-x86_64.tar.gz"
      sha256 "6de4a3cfd711f7f766320888061534925c4bb97bc64895b4cb479b23c8d0b354"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.6.0/photodrop-linux-x86_64.tar.gz"
      sha256 "7277b3b7fd78c95f837ca463d48beed2bfa629dbd1370a36ec4f6c290f0b24c8"
    end
    on_arm do
      url "https://github.com/sahilwasgood/photodrop/releases/download/v0.6.0/photodrop-linux-aarch64.tar.gz"
      sha256 "af2e2fe19277c05ba50373ebf450f861ce40d3887c0bd169fd58faea3798788e"
    end
  end

  def install
    bin.install "photodrop"
  end

  test do
    assert_match "photodrop", shell_output("#{bin}/photodrop version")
  end
end
