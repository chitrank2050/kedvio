# typed: false
# frozen_string_literal: true

# Homebrew Formula for Kedvio
class Kedvio < Formula
  desc "Local-first AI coding agent CLI tool manager with zero runtime overhead"
  homepage "https://github.com/chitrank2050/kedvio"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/chitrank2050/kedvio/releases/download/v0.3.1/kedvio-aarch64-apple-darwin.tar.gz"
      sha256 "703926a5f209ce0f4a36d5b5eeaa891c19672f11eb7abc5ee977411f8f4b464c"
    end
  end

  def install
    bin.install "kedvio"
  end

  test do
    assert_match "kedvio #{version}", shell_output("#{bin}/kedvio --version")
  end
end
