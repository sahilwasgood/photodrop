# photodrop

Drop photos and videos into Google Photos from the terminal.

`photodrop` is a small native Rust uploader. It speaks Google Photos' mobile
upload protocol directly (the same endpoint the Android app uses), so uploads
can use the free endpoint that does not count against storage quota — no
helper binary, no emulator, no browser automation.

It is the standalone engine extracted from the
[gphotos](https://github.com/sahilwasgood/gphotos) desktop app's native
uploader work. The name says what it does: drop a photo, it lands in Photos.

## Install

Requires Rust (stable) and `curl`.

```bash
git clone https://github.com/sahilwasgood/photodrop.git
cd photodrop
cargo build --release
cp target/release/photodrop ~/.local/bin/
```

## Sign in (once per Google account)

Uploads need their own Google credential, separate from any browser session.
Google enforces this: its device sign-in page asks for the password once and
ignores existing web logins.

1. Open <https://accounts.google.com/embedded/setup/v2/android> and sign in.
   No password typing if Google offers it: after the email step choose
   **Try another way** for the phone prompt or passkey QR code, approve on
   your phone, then click **I agree** back on the desktop page. The page
   spins forever after that — normal, the cookie is already issued. (If
   this browser profile is already signed in, it may go straight to consent.)
2. In DevTools (F12 → Application/Storage → Cookies → accounts.google.com),
   copy the `oauth_token` value.
3. Hand it to photodrop. On Linux, `--from-browser` reads the token from
   your local browsers automatically (needs Python 3 with `pycryptodome` and
   `secretstorage`); otherwise paste via stdin (keeps it out of shell history):

```bash
photodrop creds add --from-browser
# or: photodrop creds add -   (then paste the token, Enter)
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
photodrop upload --recursive --exclude @eaDir backups/
photodrop upload --date-from-filename IMG_20240709_182027.jpg
photodrop upload --dry-run a.jpg            # hash only, uploads nothing
photodrop duplicates a.jpg                  # existing mediaKey or -
```

Output is one JSON summary on stdout (same shape gotohp prints); exit code is
non-zero if any file failed. Duplicate files are detected by SHA-1 hash check
and return the existing mediaKey (`--force` uploads anyway).

## Features

- Native auth exchange + bearer refresh; credentials stored as opaque
  gotohp-format form strings (interoperable with gotohp's own config).
- Hash-check dedup, upload session, whole-file PUT, protobuf commit.
- Free / storage-saver / quota modes (Pixel device profiles as upstream).
- Albums: create, add to existing key, AUTO per-folder, 500-item batches.
- Multiple accounts: `creds add/list/set/remove`, `--account`, selected fallback.
- Streaming SHA-1 and disk-streamed uploads — large videos don't load into RAM.
- `verify` (credential + bearer check) and `duplicates` commands.

## Limitations (honest)

- **Account safety:** this tool emulates a Pixel device on Google's private
  mobile endpoint. Users have reported warnings and forced sign-outs — use a
  secondary account, never your main one, and don't upload everything at once.

- Apple Live Photos pairing is supported (`--pair-live-photos`, metadata
  and filename modes, update-existing reconcile); it has unit tests with
  synthetic fixtures but no live-device verification yet.
- Credentials carrying token-binding (`token_binding_alias`, from ADB imports)
  are unsupported; fresh credentials from `creds add` don't have one.
- Sequential uploads only (one file at a time); correctness over concurrency.
- The protocol is Google's private mobile API. Constants (endpoint IDs,
  device profiles, cert fingerprints) can drift; they are pinned to upstream
  gotohp and noted in `src/uploader.rs` for re-sync.

## Licence

MIT — see [LICENSE](LICENSE). Protocol constants and wire formats follow the
open-source gotohp client (MIT).
