<h1 align="center">photodrop</h1>

<p align="center">
  <a href="https://github.com/sahilwasgood/photodrop/actions/workflows/ci.yml"><img src="https://github.com/sahilwasgood/photodrop/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/licence-MIT-blue" alt="MIT">
  <img src="https://img.shields.io/badge/built%20with-Rust-orange" alt="Rust">
</p>

<p align="center">
  Drop photos and videos into Google Photos from the terminal.<br>
  Native Rust, one small binary, no helper apps, no emulator.
</p>

photodrop speaks Google Photos' mobile upload protocol directly (the same
endpoint the Android app uses), so uploads can use the free endpoint that does
not count against storage quota. It is the standalone engine extracted from
[gphotos](https://github.com/sahilwasgood/gphotos), and a from-scratch Rust
replacement for the Go gotohp client.

---

## Install

Needs Rust (stable) and `curl` at runtime.

**Linux / macOS**

```bash
git clone https://github.com/sahilwasgood/photodrop.git
cd photodrop
./install.sh
photodrop version
```

Prebuilt binaries are on the [releases page](https://github.com/sahilwasgood/photodrop/releases/tag/v0.6.0)
(Linux x86_64/aarch64, macOS, Windows), and `Formula/photodrop.rb` is ready to drop into a Homebrew tap.

**Windows (PowerShell)**

```powershell
git clone https://github.com/sahilwasgood/photodrop.git
cd photodrop
.\install.ps1
photodrop version
```

Prefer cargo directly? `cargo install --path . --locked` also works and puts
`photodrop` in `~/.cargo/bin`. There are no prebuilt packages yet; tagged
`v*` releases will attach per-OS archives with SHA-256 checksums.

## Sign in (once per Google account)

Uploads need their own Google credential, separate from any browser session.
Google enforces this: its device sign-in page asks you to sign in once and
ignores existing web logins.

1. Open <https://accounts.google.com/embedded/setup/v2/android> and sign in.
   No password typing if Google offers it: after the email step choose
   **Try another way** for the phone prompt or passkey QR code, approve on
   your phone, then click **I agree** back on the desktop page. The page
   spins forever after that — normal, the cookie is already issued. (If
   this browser profile is already signed in, it may go straight to consent.)
2. Hand the token to photodrop — easiest first:

```bash
photodrop creds add --from-browser   # Linux: reads it from your local browsers
photodrop creds add -                # or paste it (stdin, no shell history)
photodrop creds list
photodrop verify
```

Phone alternative: with Google Photos (ReVanced/GmsCore) signed in on your
Android phone and USB debugging on, capture the credential from logcat:

```bash
photodrop creds import-adb
```

Credentials live in `~/.config/photodrop/creds.json` (mode 0600). An existing
gotohp `gotohp.config` is migrated copy-only on first use; it is never modified.

## Upload

```bash
photodrop upload holiday.jpg clips/
photodrop upload --saver small.jpg          # storage saver (uses quota)
photodrop upload --use-quota original.mov   # original quality (uses quota)
photodrop upload --account you@gmail.com a.jpg
photodrop upload --album "Goa 2026" a.jpg b.jpg
photodrop upload --album AUTO photos/       # one album per folder
photodrop upload -r --exclude @eaDir backups/
photodrop upload --date-from-filename IMG_20240709_182027.jpg
photodrop organize ~/Downloads/incoming   # sort into 2024/03/… by date (sidecar > filename > mtime)
photodrop stitch a.jpg b.jpg c.jpg        # one tall JPEG (ffmpeg vstack)
photodrop upload --dry-run a.jpg            # hash only, uploads nothing
photodrop duplicates a.jpg                  # existing mediaKey or -
photodrop duplicates --json a.jpg b.jpg     # machine-readable existing/new split
photodrop upload -t 4 holiday/              # 4 parallel uploads (rate-paced)
photodrop upload --pair-live-photos IMG_0001.heic IMG_0001.mov
```

Output is one JSON summary on stdout; exit code is non-zero if any file
failed. Duplicate files are detected by SHA-1 hash check before uploading
and return the existing mediaKey (`--force` uploads anyway).

## Features

| Area | Details |
|---|---|
| Upload | Free / storage-saver / quota modes, per-account selection, folders with `--recursive` and exact-name `--exclude`. |
| Dedup | SHA-1 streaming hash + remote hash-check before any bytes move; `duplicates` reports existing mediaKeys. |
| Resume & retry | Path+size+mtime+SHA-1 state DB skips finished files on reruns; `--errors-file` (+`--errors-append`) writes failed paths for retry; `watch` uploads new files as they appear. |
| Albums | Create, add by key, AUTO per-folder, 500-item batches, 20k split naming. |
| Live Photos | Metadata and filename pairing, blueprint commit, update-existing reconcile. |
| Dates | `--date-from-filename` with gotohp's exact P1–P4 patterns (local timezone, noon default for date-only); Google Takeout sidecar JSON (`photoTakenTime`) wins when present. |
| Safety | Retry-After-aware retries, encrypted-token and token-binding credentials fail with clear guidance, never silently. Account-safety guardrails: `--daily-cap N`, `--require-charging`, `--min-battery <pct>` (Linux), stall watchdog on uploads, temp/placeholder pre-flight skips. |

## Limitations (honest)

- **Account safety:** this tool emulates a Pixel device on Google's private
  mobile endpoint. Users have reported warnings and forced sign-outs — use a
  secondary account, never your main one, and don't upload everything at once.
- Credentials carrying token-binding (`token_binding_alias`, from ADB imports)
  are unsupported; fresh credentials from `creds add` don't have one.
- Default is one upload at a time; `-t/--threads` parallelizes within a
  single rate bucket. Google rate-limits commit RPCs (~480/min/user), so
  bursts are throttled by design to stay well under that ceiling.
- Release binaries are unsigned: on Windows choose SmartScreen "More info → Run anyway"; on macOS right-click → Open once (Gatekeeper). Verify downloads against the published `.sha256` files.
- The protocol is Google's private mobile API. Constants (endpoint IDs,
  device profiles, cert fingerprints) can drift; they are pinned to upstream
  gotohp and noted in `src/uploader.rs` for re-sync.

## Development

```bash
cargo test    # unit tests (hashing, protobuf, parsers, store)
cargo build --release
```

CI builds and tests on Linux, Windows and macOS for every push.

## Licence

MIT — see [LICENSE](LICENSE). Protocol constants and wire formats follow the
open-source gotohp client (MIT).
