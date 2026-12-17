#!/usr/bin/env bash
# One-command user install (no sudo) for Linux/macOS: builds and installs
# photodrop into ~/.local/bin.
set -euo pipefail

cd "$(dirname "$0")"
PREFIX="${HOME}/.local"

for tool in cargo curl; do
  command -v "$tool" >/dev/null 2>&1 || {
    echo "missing required tool: $tool" >&2
    exit 1
  }
done

echo "building photodrop..."
cargo build --release
install -Dm755 target/release/photodrop "${PREFIX}/bin/photodrop"

echo "installed to ${PREFIX}/bin/photodrop"
echo "next: photodrop creds add --from-browser   # or see README for sign-in options"
case ":${PATH}:" in
  *":${PREFIX}/bin:"*) ;;
  *) echo "note: add ${PREFIX}/bin to your PATH" ;;
esac
