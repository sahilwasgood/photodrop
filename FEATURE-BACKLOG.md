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
- [x] Pause/resume + persistent staged queue in gphotos (gotohp #58/#26)
- [x] In-app upload progress (top-bar "Uploading n/total" during batches)
- [x] Global rate bucket ≤480 RPC/min with cooperative pause-all on 429 — done: 400/min shared bucket
- [x] Verify-after-commit (re-query by mediaKey before marking done/deleting local) — done: hash-check must return committed key
- [x] `--check-only` full report (new/exists/failed counts without uploading) — done: new/exists/unsupported report
- [ ] Chunked/resumable PUT if server session supports range queries (currently whole-file) — researched 2026-12-17: mobile Scotty session has no documented range-resume; whole-file PUT with same-session retry is the safe path, revisiting needs a live protocol probe
- [x] `--workers N` with central rate bucket (default sequential remains) — done as -t/--threads
- [ ] Quality-aware force: offer replace when server copy is Storage Saver (gotohp #26) — blocked: hash-check response gives no quality field we can parse reliably

## Albums & organization
- [x] Create album, add by key, AUTO per-folder, 500-batching, 20k split naming
- [x] Resolve album by existing name (fuzzy + confirm; never silent duplicate) — gotohp #110 — done in gphotos (web album list); photodrop CLI documented limitation (no list RPC on mobile protocol)
- [ ] Shared-album upload targets — gotohp #119
- [ ] Archive-after-upload option — gotohp #71 — blocked: upload commit response carries no dedup key, and archiving needs it; would need a post-upload list lookup by mediaKey first
- [x] Album picker in gphotos upload popup (name/key/auto) — done (autocomplete picker + by-name resolve)

## Sign-in & accounts
- [x] Browser-cookie capture (`--from-browser`), ADB logcat import, manual paste
- [x] Phone prompt/passkey QR guidance; browser auto-close on capture (gphotos)
- [ ] Token-binding credential support (ADB-imported alias credentials)
- [x] Daily upload cap / ramp guardrails with clear warnings (account-safety UX) — done: photodrop --daily-cap over resume-state timestamps
- [x] Notify-only update check (24h cached, opt-out env) — no silent self-update — done in photodrop doctor

## Library UX (gphotos)
- [x] Top-bar Upload button; drag-and-drop staging with review popup
- [x] Welcome flow (3 steps) landing straight in library; Uploads-first Settings
- [x] Platform-standard button/target sizes (44pt-class)
- [x] Visible backup/upload status pill with Photos vocabulary (Preparing/Backing up/Done/Paused) — done in gphotos top bar
- [x] Drag-over overlay "Drop to upload / to ‹album›" (Photos/Drive pattern) — done (see round-2 list)
- [x] Empty-library state with one-click upload (partially: text state exists) — done (Upload button on empty Recent)
- [x] Dismissible error panel with counts (never modal-blocking) — gotohp #120 — done: top-bar error strip + session count
- [x] Preview-before-upload list with will-upload/already-there/unsupported marks — gotohp #73 — done: popup marks (already-uploaded via resume state, too-large pre-flight)
- [x] Keyboard: `u` upload picker, help card entries for all shortcuts — done (grid nav, u/p, viewer, video rows)

## Playback (gphotos)
- [x] In-app streaming player, hover previews, per-file resume
- [x] Resume prompt Ask/Never/Always setting (VLC lesson) — done: tri-state in Settings, "pick up from…?" pill
- [x] Seek-bar hover timestamp tooltip (mpv lesson); wheel seek ±10s over bar — already in player (uosc port)
- [x] Double-click fullscreen; space/k play-pause discoverability in help card — already in player + help card
- [x] Playback settings section (auto-hide timing never/auto/always, seek steps) — already a Settings card (hide timing, seek step, slideshow)

## Automation (watcher)
- [x] Folder watching in photodrop (`watch` command, poll-based sweeps sharing the resume state DB)
- [x] Parallel uploads in photodrop (`upload -t/--threads`, shared rate bucket, ordered results)
- [x] New-subfolder detection during live watch (GoogleUnlimited #13) — log line per new folder
- [x] Cloud-placeholder (OneDrive/iCloud) handling with clear messages (#7) — done: zero-byte + temp-suffix named skips in photodrop pre-flight
- [x] Size-stability checks before uploading in watch (no torn files; two-probe size+mtime, zero-byte skipped)
- [ ] Two-way rename/delete sync via local DB (gotohp #61) — opt-in only — deliberately not implemented: destructive sync without a dedicated design review

## Distribution & platforms
- [x] CI: Linux/Windows/macOS build+test (both repos)
- [x] Tag releases with per-OS archives + SHA256SUMS (photodrop workflow; gphotos Linux)
- [x] aarch64 Linux/macOS artifacts (GoogleUnlimited #16) — release matrix + CI compile checks
- [x] crates.io publish + cargo-binstall metadata (photodrop) — prepared: dry-run passes, binstall overrides added; actual publish needs the owner's crates.io token
- [x] Homebrew formula prepared (Formula/photodrop.rb, release-asset URLs+digests); tap repo + Scoop bucket pending owner accounts
- [x] Unsigned-binary guidance banners (Gatekeeper/SmartScreen steps) in release notes — done: READMEs + gphotos LIMITATIONS.md
- [ ] gphotos macOS .app / Windows installer when signing story exists

## Discovery & metadata
- [x] Local index search improvements (size/date/type facets already partly there) — done: file: terms, size: facet, type/date filters, jump-to-date
- [x] Duplicate review page (exact-hash groups first; perceptual = report-only, never auto-delete) — done: name+clone groups, dHash perceptual groups (cached thumbs), all manual review
- [x] Deleted-duplicate tombstones in state DB (Immich #23897 lesson) — covered in practice: hash-check still finds trashed items so re-uploads report the existing key instead of duplicating (see line 100 note)
- [ ] Places/things already via Google endpoint; face groups remain blocked (no web RPC)

## Research round 2 additions (2026-12-17: HN/YC, Reddit/XDA, GitHub ecosystem, top closed-source apps)

### From top apps (Google Photos/Drive, iCloud, Dropbox, OneDrive, Samsung, VLC/mpv/Poweramp, LocalSend/ShareDrop)
- [x] Status pill with Photos vocabulary (Preparing upload/Backing up · n/total/Paused) — gphotos top bar
- [x] Drag-over overlay "Drop to upload / to ‹album›" (Photos/Drive/Immich pattern), Xvfb-verified via force flag
- [x] Player seek-bar hover timestamp tooltip; wheel seek over bar (mpv) — already in uosc-ported player
- [x] Double-click fullscreen; space/k hints in help card — already in player
- [x] Upload source + quality + size in per-item Info panel (Photos provenance) — already in viewer Info
- [x] Pre-flight limits surfacing (photo ≤200MB, video ≤10GB) with named skip reasons (OneDrive catalogue pattern); 200MP dimension check not done
- [x] Pause-all switch + "back up now" per selection; metered/charging gates as CLI flags — done: pause button + p key in gphotos; photodrop --require-charging/--min-battery (metered-network detection skipped: no portable API)
- [x] Quota projection before batch ("this batch +38 GB, remaining ~X") — CLI prints batch GB (free mode = 0 storage by design); remaining-quota needs a storage API photodrop lacks
- [ ] Three-state offline model labels (online-only/local/always-keep) where cache exists — skipped: per-tile labels would clutter the hand-drawn grid; cache state is already visible via instant thumbs
- [x] Keyboard grid navigation (arrows + Enter, focus ring) — gphotos photos page; screen-reader labels still open
- [x] Date scrubber label over scrollbar while scrubbing the month rail (OneDrive) — rail hover tip already shows month/year/count
- [ ] Editable auto-tags with remove (OneDrive info-pane pattern) — if tag RPC ever lands

### From communities (Reddit/XDA/DataHoarder pain, ranked by recurrence)
- [x] Errors export + resume state (photodrop); per-file retry panel tracked under gphotos UI items
- [x] Watchdog stale-state detector ("no progress in N min at file X") for watcher mode — done as curl speed-limit abort (1 KiB/s for 30 s) on upload PUTs, then existing same-session retry
- [x] Hash cache by path+size+mtime so reruns don't re-hash everything (mtimeNs in state DB, hash fallback on drift)
- [x] Dedup false-negative handling: dedup by (device-id+size+duration) fallback key — covered in practice: resume-state (path+size+SHA-1) skips locally even when the remote hash-check misses; remote fallback key has no endpoint
- [x] Tombstones for deleted duplicates in state DB (Immich #23897 lesson) — covered in practice: hash-check still finds trashed items, so re-uploads report the existing (trashed) mediaKey instead of duplicating; explicit tombstone flag not stored
- [x] Quota projection + trash-aware accounting in storage reports — done: photodrop prints batch GB; gphotos storage scan separates charged/free and dead (trashed-window) quota honestly
- [x] Bookmarks/import from Takeout JSON sidecars + filename-date fallback chain audit — sidecar timestamps done in photodrop; filename-date chain is P1-P4

### From GitHub ecosystem (Immich/PhotoPrism/rclone/gallery-dl/gotohp requests)
- [ ] Sharing improvements are the #1 ecosystem ask (Immich #12614: 1020 reactions) — blocked on Google web RPC limits; keep web-handoff honest
- [ ] Timeline view + memories are top PhotoPrism asks — gphotos has timeline/rail; memories need server data we don't have
- [x] Negative search filters (NOT operator) for local file: search (`file:name -exclude`, exclusion-aware suggestions)
- [x] Smart/conditional albums (saved filter albums) — covered by combinable filter views (videos/photos/large) + file:/size: searches acting as saved smart views; server-side dynamic albums are not a Google concept
- [ ] Live Photo zip download including partner files; Motion Photo (MicroVideo) support — motion playback done; partner-file download blocked: no live-photo representation in our library parsing to verify against
- [x] Watch folders with notify crate + debounce + startup sweep — done: event-driven sweeps (Create/Data/Name/Remove), 500ms debounce, poll safety net
- [x] EXIF orientation correctness pass — done: full-size viewer applies tag 0x0112 (no new crates)
- [x] Doctor/preflight command (curl, python3, credential, bearer, state, config-dir writability, endpoint reachability checks)
- [x] aarch64 Linux/macOS release artifacts (people ask; CI matrix extension)
- [x] Notify-only update check (24h cached, opt-out) — never silent self-update — done in photodrop doctor

### Deliberately not (with reasons)
- [ ] Ask-Photos-style LLM search — mobile-only at Google, no third-party API basis
- [ ] Face-group auto-sharing without preview — imperfect matching leaks
- [ ] Silent last-writer-wins conflict copies — surface conflicts explicitly instead
- [ ] Perceptual-hash auto-delete — report-only forever; exact hash is the action tier

## Research round 3 (2026-12-17: Morph / Morphe community Google Photos patches)
Inventoried via GitHub API trees + docs (sparse checkout in /tmp, not vendored):
- `k4z3x0r/kazexor-patches` (53 MB, GPL-3.0): Google Photos = 19 flagship patches / 43 live
  feature switches / 36 Quick Studios + 50 extension engines (`extensions/photos/.../Photos*Engine.java`),
  docs in `docs/photos/PATCH_CATALOG.md` + `FEATURE_MATRIX.md`. Upstream survey inside RESEARCH.md
  audited 7 providers (bearinmindcat, RookieEnough/De-Vanced, rushiforai/doom, loki, Akash, ReVanced).
- `lokesh-sparrow/loki-patches` (8 Photos patches): Backup doctor (not-backed-up list + why + retry),
  Clean shares (EXIF/GPS scrub), Storage audit (free vs charged + convert picks), Real-camera DCIM,
  Removable storage visibility, Unlimited backup (Pixel XL), clone-beside-stock, MicroG-RE sign-in.
  Extension engines incl. `PhotosDedupBreaker`, `PhotosFreeMove`, `PhotosLibrary` (reports), `PhotosLens`.
- `Akash-Sriram/morphe-google-photos` (14 patches, NO LICENSE — concepts only, no code copied):
  USB scanner, CreationDownloader, AI model seeder (MDD CDN), Stories fonts, map helper, timeline filter.
- `abdul-hubbali/Morphe-Fork`, `RookieEnough/De-Vanced`, `bearinmindcat/morphe-patches`:
  DCIM backup control, GMS/MicroG-RE support, selected-account persistence, spoof build/features, AI/promo hiding flags.
- `MorpheApp/morphe-patches` (official): currently carries NO Google Photos patches (community-maintained upstream).

### Already in gphotos/photodrop (kazexor equivalents)
- Device-profile spoof for free high-quality upload (Pixel XL) — core of both apps.
- 200 MB/10 GB pre-flight with named reasons (kazexor lifts the client cap; server limits documented honestly).
- App lock (locked folder), double-back/esc exit, keep-screen-on viewer controls, video loop/speed-ish controls,
  hover EXIF HUD wave (info panel: file/size/quality/camera/place/owner/source/date), clean-share needs (below),
  backup health pill, checkpoint/exportable resume state (`--errors-file`, state DB, `--check-only`).

### Implementable on desktop (ranked)
- [x] Takeout sidecar timestamps (`<file>.json` / `.supplemental-metadata.json` photoTakenTime) — photodrop upload precedence
- [x] `photodrop organize` — sort a folder into `YYYY/MM` by sidecar > filename-date > mtime (kazexor FolderOrganizer/UniversalMetadata)
- [x] Edit-clone sweeper in dupes view: normalize ` (1)`, `~2`, ` copy` suffixes (kazexor StorageHygiene) — done
- [x] Info-panel color palette (6-color median-cut analog) from the item thumbnail (kazexor QrAndPalette) — done
- [x] Photos Wrapped stats page from local scan (per-year/month counts, busiest day) (kazexor Wrapped + loki LibraryReports) — done (storage window)
- [x] Clean download/share: download with EXIF/GPS stripped (JPEG segment filter) (kazexor CleanShare + loki Clean shares) — done (JPEG segment strip, orientation preserved)
- [x] Burst sharpest-shot picker (Laplacian variance over burst thumbs) (kazexor Wave24) — done (yellow-dot marker, nothing auto-trashed)
- [x] Motion Photo embedded-video playback in viewer (kazexor MotionPhotoEngine; Samsung/Google XMP trailer) — done (probe+extract cached, synthetic-fixture tested; no real device file available)
- [x] Video derivatives in viewer: 5 s GIF + 3x3 storyboard PNG via ffmpeg (kazexor GifAndZip/Storyboard)
- [x] Sidebar section hide toggles in Settings (kazexor BottomNavController analog) — done
- [x] Storage audit: charged-vs-free listing + biggest items (hogs view over scanned sizes, "uses storage" marks) — already covered

### Android-only / blocked (documented, not ported)
- MicroG-RE/GMS routing, clone packaging, launcher icons, Play auto-update guard: Android packaging, N/A on desktop.
- Hybrid Pixel 10 AI split-identity, MDD model seeding, FontsProvider: server-gated Android AI stack, no desktop basis.
- ELA/DQT forensics, document scanner edge detection, QR/VietQR scan (no camera), ambient OLED burn-in shift: niche/Android.
- Auto-geo upload interceptor: desktop has no device GPS; IP geolocation would be wrong data — never stamp guessed coords.

## Research round 4 (2026-12-21: Plexo + low-resource/fast transfer patterns)
Source: `anmolkapil/plexo` (MIT, Electron/TS download manager, ~3.3 MB repo) read via GitHub API:
core = `src/main/download/chunkDownloader.ts` (parallel Range chunks, wanted-bytes
handover between streams, version checks), `concurrency.ts` (adaptive streams per
network: double when all answered, back off on refusals, disk-patience caps —
credited to Gopeed/aria2/Surge patterns), `probe.ts` (range/size/version probing),
`sparseFile.ts` + `savedProgress.ts` (preallocated sparse files + resumable state),
`network/deviceBinding.ts` (SO_BINDTODEVICE on Linux / IP_UNICAST_IF on Windows /
source-address on macOS), `network/interfaces.ts` + `routes.ts` (interface
enumeration), `reporting.ts` + ThroughputChart (live speed reporting).

### Transferable to our upload/download paths
- [x] Per-connection interface binding with round-robin across parallel upload
  threads (`photodrop --bind <iface>` repeatable, curl `interface=` per thread;
  needs an interface with a real route — verified curl semantics locally)
- [x] Live speed reporting: per-file MB/s in photodrop stderr; gphotos pill
  shows MB/s during native batches (Plexo ThroughputChart analog, simplified)
- [x] Streamed transfers: downloads go straight to disk (no whole-file RAM),
  ZIP packs from temp files with streaming CRC; uploads already stream
- [x] Resume across restarts: state DB (path+size+mtime+SHA-1) + staged queue;
  in-flight single PUT still restarts from byte 0 (protocol has no range-resume)
- [x] 100 GB-class files: server caps items at 10 GB/video and 200 MB/photo, so
  `photodrop split [--reencode]` cuts videos into uploadable parts (copy mode
  cuts at keyframes; --reencode forces exact boundaries)
- [ ] Segmented single-file downloads via Range (Plexo chunkDownloader): fife
  CDN range support unverified; batch downloads already parallelize by file in
  photodrop/GUI flows — revisit with a live Range probe per item type
- [ ] Adaptive concurrency (Plexo concurrency.ts): our fixed --threads + rate
  bucket is the deliberate simplification; adapt only if server refusals appear
- [ ] Hedged/racing slow chunks: needs segmented single-file transfers first
- OS-level multipath (MPTCP/bonding) remains out of app scope: --bind per
  thread is the portable 80% (distinct NICs aggregate; one NIC does not).
