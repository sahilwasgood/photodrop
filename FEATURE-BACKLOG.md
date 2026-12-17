# Feature backlog (from ongoing multi-source research)

Status key: [x] shipped · [ ] planned · P0/P1/P2 priority from user-pain evidence.
Sources tracked: gotohp/GoogleUnlimited issues, Immich/PhotoPrism trackers,
Reddit (r/DataHoarder, r/selfhosted, r/googlephotos, r/MorpheApp), XDA,
Hacker News/YC, Product Hunt, top-app docs (Google Photos/Drive, VLC, mpv,
Poweramp, Dropbox/OneDrive/iCloud). This file grows as research rounds land.

## Upload engine (photodrop + gphotos shared core)
- [x] Native auth exchange + bearer refresh, JSON credential store, legacy migration
- [x] SHA-1 hash-check dedup before upload; `--force` override
- [x] Resume state DB (path+size+SHA-1 → mediaKey): reruns skip finished files locally
- [x] `--errors-file` for retry lists; `--dry-run`; `duplicates`/`check` remote probe
- [x] Retry-After-aware commit retries; `TokenEncrypted`/challenge errors explained
- [ ] Pause/resume mid-batch with persistent queue (gotohp #58/#26, PR #133 territory)
- [ ] Global rate bucket ≤480 RPC/min with cooperative pause-all on 429
- [ ] Verify-after-commit (re-query by mediaKey before marking done/deleting local)
- [ ] `--check-only` full report (new/exists/failed counts without uploading)
- [ ] Chunked/resumable PUT if server session supports range queries (currently whole-file)
- [ ] `--workers N` with central rate bucket (default sequential remains)
- [ ] Quality-aware force: offer replace when server copy is Storage Saver (gotohp #26)

## Albums & organization
- [x] Create album, add by key, AUTO per-folder, 500-batching, 20k split naming
- [ ] Resolve album by existing name (fuzzy + confirm; never silent duplicate) — gotohp #110
- [ ] Shared-album upload targets — gotohp #119
- [ ] Archive-after-upload option — gotohp #71
- [ ] Album picker in gphotos upload popup (name/key/auto)

## Sign-in & accounts
- [x] Browser-cookie capture (`--from-browser`), ADB logcat import, manual paste
- [x] Phone prompt/passkey QR guidance; browser auto-close on capture (gphotos)
- [ ] Token-binding credential support (ADB-imported alias credentials)
- [ ] Daily upload cap / ramp guardrails with clear warnings (account-safety UX)
- [ ] Notify-only update check (24h cached, opt-out env) — no silent self-update

## Library UX (gphotos)
- [x] Top-bar Upload button; drag-and-drop staging with review popup
- [x] Welcome flow (3 steps) landing straight in library; Uploads-first Settings
- [x] Platform-standard button/target sizes (44pt-class)
- [ ] Visible backup/upload status pill with Photos vocabulary (Preparing/Backing up/Done/Paused)
- [ ] Drag-over overlay "Drop to upload / to ‹album›" (Photos/Drive pattern)
- [ ] Empty-library state with one-click upload (partially: text state exists)
- [ ] Dismissible error panel with counts (never modal-blocking) — gotohp #120
- [ ] Preview-before-upload list with will-upload/already-there/unsupported marks — gotohp #73
- [ ] Keyboard: `u` upload picker (done), help card entries for all shortcuts

## Playback (gphotos)
- [x] In-app streaming player, hover previews, per-file resume
- [ ] Resume prompt Ask/Never/Always setting (VLC lesson) instead of silent resume
- [ ] Seek-bar hover timestamp tooltip (mpv lesson); wheel seek ±10s over bar
- [ ] Double-click fullscreen; space/k play-pause discoverability in help card
- [ ] Playback settings section (auto-hide timing never/auto/always, seek steps)

## Automation (watcher)
- [ ] Folder watching in photodrop (`watch` command) sharing the resume state DB
- [ ] New-subfolder detection during live watch (GoogleUnlimited #13)
- [ ] Cloud-placeholder (OneDrive/iCloud) handling with clear messages (#7)
- [ ] Size-stability + lock checks before uploading (no torn files)
- [ ] Two-way rename/delete sync via local DB (gotohp #61) — opt-in only

## Distribution & platforms
- [x] CI: Linux/Windows/macOS build+test (both repos)
- [x] Tag releases with per-OS archives + SHA256SUMS (photodrop workflow; gphotos Linux)
- [ ] aarch64 Linux/macOS artifacts (GoogleUnlimited #16)
- [ ] crates.io publish + cargo-binstall metadata (photodrop)
- [ ] Homebrew tap (photodrop), own Scoop bucket; Winget only on real demand
- [ ] Unsigned-binary guidance banners (Gatekeeper/SmartScreen steps) in release notes
- [ ] gphotos macOS .app / Windows installer when signing story exists

## Discovery & metadata
- [ ] Local index search improvements (size/date/type facets already partly there)
- [ ] Duplicate review page (exact-hash groups first; perceptual = report-only, never auto-delete)
- [ ] Deleted-duplicate tombstones in state DB (Immich #23897 lesson)
- [ ] Places/things already via Google endpoint; face groups remain blocked (no web RPC)
