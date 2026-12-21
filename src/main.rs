// photodrop — drop photos and videos into Google Photos from the terminal.
// Native Rust implementation of the gotohp upload protocol (auth exchange,
// dedup hash-check, Scotty PUT, protobuf commit); no external helper binary.

mod uploader;
mod livephoto;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use uploader::{Credential, UploadOpts};

const PHOTO_EXTS: &[&str] = &[
    "avif", "bmp", "gif", "heic", "heif", "ico", "jpg", "jpeg", "png", "tif", "tiff",
    "webp", "cr2", "cr3", "nef", "arw", "orf", "raf", "rw2", "pef", "sr2", "dng",
];
const VIDEO_EXTS: &[&str] = &[
    "3gp", "3g2", "asf", "avi", "divx", "m2t", "m2ts", "m4v", "mkv", "mmv", "mod", "mov",
    "mp4", "mpg", "mpeg", "mts", "tod", "wmv", "ts", "webm",
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        None | Some("help") | Some("--help") | Some("-h") => {
            print_help();
            ExitCode::SUCCESS
        }
        Some("version") | Some("--version") | Some("-v") => {
            println!("photodrop {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("creds") => creds_cmd(&args[1..]),
        Some("upload") => upload_cmd(&args[1..]),
        Some("verify") => verify_cmd(),
        Some("doctor") => doctor_cmd(),
        Some("watch") => watch_cmd(&args[1..]),
        Some("organize") => organize_cmd(&args[1..]),
        Some("stitch") => stitch_cmd(&args[1..]),
        Some("split") => split_cmd(&args[1..]),
        Some("duplicates") | Some("check") => duplicates_cmd(&args[1..]),
        Some(other) => {
            eprintln!("photodrop: unknown command '{other}'\nRun 'photodrop help'.");
            ExitCode::from(2)
        }
    }
}

fn print_help() {
    println!(
        "photodrop — drop photos and videos into Google Photos\n\
         \n\
         Usage:\n\
         \x20 photodrop upload [options] <file|dir>...\n\
         \x20 photodrop creds add <oauth_token|-> | list | set <email> | remove <email>\n\
         \x20 photodrop verify\n\
         \x20 photodrop duplicates <file|dir>...\n\
         \x20 photodrop doctor       check curl, credentials and bearer token\n\
         \x20 photodrop watch [options] <dir>...   upload new files as they appear (or --once)\n\
         \x20 photodrop organize [--copy] [--dry-run] [--dest <dir>] <file|dir>...  sort into YYYY/MM folders\n\
         \x20 photodrop stitch [--out <jpg>] [--width <px>] <photo>...   stack photos vertically into one JPEG\n\
         \x20 photodrop split [--max-gb <n>] [--reencode] <video>   split into <=n GiB parts (default 9) for the 10 GB server cap\n\
         \x20 photodrop version\n\
         \n\
         Upload options:\n\
         \x20 --account <email>   upload with this account (default: selected)\n\
         \x20 --saver            storage-saver quality (smaller, uses quota)\n\
         \x20 --use-quota        original quality, counts against storage\n\
         \x20 --force            upload even if the file is already in the library\n\
         \x20 --delete           delete local file after a successful upload\n\
         \x20 --recursive        include subdirectories\n\
         \x20 --exclude <text>   skip directories whose name contains text\n\
         \x20 --album <name|AUTO|key>  add uploads to an album (creates if needed)\n\
         \x20 --date-from-filename     media date from filename (e.g. IMG_20240709_182027.jpg)\n\
         \x20 --disable-filter   upload any file type\n\
         \x20 --dry-run         hash files and print what would happen (no upload)\n\
         \x20 --check-only      full new/exists/unsupported report, uploads nothing\n\
         \x20 --daily-cap <n>   stop after n uploads today (0 = no cap; account-safety guard; PHOTODROP_DAILY_CAP env works too)\n\
         \x20 --require-charging  refuse unless AC power is connected (Linux)\n\
         \x20 --bind <iface>     bind uploads to this interface (repeatable; threads round-robin)\n\
         \x20 --min-battery <pct> refuse below this battery percent (Linux)\n\
         \x20 --errors-file <path>  write failed paths (one per line) for retry\n\
         \x20 --errors-append     append to the errors file instead of replacing it\n\
         \x20 --max-files <n>     stop after n files (0 = no cap)\n\
         \x20 --threads <n> | -t <n>  parallel uploads (default 1; rate-paced)\n\
         \x20 -                  read file paths from stdin (one per line) in upload\n\
         \x20 --pair-live-photos  pair Apple Live Photos (metadata or filename)\n\
         \x20 --pair-live-photos  pair Apple Live Photos (metadata or filename)\
         \x20 --upload-incomplete-live-photos  upload unpaired halves as singles\n\
         \n\
         Sign-in: open Sync robot in gphotos / GoogleUnlimited, or paste an\n\
         EmbeddedSetup oauth_token with: photodrop creds add -"
    );
}

// ---------- creds ----------

fn creds_cmd(args: &[String]) -> ExitCode {
    match args.first().map(|s| s.as_str()) {
        Some("add") => {
            let value = match args.get(1) {
                Some(v) if v == "-" => {
                    let mut buf = String::new();
                    let _ = std::io::stdin().read_to_string(&mut buf);
                    buf.lines().next().unwrap_or("").to_string()
                }
                Some(v) if v == "--from-browser" => match capture_token_from_browser() {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::FAILURE;
                    }
                },
                Some(v) => v.clone(),
                None => {
                    eprintln!("usage: photodrop creds add <oauth_token|-|--from-browser>");
                    return ExitCode::from(2);
                }
            };
            // Raw credential string (Email+Token present): store verbatim
            // like gotohp, no exchange. Required fields are validated.
            let pairs = uploader::parse_form_pairs(&value);
            let get = |k: &str| pairs.iter().find(|(pk, _)| pk == k).map(|(_, v)| v.clone());
            let raw_ok = matches!(get("Email"), Some(ref e) if !e.is_empty())
                && matches!(get("Token"), Some(ref t) if !t.is_empty());
            if raw_ok {
                return match add_raw_credential(&value) {
                    Ok(email) => {
                        println!("added {email}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        ExitCode::FAILURE
                    }
                };
            }
            match uploader::exchange_oauth_token(&value).and_then(|cred| {
                uploader::refresh_bearer(&cred).map(|_| cred)
            }) {
                Ok(cred) => {
                    let email = cred.email.clone();
                    if uploader::upsert_store_at(&uploader::store_path(), cred) {
                        println!("added {email}");
                        ExitCode::SUCCESS
                    } else {
                        eprintln!("could not save credential");
                        ExitCode::FAILURE
                    }
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("list") => {
            let (creds, selected) = uploader::load_store();
            if creds.is_empty() {
                println!("Credentials:");
                println!("No credentials found");
            } else {
                println!("Credentials:");
                for c in &creds {
                    let mark = match &selected {
                        Some(sel) if *sel == c.email => "*",
                        _ => " ",
                    };
                    println!("  {mark} {}", c.email);
                }
                if selected.as_deref().map(|x| !x.is_empty()).unwrap_or(false) {
                    println!("\n* = active");
                }
            }
            println!("\nUse 'photodrop creds set <email>' to change active account (supports partial matching)");
            ExitCode::SUCCESS
        }
        Some("set") => {
            let Some(want) = args.get(1) else {
                eprintln!("usage: photodrop creds set <email>");
                return ExitCode::from(2);
            };
            let (creds, _) = uploader::load_store();
            let exact = creds.iter().find(|c| c.email == *want);
            let chosen = exact.or_else(|| {
                let hits: Vec<&Credential> = creds
                    .iter()
                    .filter(|c| c.email.to_lowercase().contains(&want.to_lowercase()))
                    .collect();
                match hits.len() {
                    1 => Some(hits[0]),
                    0 => None,
                    _ => {
                        eprintln!("multiple credentials match '{want}':");
                        for h in &hits {
                            eprintln!("  - {}", h.email);
                        }
                        eprintln!("Please be more specific");
                        None
                    }
                }
            });
            match chosen {
                Some(c) => {
                    let email = c.email.clone();
                    if uploader::save_store_at(&uploader::store_path(), &creds, &email) {
                        println!("selected {email}");
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::FAILURE
                    }
                }
                None => ExitCode::FAILURE,
            }
        }
        Some("remove") => {
            let Some(want) = args.get(1) else {
                eprintln!("usage: photodrop creds remove <email>");
                return ExitCode::from(2);
            };
            let (mut creds, selected) = uploader::load_store();
            let before = creds.len();
            creds.retain(|c| c.email != *want);
            if creds.len() == before {
                eprintln!("no credentials found for email {want}");
                return ExitCode::FAILURE;
            }
            let keep = match &selected {
                Some(sel) if *sel == *want => String::new(),
                Some(sel) => sel.clone(),
                None => String::new(),
            };
            if uploader::save_store_at(&uploader::store_path(), &creds, &keep) {
                println!("removed {want}");
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Some("import-adb") => {
            // Pre-check for a connected device: `logcat -d` with no device
            // can block on the adb server instead of failing fast.
            let devices = std::process::Command::new("adb").arg("devices").output();
            let has_device = devices
                .map(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .skip(1)
                        .any(|l| l.trim_end().ends_with("\tdevice"))
                })
                .unwrap_or(false);
            if !has_device {
                eprintln!(
                    "no Android device connected — enable USB debugging, connect the phone,                      sign in to Google Photos (ReVanced/GmsCore), then retry"
                );
                return ExitCode::FAILURE;
            }
            let out = std::process::Command::new("adb").args(["logcat", "-d"]).output();
            match out {
                Err(e) => {
                    eprintln!("cannot run adb ({e}) — install Android platform-tools and enable USB debugging");
                    ExitCode::FAILURE
                }
                Ok(o) => {
                    let text = String::from_utf8_lossy(&o.stdout);
                    match parse_adb_credential(&text) {
                        Some(raw) => match add_raw_credential(&raw) {
                            Ok(email) => {
                                println!("added {email} (from ADB logcat)");
                                ExitCode::SUCCESS
                            }
                            Err(e) => {
                                eprintln!("{e}");
                                ExitCode::FAILURE
                            }
                        },
                        None => {
                            eprintln!(
                                "no credential found in logcat — sign in to Google Photos                                  (ReVanced/GmsCore) on the phone, then retry"
                            );
                            ExitCode::FAILURE
                        }
                    }
                }
            }
        }
        _ => {
            eprintln!("usage: photodrop creds add|list|set|remove|import-adb ...");
            ExitCode::from(2)
        }
    }
}

fn verify_cmd() -> ExitCode {
    let (creds, selected) = uploader::load_store();
    let Some(cred) = uploader::find_credential(&creds, "", &selected) else {
        eprintln!("no upload login yet — run: photodrop creds add <oauth_token>");
        return ExitCode::FAILURE;
    };
    match uploader::refresh_bearer(cred) {
        Ok(_) => {
            println!("ok {}", cred.email);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

// ---------- upload ----------

struct UploadArgs {
    paths: Vec<PathBuf>,
    account: String,
    saver: bool,
    quota: bool,
    force: bool,
    delete: bool,
    recursive: bool,
    exclude: String,
    album: String,
    date_from_filename: bool,
    disable_filter: bool,
    dry_run: bool,
    errors_file: String,
    errors_append: bool,
    max_files: usize,
    threads: usize,
    check_only: bool,
    daily_cap: usize,
    require_charging: bool,
    binds: Vec<String>,
    min_battery: u32,
    pair_live_photos: bool,
    upload_incomplete: bool,
    update_existing: bool,
    ignore_metadata: bool,
}

fn parse_upload_args(args: &[String]) -> Result<UploadArgs, String> {
    let mut out = UploadArgs {
        paths: vec![],
        account: String::new(),
        saver: false,
        quota: false,
        force: false,
        delete: false,
        recursive: false,
        exclude: String::new(),
        album: String::new(),
        date_from_filename: false,
        disable_filter: false,
        dry_run: false,
        errors_file: String::new(),
        errors_append: false,
        max_files: 0,
        threads: 1,
        check_only: false,
        daily_cap: std::env::var("PHOTODROP_DAILY_CAP").ok().and_then(|v| v.parse().ok()).unwrap_or(0),
        require_charging: false,
        binds: Vec::new(),
        min_battery: 0,
        pair_live_photos: false,
        upload_incomplete: false,
        update_existing: false,
        ignore_metadata: false,
    };
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let next = |i: &mut usize| -> Result<String, String> {
            *i += 1;
            args.get(*i).cloned().ok_or_else(|| format!("{a} needs a value"))
        };
        match a.as_str() {
            "--saver" => out.saver = true,
            "--use-quota" => out.quota = true,
            "--force" | "-f" => out.force = true,
            "--delete" | "-d" => out.delete = true,
            "--recursive" | "-r" => out.recursive = true,
            "--date-from-filename" => out.date_from_filename = true,
            "--disable-filter" => out.disable_filter = true,
            "--dry-run" => out.dry_run = true,
            "--pair-live-photos" => out.pair_live_photos = true,
            "--upload-incomplete-live-photos" => out.upload_incomplete = true,
            "--update-existing-photos-to-live" => out.update_existing = true,
            "--ignore-apple-metadata" => out.ignore_metadata = true,
            "--account" => out.account = next(&mut i)?,
            "--album" => out.album = next(&mut i)?,
            "--exclude" => out.exclude = next(&mut i)?,
            "--errors-file" => out.errors_file = next(&mut i)?,
            "--errors-append" => out.errors_append = true,
            "--check-only" => out.check_only = true,
            "--require-charging" => out.require_charging = true,
            "--bind" => {
                let v = next(&mut i)?;
                out.binds.push(v);
            }
            "--min-battery" => {
                let v = next(&mut i)?;
                out.min_battery = v.parse().map_err(|_| format!("--min-battery needs a percent, got {v}"))?;
            }
            "--daily-cap" => {
                let v = next(&mut i)?;
                out.daily_cap = v.parse().map_err(|_| format!("--daily-cap needs a number, got {v}"))?;
            }
            "--threads" | "-t" => {
                let v = next(&mut i)?;
                out.threads = v.parse().map_err(|_| format!("--threads needs a number, got {v}"))?;
                if out.threads == 0 {
                    return Err("--threads must be at least 1".into());
                }
            }
            "--max-files" => {
                let v = next(&mut i)?;
                out.max_files = v.parse().map_err(|_| format!("--max-files needs a number, got {v}"))?;
            }
            "-" => out.paths.push(PathBuf::from("-")),
            other if other.starts_with('-') => return Err(format!("unknown flag {other}")),
            other => out.paths.push(PathBuf::from(other)),
        }
        i += 1;
    }
    Ok(out)
}

fn supported(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let ext = ext.to_lowercase();
    PHOTO_EXTS.contains(&ext.as_str()) || VIDEO_EXTS.contains(&ext.as_str())
}

// Google Photos server-side limits, surfaced before uploading as a named
// skip reason instead of a late commit failure. (The 200 MP photo rule
// needs dimension decoding; size is the cheap pre-flight we can do.)
// Files that would upload as garbage: browser temp downloads and
// zero-byte placeholders (some cloud sync tools leave these behind).
fn preflight_skip_reason(path: &Path) -> Option<&'static str> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    for suf in [".crdownload", ".part", ".download", ".tmp", ".partial"] {
        if name.ends_with(suf) {
            return Some("looks like an unfinished download (temp suffix) — finish the download first");
        }
    }
    if std::fs::metadata(path).map(|m| m.len()).ok() == Some(0) {
        return Some("empty file (0 bytes) — placeholder or failed download?");
    }
    None
}

fn oversize_reason(path: &Path) -> Option<&'static str> {
    let size = std::fs::metadata(path).map(|m| m.len()).ok()?;
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    if VIDEO_EXTS.contains(&ext.as_str()) && size > 10 * 1024 * 1024 * 1024 {
        Some("video exceeds the Google Photos 10 GB limit — split it first (photodrop split <file>)")
    } else if PHOTO_EXTS.contains(&ext.as_str()) && size > 200 * 1024 * 1024 {
        Some("photo exceeds the Google Photos 200 MB limit")
    } else {
        None
    }
}

fn expand_inputs(paths: &[PathBuf], recursive: bool, exclude: &str, filter: bool) -> Vec<PathBuf> {
    fn walk(dir: &Path, recursive: bool, exclude: &str, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        items.sort();
        for p in items {
            if p.is_dir() {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if !exclude.is_empty() && name == exclude {
                    continue;
                }
                if recursive {
                    walk(&p, recursive, exclude, out);
                }
            } else {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            walk(p, recursive, exclude, &mut out);
        } else {
            out.push(p.clone());
        }
    }
    if filter {
        out.retain(|p| supported(p));
    }
    // dedup by canonical path
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| {
        let key = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
        seen.insert(key)
    });
    out
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let mp = ((m + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn valid_date_time(y: i64, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> bool {
    if !(1970..=2100).contains(&y) || !(1..=12).contains(&mo) || d == 0 || d > 31 || h > 23 || mi > 59 || s > 60 {
        return false;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let dim = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(mo - 1) as usize];
    d <= dim
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as i64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn current_local_year() -> i64 {
    if let Ok(out) = std::process::Command::new("date").arg("+%Y").output() {
        if let Ok(y) = String::from_utf8_lossy(&out.stdout).trim().parse::<i64>() {
            return y;
        }
    }
    civil_from_days(now_seconds() / 86400).0
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// Wall-clock -> epoch in the process-local timezone via the system `date`
// (libc-correct incl. DST); falls back to UTC arithmetic when unavailable.
fn wall_to_epoch(y: i64, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> i64 {
    let spec = format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}");
    if let Ok(out) = std::process::Command::new("date")
        .args(["-d", &spec, "+%s"])
        .output()
    {
        if out.status.success() {
            if let Ok(v) = String::from_utf8_lossy(&out.stdout).trim().parse::<i64>() {
                return v;
            }
        }
    }
    epoch(y, mo, d, h, mi, s)
}

// Port of gotohp filename_parser.go: patterns P1..P4 in priority order,
// first match per pattern only, validation failures fall to the next pattern.
fn date_from_filename(path: &Path) -> Option<i64> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let b = name.as_bytes();
    let now_year = current_local_year();
    let in_range = |y: i64| y >= 1990 && y <= now_year + 1;
    let digit = |i: usize| b.get(i).map(|c| c.is_ascii_digit()).unwrap_or(false);
    let num = |a: usize, len: usize| -> Option<i64> {
        std::str::from_utf8(b.get(a..a + len)?).ok()?.parse().ok()
    };
    let all_digits = |a: usize, len: usize| (a + len <= b.len()) && (a..a + len).all(|i| digit(i));
    let check = |y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64| -> Option<i64> {
        if in_range(y) && valid_date_time(y, mo as u32, d as u32, h as u32, mi as u32, s as u32) {
            Some(wall_to_epoch(y, mo as u32, d as u32, h as u32, mi as u32, s as u32))
        } else {
            None
        }
    };

    // P1: YYYYMMDD[_-]HHMMSS
    for i in 0..b.len() {
        if all_digits(i, 8) && matches!(b.get(i + 8), Some(b'_') | Some(b'-')) && all_digits(i + 9, 6) {
            if let (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(s)) = (
                num(i, 4), num(i + 4, 2), num(i + 6, 2),
                num(i + 9, 2), num(i + 11, 2), num(i + 13, 2),
            ) {
                if let Some(v) = check(y, mo, d, h, mi, s) {
                    return Some(v);
                }
            }
            break; // first match only; invalid -> next pattern
        }
    }

    // P2: YYYY-MM-DD[sep HHMMSS], date-only -> noon local (gotohp default)
    for i in 0..b.len() {
        if !(all_digits(i, 4) && b.get(i + 4) == Some(&b'-')) {
            continue;
        }
        let mlen = if all_digits(i + 5, 2) { 2 } else if digit(i + 5) { 1 } else { 0 };
        if mlen == 0 || b.get(i + 5 + mlen) != Some(&b'-') {
            continue;
        }
        let dstart = i + 5 + mlen + 1;
        let dlen = if all_digits(dstart, 2) { 2 } else if digit(dstart) { 1 } else { 0 };
        if dlen == 0 {
            continue;
        }
        let (y, mo, d) = (num(i, 4)?, num(i + 5, mlen)?, num(dstart, dlen)?);
        let after = dstart + dlen;
        let (h, mi, s) = if matches!(b.get(after), Some(b' ') | Some(b'_') | Some(b'-'))
            && all_digits(after + 1, 6)
        {
            (
                num(after + 1, 2).unwrap_or(12),
                num(after + 3, 2).unwrap_or(0),
                num(after + 5, 2).unwrap_or(0),
            )
        } else {
            (12, 0, 0)
        };
        if let Some(v) = check(y, mo, d, h, mi, s) {
            return Some(v);
        }
        break; // first match only
    }

    // digit runs for P3/P4
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if digit(i) {
            let start = i;
            while digit(i) {
                i += 1;
            }
            runs.push((start, i - start));
        } else {
            i += 1;
        }
    }

    // P3: exactly 14 contiguous digits at a run boundary
    for &(start, len) in &runs {
        if len == 14 {
            if let (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(s)) = (
                num(start, 4), num(start + 4, 2), num(start + 6, 2),
                num(start + 8, 2), num(start + 10, 2), num(start + 12, 2),
            ) {
                if let Some(v) = check(y, mo, d, h, mi, s) {
                    return Some(v);
                }
            }
            break;
        }
    }

    // P4: exactly 13 digits starting with 1 = epoch milliseconds
    for &(start, len) in &runs {
        if len == 13 && b[start] == b'1' {
            if let Some(ms) = num(start, 13) {
                let secs = ms / 1000;
                let year = civil_from_days(secs.div_euclid(86400)).0;
                if in_range(year) {
                    return Some(secs);
                }
            }
            break;
        }
    }
    None
}

fn epoch(y: i64, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> i64 {
    days_from_civil(y, mo, d) * 86400 + (h as i64) * 3600 + (mi as i64) * 60 + s as i64
}

// Google Takeout sidecar: `<file>.json` or `<file>.supplemental-metadata.json`
// carrying photoTakenTime. Authoritative when present.
fn sidecar_timestamp(path: &Path) -> Option<i64> {
    for suffix in [".json", ".supplemental-metadata.json"] {
        let side = PathBuf::from(format!("{}{suffix}", path.to_string_lossy()));
        let Ok(text) = std::fs::read_to_string(&side) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let raw = v.get("photoTakenTime")?.get("timestamp")?;
        let ts = raw
            .as_str()
            .and_then(|t| t.parse::<i64>().ok())
            .or_else(|| raw.as_i64())
            .or_else(|| raw.as_u64().map(|u| u as i64))?;
        if ts > 0 {
            return Some(ts);
        }
    }
    None
}

fn upload_timestamp(path: &Path, use_filename: bool) -> Option<i64> {
    sidecar_timestamp(path).or_else(|| {
        if use_filename {
            date_from_filename(path)
        } else {
            None
        }
    })
}

// Date source precedence for organizing: sidecar > filename > mtime.
fn media_date(path: &Path) -> (i64, &'static str) {
    if let Some(ts) = sidecar_timestamp(path) {
        return (ts, "sidecar");
    }
    if let Some(ts) = date_from_filename(path) {
        return (ts, "filename");
    }
    let ts = std::fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    (ts, "mtime")
}

fn local_ym(ts: i64) -> (i64, u32) {
    if let Ok(out) = std::process::Command::new("date")
        .args(["-d", &format!("@{ts}"), "+%Y %m"])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let mut parts = text.split_whitespace();
            if let (Some(y), Some(m)) = (parts.next(), parts.next()) {
                if let (Ok(y), Ok(m)) = (y.parse::<i64>(), m.parse::<u32>()) {
                    return (y, m);
                }
            }
        }
    }
    let (y, m, _) = civil_from_days(ts.div_euclid(86400));
    (y, m)
}

fn organize_dest(path: &Path, year: i64, month: u32) -> PathBuf {
    organize_dest_in(path, path.parent().unwrap_or(Path::new(".")), year, month)
}

fn organize_dest_in(path: &Path, base: &Path, year: i64, month: u32) -> PathBuf {
    let name = path.file_name().unwrap_or_default();
    base.join(format!("{year:04}"))
        .join(format!("{month:02}"))
        .join(name)
}

fn organize_cmd(args: &[String]) -> ExitCode {
    let (mut copy, mut dry_run, mut recursive) = (false, false, false);
    let mut dest_root: Option<PathBuf> = None;
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "--copy" => copy = true,
            "--dry-run" => dry_run = true,
            "-r" | "--recursive" => recursive = true,
            "--dest" => {
                i += 1;
                match args.get(i) {
                    Some(v) => dest_root = Some(PathBuf::from(v)),
                    None => {
                        eprintln!("organize: --dest needs a directory");
                        return ExitCode::from(2);
                    }
                }
            }
            other if other.starts_with('-') => {
                eprintln!("organize: unknown option {other}");
                return ExitCode::from(2);
            }
            other => paths.push(PathBuf::from(other)),
        }
        i += 1;
    }
    if paths.is_empty() {
        eprintln!("usage: photodrop organize [--copy] [--dry-run] [-r] [--dest <dir>] <file|dir>...");
        return ExitCode::from(2);
    }
    let files = expand_inputs(&paths, recursive, "", true);
    let mut taken: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    let (mut moved, mut skipped, mut failed) = (0usize, 0usize, 0usize);
    for f in &files {
        let (ts, source) = media_date(f);
        if ts <= 0 {
            skipped += 1;
            println!("{}", serde_json::json!({"path": f.to_string_lossy(), "skipped": "no date"}));
            continue;
        }
        let (y, m) = local_ym(ts);
        let mut dest = match &dest_root {
            Some(root) => organize_dest_in(f, root, y, m),
            None => organize_dest(f, y, m),
        };
        if *f == dest {
            skipped += 1;
            println!("{}", serde_json::json!({"path": f.to_string_lossy(), "skipped": "already organized", "dest": dest.to_string_lossy()}));
            continue;
        }
        // Collision: stem (1).ext, stem (2).ext, ...
        for n in 1.. {
            if !dest.exists() && !taken.contains(&dest) {
                break;
            }
            let stem = f.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let (base, ext) = match stem.rfind('.') {
                Some(i) => (stem[..i].to_string(), stem[i..].to_string()),
                None => (stem.clone(), String::new()),
            };
            dest = match &dest_root {
                Some(root) => organize_dest_in(f, root, y, m),
                None => organize_dest(f, y, m),
            }
            .with_file_name(format!("{base} ({n}){ext}"));
        }
        taken.insert(dest.clone());
        println!("{}", serde_json::json!({
            "path": f.to_string_lossy(), "dest": dest.to_string_lossy(),
            "dateSource": source, "dryRun": dry_run, "copy": copy,
        }));
        if dry_run {
            continue;
        }
        let res = if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).and_then(|()| {
                if copy {
                    std::fs::copy(f, &dest).map(|_| ())
                } else {
                    std::fs::rename(f, &dest).or_else(|_| {
                        std::fs::copy(f, &dest).and_then(|_| std::fs::remove_file(f))
                    })
                }
            })
        } else {
            Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "no parent"))
        };
        match res {
            Ok(()) => {
                moved += 1;
                // Takeout sidecars travel with their media file.
                for suffix in [".json", ".supplemental-metadata.json"] {
                    let side = PathBuf::from(format!("{}{suffix}", f.to_string_lossy()));
                    if side.is_file() {
                        let dest_side = PathBuf::from(format!("{}{suffix}", dest.to_string_lossy()));
                        if !dest_side.exists() {
                            if copy {
                                let _ = std::fs::copy(&side, &dest_side);
                            } else {
                                let _ = std::fs::rename(&side, &dest_side)
                                    .or_else(|_| std::fs::copy(&side, &dest_side).and_then(|_| std::fs::remove_file(&side)));
                            }
                        }
                    }
                }
            }
            Err(e) => {
                failed += 1;
                eprintln!("organize: {} -> {}: {e}", f.to_string_lossy(), dest.to_string_lossy());
            }
        }
    }
    eprintln!("organize: {moved} moved/copied, {skipped} skipped, {failed} failed ({} file(s))", files.len());
    if failed > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

// (AC online?, battery percent) from /sys — Linux only, None elsewhere.
fn power_supply_state() -> Option<(bool, Option<u32>)> {
    #[cfg(target_os = "linux")]
    {
        let base = Path::new("/sys/class/power_supply");
        let rd = std::fs::read_dir(base).ok()?;
        let (mut ac, mut batt): (Option<bool>, Option<u32>) = (None, None);
        for e in rd.flatten() {
            let d = e.path();
            let Ok(kind) = std::fs::read_to_string(d.join("type")) else { continue };
            let kind = kind.trim();
            let read = |f: &str| std::fs::read_to_string(d.join(f)).ok().map(|v| v.trim().to_string());
            match kind {
                "Mains" | "USB" | "AC" => {
                    if ac.is_none() {
                        ac = read("online").map(|v| v == "1");
                    }
                }
                "Battery" => {
                    if batt.is_none() {
                        batt = read("capacity").and_then(|v| v.parse().ok());
                    }
                }
                _ => {}
            }
        }
        Some((ac.unwrap_or(false), batt))
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

fn stitch_cmd(args: &[String]) -> ExitCode {
    let mut out: Option<PathBuf> = None;
    let mut width: u32 = 1080;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                i += 1;
                match args.get(i) {
                    Some(v) => out = Some(PathBuf::from(v)),
                    None => {
                        eprintln!("stitch: --out needs a path");
                        return ExitCode::from(2);
                    }
                }
            }
            "--width" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse().ok()) {
                    Some(v) => width = v,
                    None => {
                        eprintln!("stitch: --width needs a number");
                        return ExitCode::from(2);
                    }
                }
            }
            other if other.starts_with('-') => {
                eprintln!("stitch: unknown option {other}");
                return ExitCode::from(2);
            }
            other => files.push(PathBuf::from(other)),
        }
        i += 1;
    }
    if files.len() < 2 || files.len() > 9 {
        eprintln!("usage: photodrop stitch [--out <jpg>] [--width <px>] <photo>... (2-9 photos)");
        return ExitCode::from(2);
    }
    for f in &files {
        if !f.is_file() {
            eprintln!("stitch: not a file: {}", f.to_string_lossy());
            return ExitCode::FAILURE;
        }
    }
    let dest = out.unwrap_or_else(|| {
        let stem = files[0]
            .file_stem()
            .map(|x| x.to_string_lossy().into_owned())
            .unwrap_or_else(|| "stitched".into());
        std::env::current_dir().unwrap_or_default().join(format!("{stem}-stitched.jpg"))
    });
    let mut fc = String::new();
    for i in 0..files.len() {
        fc.push_str(&format!("[{i}:v]scale={width}:-2[v{i}];"));
    }
    fc.push_str("[v0][v1]vstack=inputs=2[s1]");
    for i in 2..files.len() {
        fc.push_str(&format!(";[s{}][v{i}]vstack=inputs=2[s{}]", i - 1, i));
    }
    let last = format!("s{}", files.len() - 1);
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"]);
    for f in &files {
        cmd.arg("-i").arg(f);
    }
    cmd.args(["-filter_complex", &fc, "-map", &format!("[{last}]"), "-frames:v", "1", "-q:v", "2"]).arg(&dest);
    match cmd.status() {
        Ok(st) if st.success() && dest.is_file() => {
            println!("{}", serde_json::json!({"out": dest.to_string_lossy(), "inputs": files.len(), "width": width}));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("stitch: ffmpeg failed (needs ffmpeg with image2/vstack support)");
            ExitCode::FAILURE
        }
    }
}

fn split_cmd(args: &[String]) -> ExitCode {
    let mut max_gb: f64 = 9.0;
    let mut reencode = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--reencode" => reencode = true,
            "--max-gb" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse().ok()) {
                    Some(v) if v > 0.0 => max_gb = v,
                    _ => {
                        eprintln!("split: --max-gb needs a positive number");
                        return ExitCode::from(2);
                    }
                }
            }
            other if other.starts_with('-') => {
                eprintln!("split: unknown option {other}");
                return ExitCode::from(2);
            }
            other => files.push(PathBuf::from(other)),
        }
        i += 1;
    }
    if files.len() != 1 {
        eprintln!("usage: photodrop split [--max-gb <n>] [--reencode] <video>");
        return ExitCode::from(2);
    }
    let src = &files[0];
    let Ok(meta) = std::fs::metadata(src) else {
        eprintln!("split: cannot read {}", src.to_string_lossy());
        return ExitCode::FAILURE;
    };
    let size = meta.len() as f64;
    let max_bytes = max_gb * 1_073_741_824.0;
    if size <= max_bytes {
        println!("{}", serde_json::json!({"path": src.to_string_lossy(), "parts": [src.to_string_lossy()], "note": "already within the limit"}));
        return ExitCode::SUCCESS;
    }
    let dur = std::process::Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(src)
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<f64>().ok())
        .filter(|d| *d > 0.0);
    let Some(dur) = dur else {
        eprintln!("split: ffprobe could not read the duration (is ffmpeg installed?)");
        return ExitCode::FAILURE;
    };
    let seg_secs = max_bytes * dur / size;
    let stem = src.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(|| "video".into());
    let ext = src.extension().map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(|| "mp4".into());
    let dir = src.parent().unwrap_or(Path::new("."));
    let pattern = dir.join(format!("{}.part%03d.{}", stem, ext));
    // Stream-copy cuts only land on keyframes (fast, lossless, but a part
    // can overshoot when keyframes are sparse — flagged in the report).
    // --reencode forces keyframes at every boundary for exact part sizes.
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i"])
        .arg(src)
        .args(["-map", "0"]);
    if reencode {
        cmd.args([
            "-c:v", "libx264", "-preset", "ultrafast", "-crf", "18",
            "-force_key_frames", &format!("expr:gte(t,n_forced*{seg_secs:.3})"),
            "-c:a", "aac", "-b:a", "128k",
        ]);
    } else {
        cmd.args(["-c", "copy"]);
    }
    cmd.args(["-f", "segment", "-segment_time", &format!("{seg_secs:.3}"), "-reset_timestamps", "1"])
        .arg(&pattern);
    let st = cmd.status();
    match st {
        Ok(s) if s.success() => {
            let mut parts: Vec<(String, u64)> = Vec::new();
            for n in 0..10000 {
                let cand = dir.join(format!("{}.part{:03}.{}", stem, n, ext));
                match std::fs::metadata(&cand) {
                    Ok(m) if m.len() > 0 => parts.push((cand.to_string_lossy().into_owned(), m.len())),
                    _ => break,
                }
            }
            let oversize: Vec<&(String, u64)> = parts.iter().filter(|(_, sz)| *sz as f64 > 10.0 * 1_073_741_824.0).collect();
            for (p, sz) in &parts {
                eprintln!("split: {p} ({:.2} GB)", *sz as f64 / 1_073_741_824.0);
            }
            println!("{}", serde_json::json!({
                "source": src.to_string_lossy(),
                "segmentSeconds": seg_secs,
                "parts": parts.iter().map(|(p, sz)| serde_json::json!({"path": p, "size": sz})).collect::<Vec<_>>(),
                "oversizeParts": oversize.len(),
            }));
            if oversize.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        _ => {
            eprintln!("split: ffmpeg failed");
            ExitCode::FAILURE
        }
    }
}

fn upload_cmd(args: &[String]) -> ExitCode {
    let opts = match parse_upload_args(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("photodrop upload: {e}");
            return ExitCode::from(2);
        }
    };
    if opts.paths.is_empty() {
        eprintln!("usage: photodrop upload [options] <file|dir>...");
        return ExitCode::from(2);
    }
    if !opts.pair_live_photos {
        for (on, name) in [
            (opts.update_existing, "--update-existing-photos-to-live"),
            (opts.ignore_metadata, "--ignore-apple-metadata"),
            (opts.upload_incomplete, "--upload-incomplete-live-photos"),
        ] {
            if on {
                eprintln!("{name} requires --pair-live-photos");
                return ExitCode::FAILURE;
            }
        }
    }
    for p in opts.paths.iter().filter(|p| p.as_os_str() != "-") {
        if let Err(e) = std::fs::metadata(p) {
            eprintln!("invalid upload path {:?}: {e}", p.to_string_lossy());
            return ExitCode::FAILURE;
        }
    }
    let input_paths: Vec<PathBuf> = if opts.paths.len() == 1 && opts.paths[0].as_os_str() == "-" {
        let mut buf = String::new();
        let _ = std::io::stdin().read_to_string(&mut buf);
        parse_path_lines(&buf)
    } else {
        opts.paths.clone()
    };
    let mut files = expand_inputs(&input_paths, opts.recursive, &opts.exclude, !opts.disable_filter);
    if opts.max_files > 0 && files.len() > opts.max_files {
        eprintln!("photodrop: --max-files {} caps {} file(s) to the first {}", opts.max_files, files.len(), opts.max_files);
        files.truncate(opts.max_files);
    }
    let (quality, model) = if opts.quota {
        (3i64, "Pixel 8")
    } else if opts.saver {
        (1i64, "Pixel 2")
    } else {
        (3i64, "Pixel XL")
    };

    if opts.dry_run {
        for f in &files {
            let size = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
            let sha = uploader::sha1_file(f)
                .map(|h| h.iter().map(|b| format!("{b:02x}")).collect::<String>())
                .unwrap_or_default();
            println!(
                "{}",
                serde_json::json!({"path": f.to_string_lossy(), "size": size, "sha1": sha, "dryRun": true})
            );
        }
        return ExitCode::SUCCESS;
    }

    let (creds, selected) = uploader::load_store();
    let Some(cred) = uploader::find_credential(&creds, &opts.account, &selected).cloned() else {
        let want = if opts.account.is_empty() {
            "your selected account".to_string()
        } else {
            opts.account.clone()
        };
        let summary = serde_json::json!({
            "total": files.len(), "succeeded": 0, "failed": files.len(), "skipped": 0,
            "results": files.iter().map(|f| serde_json::json!({
                "path": f.to_string_lossy(), "success": false,
                "error": format!("No upload login for {want} yet — run: photodrop creds add <oauth_token>"),
            })).collect::<Vec<_>>(),
        });
        println!("{}", serde_json::to_string_pretty(&summary).unwrap_or_default());
        return ExitCode::FAILURE;
    };

    let mut cache: Option<(String, i64)> = None;
    let mut results = Vec::new();
    let mut succeeded_keys: Vec<(PathBuf, String)> = Vec::new();
    let (mut succeeded, mut failed, mut skipped) = (0usize, 0usize, 0usize);

    let state_enabled = std::env::var("PHOTODROP_NO_STATE").map(|v| v != "1").unwrap_or(true);
    let state_file = uploader::state_path();
    let mut state: Vec<uploader::StateEntry> = if state_enabled {
        uploader::load_state_at(&state_file)
    } else {
        vec![]
    };
    if opts.check_only {
        // Report only: state cache first, then a read-only remote hash-check
        // per unknown file. Oversize files are named, never uploaded here.
        let mut cache2: Option<(String, i64)> = None;
        let (mut new_files, mut existing, mut unsupported) = (vec![], vec![], vec![]);
        for f in &files {
            if let Some(reason) = oversize_reason(f) {
                unsupported.push(serde_json::json!({"path": f.to_string_lossy(), "reason": reason}));
                continue;
            }
            let size = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
            let hit = if state_enabled {
                uploader::state_lookup_path(&state, f, size, uploader::mtime_ns_of(f))
                    .or_else(|| {
                        uploader::sha1_file(f).ok().and_then(|sha| {
                            uploader::state_lookup(&state, &uploader::sha1_hex(&sha), size)
                        })
                    })
            } else {
                None
            };
            let hit = match hit {
                Some(k) => Some(k),
                None => uploader::sha1_file(f)
                    .ok()
                    .map(|sha| check_duplicate(&cred, &mut cache2, &sha))
                    .filter(|k| !k.is_empty()),
            };
            match hit {
                Some(key) => existing.push(serde_json::json!({"path": f.to_string_lossy(), "mediaKey": key})),
                None => new_files.push(serde_json::json!({"path": f.to_string_lossy()})),
            }
        }
        println!("{}", serde_json::json!({
            "total": files.len(),
            "new": new_files,
            "existing": existing,
            "unsupported": unsupported,
        }));
        return ExitCode::SUCCESS;
    }
    if !opts.binds.is_empty() {
        #[cfg(target_os = "linux")]
        for b in &opts.binds {
            if !Path::new(&format!("/sys/class/net/{b}")).exists() {
                eprintln!("--bind {b}: no such interface on this machine (/sys/class/net/{b} missing)");
                return ExitCode::from(2);
            }
        }
        uploader::set_interfaces(opts.binds.clone());
        eprintln!("bind: {} interface(s) in rotation: {}", opts.binds.len(), opts.binds.join(", "));
    }
    // Batch projection (always printed; free mode costs no storage by design).
    {
        let total_bytes: u64 = files.iter().map(|f| std::fs::metadata(f).map(|m| m.len()).unwrap_or(0)).sum();
        eprintln!("batch: {} file(s), {:.2} GB total", files.len(), total_bytes as f64 / 1_073_741_824.0);
    }
    if opts.daily_cap > 0 {
        let done_today = uploader::uploaded_today(&state);
        if done_today >= opts.daily_cap {
            eprintln!("daily cap reached: {done_today} upload(s) already recorded today (cap {}) — nothing uploaded. Raise --daily-cap or wait until tomorrow (UTC).", opts.daily_cap);
            return ExitCode::FAILURE;
        }
        let remaining = opts.daily_cap - done_today;
        if files.len() > remaining {
            eprintln!("daily cap: only {remaining} of {} file(s) will upload today ({done_today} already done, cap {})", files.len(), opts.daily_cap);
            files.truncate(remaining);
        }
    }
    if opts.require_charging || opts.min_battery > 0 {
        match power_supply_state() {
            None => {
                eprintln!("power gate: --require-charging/--min-battery are only supported on Linux");
                return ExitCode::FAILURE;
            }
            Some((ac_online, batt_pct)) => {
                if opts.require_charging && !ac_online {
                    eprintln!("power gate: not on AC power — plug in or drop --require-charging");
                    return ExitCode::FAILURE;
                }
                if opts.min_battery > 0 {
                    match batt_pct {
                        Some(pct) if pct < opts.min_battery => {
                            eprintln!("power gate: battery at {pct}% is below --min-battery {}% — nothing uploaded", opts.min_battery);
                            return ExitCode::FAILURE;
                        }
                        Some(pct) => eprintln!("power gate: battery {pct}% ok"),
                        None => eprintln!("power gate: no battery readings found — proceeding"),
                    }
                }
            }
        }
    }
    let classified = if opts.pair_live_photos {
        livephoto::classify(&files, opts.ignore_metadata, !opts.upload_incomplete)
    } else {
        livephoto::Classified {
            work: files.iter().cloned().map(livephoto::Work::Single).collect(),
            warnings: vec![],
        }
    };
    let warnings = classified.warnings;
    let total_work = classified.work.len();
    // Scoped worker pool: `threads` workers claim work items by index.
    // Results land in per-index slots, so output order matches input order
    // regardless of completion order; state recording + counts happen on
    // the main thread after the join. Each worker owns a bearer cache.
    type Slot = (serde_json::Value, Option<(PathBuf, String)>, Option<uploader::StateEntry>, u8);
    let limiter = std::sync::Arc::new(uploader::RateLimiter::new());
    let slots: std::sync::Mutex<Vec<Option<Slot>>> =
        std::sync::Mutex::new((0..total_work).map(|_| None).collect());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = opts.threads.max(1).min(total_work.max(1));
    std::thread::scope(|scope| {
        for w in 0..workers {
            let cred = &cred;
            let limiter = &limiter;
            let slots = &slots;
            let next = &next;
            let state_ref = &state;
            let work_ref = &classified.work;
            scope.spawn(move || {
                uploader::bind_thread(w);
                let mut cache: Option<(String, i64)> = None;
                loop {
                    let wi = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if wi >= total_work {
                        break;
                    }
                    let slot: Slot = match &work_ref[wi] {
                        livephoto::Work::Single(f) => {
                            eprintln!("[{}/{}] {}", wi + 1, total_work, f.to_string_lossy());
                            if let Some(reason) = preflight_skip_reason(f).or_else(|| oversize_reason(f)) {
                                slots.lock().unwrap()[wi] = Some((
                                    serde_json::json!({
                                        "path": f.to_string_lossy(), "paths": [f.to_string_lossy()],
                                        "success": false, "skipped": true, "error": reason,
                                    }),
                                    None,
                                    None,
                                    3,
                                ));
                                continue;
                            }
                            let ts_override = upload_timestamp(f, opts.date_from_filename);
                            let up_opts = UploadOpts {
                                force: opts.force,
                                timestamp_override: ts_override,
                            };
                            // Resume state: identical content already uploaded
                            // in an earlier run is skipped without any network.
                            let (file_sha, state_hit) = if state_enabled {
                                let size = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
                                // Unchanged on disk since recording? Skip hashing too.
                                match uploader::state_lookup_path(state_ref, f, size, uploader::mtime_ns_of(f)) {
                                    Some(key) => (None, Some(key)),
                                    None => match uploader::sha1_file(f) {
                                        Ok(sha) => {
                                            let hit = uploader::state_lookup(state_ref, &uploader::sha1_hex(&sha), size);
                                            (Some(sha), hit)
                                        }
                                        Err(_) => (None, None),
                                    },
                                }
                            } else {
                                (None, None)
                            };
                            let entry = |key: &str| {
                                file_sha.map(|sha| uploader::StateEntry {
                                    path: f.to_string_lossy().into_owned(),
                                    size: std::fs::metadata(f).map(|m| m.len()).unwrap_or(0),
                                    sha1: uploader::sha1_hex(&sha),
                                    media_key: key.to_string(),
                                    ts: uploader::now_secs(),
                                    mtime_ns: uploader::mtime_ns_of(f),
                                })
                            };
                            let started = std::time::Instant::now();
                            let outcome_res = if let Some(key) = state_hit {
                                Ok(uploader::UploadOutcome { media_key: key, existing: true })
                            } else {
                                limiter.acquire(3);
                                uploader::upload_one(cred, &mut cache, f, quality, model, &up_opts)
                            };
                            let elapsed = started.elapsed().as_secs_f64();
                            let fsize = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
                            match outcome_res {
                                Ok(outcome) if outcome.existing => (
                                    serde_json::json!({
                                        "path": f.to_string_lossy(), "paths": [f.to_string_lossy()],
                                        "success": false, "skipped": true, "mediaKey": outcome.media_key,
                                    }),
                                    Some((f.clone(), outcome.media_key.clone())),
                                    if state_enabled { entry(&outcome.media_key) } else { None },
                                    1,
                                ),
                                Ok(outcome) => {
                                    if elapsed > 0.05 && fsize > 0 {
                                        eprintln!("  uploaded {:.2} MB/s ({:.1}s)", fsize as f64 / 1_048_576.0 / elapsed, elapsed);
                                    }
                                    if opts.delete {
                                        let _ = std::fs::remove_file(f);
                                    }
                                    (
                                        serde_json::json!({
                                            "path": f.to_string_lossy(), "paths": [f.to_string_lossy()],
                                            "success": true, "mediaKey": outcome.media_key,
                                        }),
                                        Some((f.clone(), outcome.media_key.clone())),
                                        if state_enabled { entry(&outcome.media_key) } else { None },
                                        0,
                                    )
                                }
                                Err(e) => (
                                    serde_json::json!({
                                        "path": f.to_string_lossy(), "paths": [f.to_string_lossy()],
                                        "success": false, "error": e,
                                    }),
                                    None,
                                    None,
                                    2,
                                ),
                            }
                        }
                        livephoto::Work::Pair { photo, video } => {
                            eprintln!("[{}/{}] pair: {} + {}", wi + 1, total_work, photo.to_string_lossy(), video.to_string_lossy());
                            let pair_opts = livephoto::PairOpts {
                                update_existing: opts.update_existing,
                                delete: opts.delete,
                                saver: opts.saver,
                                quota: opts.quota,
                                timestamp_override: upload_timestamp(photo, opts.date_from_filename),
                            };
                            limiter.acquire(6);
                            match livephoto::upload_pair(cred, &mut cache, photo, video, &pair_opts) {
                                Ok(livephoto::PairOutcome::Created(key)) => (
                                    serde_json::json!({
                                        "path": photo.to_string_lossy(),
                                        "paths": [photo.to_string_lossy(), video.to_string_lossy()],
                                        "success": true, "mediaKey": key.clone(),
                                    }),
                                    Some((photo.clone(), key)),
                                    None,
                                    0,
                                ),
                                Ok(livephoto::PairOutcome::SkippedExisting(key)) => (
                                    serde_json::json!({
                                        "path": photo.to_string_lossy(),
                                        "paths": [photo.to_string_lossy(), video.to_string_lossy()],
                                        "success": false, "skipped": true, "mediaKey": key.clone(),
                                    }),
                                    Some((photo.clone(), key)),
                                    None,
                                    1,
                                ),
                                Err(e) => (
                                    serde_json::json!({
                                        "path": photo.to_string_lossy(),
                                        "paths": [photo.to_string_lossy(), video.to_string_lossy()],
                                        "success": false, "error": e,
                                    }),
                                    None,
                                    None,
                                    2,
                                ),
                            }
                        }
                    };
                    slots.lock().unwrap()[wi] = Some(slot);
                }
            });
        }
    });
    let slots = slots.into_inner().unwrap();
    for slot in slots.into_iter().flatten() {
        let (value, key, entry, kind) = slot;
        match kind {
            0 => succeeded += 1,
            1 | 3 => skipped += 1,
            _ => failed += 1,
        }
        if let Some(k) = key {
            succeeded_keys.push(k);
        }
        if state_enabled {
            if let Some(entry) = entry {
                uploader::record_state_at(&state_file, &entry);
                state.retain(|e| e.sha1 != entry.sha1);
                state.push(entry);
            }
        }
        results.push(value);
    }

    let mut album_note: Option<serde_json::Value> = None;
    let mut album_failed = false;
    if !opts.album.is_empty() && !succeeded_keys.is_empty() {
        match apply_album(&cred, &mut cache, model, &opts.album, &succeeded_keys) {
            Ok(note) => album_note = Some(note),
            Err(e) => {
                album_failed = true;
                album_note = Some(serde_json::json!({"error": e}));
            }
        }
    }

    let mut summary = serde_json::json!({
        "total": files.len(), "succeeded": succeeded, "failed": failed, "skipped": skipped,
        "results": results,
    });
    let kept_warnings: Vec<serde_json::Value> = warnings
        .iter()
        .filter(|w| !matches!(w.code.as_str(), "incomplete-live-photo-skipped" | "ambiguous-filename-stem"))
        .map(|w| {
            serde_json::json!({
                "code": w.code, "message": w.message,
                "paths": w.paths.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
            })
        })
        .collect();
    if !kept_warnings.is_empty() {
        summary["warnings"] = serde_json::json!(kept_warnings);
    }
    if let Some(note) = album_note {
        summary["album"] = note;
    }
    if !opts.errors_file.is_empty() {
        let lines: Vec<String> = results
            .iter()
            .filter(|r| r["success"] == false && r.get("skipped").map(|v| v.as_bool() != Some(true)).unwrap_or(true))
            .filter_map(|r| r["path"].as_str().map(|x| x.to_string()))
            .collect();
        let body = if lines.is_empty() { String::new() } else { format!("{}\n", lines.join("\n")) };
        let write_res = if opts.errors_append {
            use std::io::Write;
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&opts.errors_file)
                .and_then(|mut f| f.write_all(body.as_bytes()))
        } else {
            std::fs::write(&opts.errors_file, body)
        };
        if let Err(e) = write_res {
            eprintln!("warning: could not write errors file: {e}");
        }
    }
    println!("{}", serde_json::to_string_pretty(&summary).unwrap_or_default());
    if failed > 0 || album_failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn apply_album(
    cred: &Credential,
    cache: &mut Option<(String, i64)>,
    _model: &str,
    album_arg: &str,
    uploaded: &[(PathBuf, String)],
) -> Result<serde_json::Value, String> {
    // Album RPCs always use a fresh Pixel XL device profile (upstream quirk).
    let model = "Pixel XL";
    if album_arg == "AUTO" {
        // group by full parent path; album name is its basename
        let mut groups: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for (path, key) in uploaded {
            let parent = path
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            groups.entry(parent).or_default().push(key.clone());
        }
        let mut albums = Vec::new();
        for (dir, keys) in &groups {
            let base = Path::new(dir)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let name = if base.is_empty() || base == "." { "Uploads".to_string() } else { base };
            let album_key = create_album_chunked(cred, cache, &name, keys, model)?;
            albums.push(serde_json::json!({"name": name, "key": album_key}));
        }
        return Ok(serde_json::json!({"auto": true, "albums": albums}));
    }
    let keys: Vec<String> = uploaded.iter().map(|(_, k)| k.clone()).collect();
    if uploader::is_album_key(album_arg) {
        for chunk in keys.chunks(500) {
            uploader::add_to_album(cred, cache, album_arg, chunk, model)?;
        }
        return Ok(serde_json::json!({"key": album_arg, "added": keys.len()}));
    }
    let mut created = Vec::new();
    for (i, chunk) in keys.chunks(20000).enumerate() {
        let name = if keys.len() > 20000 {
            format!("{album_arg} ({})", i + 1)
        } else {
            album_arg.to_string()
        };
        let album_key = create_album_chunked(cred, cache, &name, chunk, model)?;
        created.push(serde_json::json!({"name": name, "key": album_key, "added": chunk.len()}));
    }
    Ok(serde_json::json!({"albums": created}))
}

fn create_album_chunked(
    cred: &Credential,
    cache: &mut Option<(String, i64)>,
    name: &str,
    keys: &[String],
    model: &str,
) -> Result<String, String> {
    let (first, rest) = keys.split_at(keys.len().min(500));
    let album_key = uploader::create_album(cred, cache, name, first, model)?;
    for chunk in rest.chunks(500) {
        uploader::add_to_album(cred, cache, &album_key, chunk, model)?;
    }
    Ok(album_key)
}

fn duplicates_cmd(args: &[String]) -> ExitCode {
    let json_mode = args.iter().any(|a| a == "--json");
    let paths: Vec<PathBuf> = args.iter().filter(|a| !a.starts_with('-')).map(PathBuf::from).collect();
    if paths.is_empty() {
        eprintln!("usage: photodrop duplicates <file|dir>...");
        return ExitCode::from(2);
    }
    let files = expand_inputs(&paths, true, "", true);
    let (creds, selected) = uploader::load_store();
    let Some(cred) = uploader::find_credential(&creds, "", &selected).cloned() else {
        eprintln!("no upload login yet — run: photodrop creds add <oauth_token>");
        return ExitCode::FAILURE;
    };
    let mut cache: Option<(String, i64)> = None;
    let (mut existing, mut new_count) = (0usize, 0usize);
    let mut rows: Vec<(PathBuf, String)> = Vec::new();
    for f in &files {
        let Ok(sha) = uploader::sha1_file(f) else { continue };
        let key = check_duplicate(&cred, &mut cache, &sha);
        if key.is_empty() {
            new_count += 1;
        } else {
            existing += 1;
        }
        if !json_mode {
            println!("{}\t{}", f.to_string_lossy(), if key.is_empty() { "-" } else { &key });
        }
        rows.push((f.clone(), key));
    }
    if json_mode {
        println!("{}", duplicates_json(&rows));
    }
    eprintln!("{existing} already uploaded, {new_count} new");
    ExitCode::SUCCESS
}

fn check_duplicate(
    cred: &Credential,
    cache: &mut Option<(String, i64)>,
    sha1: &[u8; 20],
) -> String {
    crate::uploader::hash_check_key(cred, cache, sha1).unwrap_or_default()
}


fn add_raw_credential(value: &str) -> Result<String, String> {
    let pairs = uploader::parse_form_pairs(value);
    let get = |k: &str| {
        pairs
            .iter()
            .find(|(pk, _)| pk == k)
            .map(|(_, v)| v.clone())
            .filter(|v| !v.is_empty())
    };
    let required = ["androidId", "app", "client_sig", "Email", "Token", "lang", "service"];
    let missing: Vec<&str> = required
        .iter()
        .filter(|k| get(k).is_none())
        .cloned()
        .collect();
    if !missing.is_empty() {
        return Err(format!("auth string missing required fields: {missing:?}"));
    }
    let email = get("Email").unwrap();
    let (mut creds, _) = uploader::load_store();
    if creds.iter().any(|c| c.email == email) {
        return Err(format!("auth string with email {email} already exists"));
    }
    creds.push(uploader::parse_credential(value));
    if uploader::save_store_at(&uploader::store_path(), &creds, &email) {
        Ok(email)
    } else {
        Err("could not save credential".into())
    }
}

fn parse_oauth_token_line(text: &str) -> Option<String> {
    text.lines()
        .find_map(|l| l.trim().strip_prefix("oauth_token="))
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn capture_token_from_browser() -> Result<String, String> {
    let script =
        std::env::temp_dir().join(format!("photodrop-gcookies-{}.py", std::process::id()));
    std::fs::write(&script, include_str!("../companion/gcookies.py"))
        .map_err(|e| format!("cannot write cookie helper: {e}"))?;
    let out = std::process::Command::new("python3").arg(&script).output();
    let _ = std::fs::remove_file(&script);
    let out = out.map_err(|e| format!("cannot run python3 cookie helper: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    parse_oauth_token_line(&text).ok_or_else(|| {
        "no oauth_token found in local browsers — complete the EmbeddedSetup page in          your browser first (see README)"
            .to_string()
    })
}

fn parse_adb_credential(text: &str) -> Option<String> {
    for line in text.lines() {
        let Some(pos) = line.find("androidId=") else { continue };
        let rest = &line[pos..];
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '"')
            .unwrap_or(rest.len());
        let cand = rest[..end].trim_end_matches(['"', '\'', ']', ')', ',']);
        if cand.contains("&Email=") && cand.contains("&Token=") {
            return Some(cand.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_oauth_token_line_finds_value() {
        assert_eq!(
            parse_oauth_token_line("noise\noauth_token=abc123\nother=1"),
            Some("abc123".to_string())
        );
        assert_eq!(parse_oauth_token_line("nothing here"), None);
    }

    #[test]
    fn parse_adb_credential_extracts_form_string() {
        let log = "12-15 10:00:00.000 123 456 D GmsCore: auth%2Fphotos.native androidId=abc0123&Email=m%40e.com&Token=TOK&service=x next";
        assert_eq!(
            parse_adb_credential(log).as_deref(),
            Some("androidId=abc0123&Email=m%40e.com&Token=TOK&service=x")
        );
        assert_eq!(parse_adb_credential("nothing"), None);
    }
}


fn version_newer(latest: &str, current: &str) -> bool {
    let nums = |v: &str| -> Vec<u64> {
        v.trim_start_matches('v')
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|p| p.parse().ok())
            .collect()
    };
    let (a, b) = (nums(latest), nums(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

// Notify-only update check: GitHub latest release, cached 24h on disk.
// Failures are silent-ok (doctor must not fail over an update probe).
fn latest_release_tag() -> Option<String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cache_path = uploader::photodrop_config_dir().join("update-check.json");
    if let Ok(text) = std::fs::read_to_string(&cache_path) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            let ts = v.get("ts").and_then(|t| t.as_u64()).unwrap_or(0);
            if now.saturating_sub(ts) < 24 * 3600 {
                if let Some(tag) = v.get("latest").and_then(|t| t.as_str()) {
                    if !tag.is_empty() {
                        return Some(tag.to_string());
                    }
                }
            }
        }
    }
    let out = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "8", "-H", "User-Agent: photodrop-doctor",
               "https://api.github.com/repos/sahilwasgood/photodrop/releases/latest"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let tag = v.get("tag_name")?.as_str()?.to_string();
    let _ = std::fs::create_dir_all(uploader::photodrop_config_dir());
    let _ = std::fs::write(
        &cache_path,
        serde_json::json!({"ts": now, "latest": tag}).to_string(),
    );
    Some(tag)
}

fn doctor_cmd() -> ExitCode {
    let mut ok = true;
    let mut report = |name: &str, passed: bool, detail: &str| {
        if !passed {
            ok = false;
        }
        println!("{} {name}: {detail}", if passed { "ok" } else { "FAIL" });
    };
    match std::process::Command::new("curl").arg("--version").output() {
        Ok(o) if o.status.success() => {
            let first = String::from_utf8_lossy(&o.stdout);
            let name = first.lines().next().unwrap_or("curl").to_string();
            report("curl", true, &name);
        }
        _ => report("curl", false, "not found — uploads need curl"),
    }
    match std::process::Command::new("python3").arg("--version").output() {
        Ok(o) if o.status.success() => report("python3", true, "present (--from-browser available)"),
        _ => report("python3", false, "not found (--from-browser unavailable; manual paste still works)"),
    }
    let (creds, selected) = uploader::load_store();
    let cred = uploader::find_credential(&creds, "", &selected);
    match cred {
        Some(c) => {
            report("credential", true, &format!("{} account(s), selected {}", creds.len(), c.email));
            match uploader::refresh_bearer(c) {
                Ok(_) => report("bearer token", true, "refresh works"),
                Err(e) => report("bearer token", false, &e),
            }
        }
        None => report("credential", false, "none — run: photodrop creds add --from-browser"),
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let creds_path = uploader::photodrop_config_dir().join("creds.json");
        match std::fs::metadata(&creds_path) {
            Ok(m) => {
                let mode = m.permissions().mode() & 0o777;
                report("creds permissions", mode == 0o600, &format!("{:03o} on {}", mode, creds_path.to_string_lossy()));
            }
            Err(_) => report("creds permissions", false, "creds.json not found yet"),
        }
    }
    let entries = uploader::load_state_at(&uploader::state_path());
    report("resume state", true, &format!("{} uploaded file(s) remembered ({} today)", entries.len(), uploader::uploaded_today(&entries)));
    // Config dir must be writable for credentials + resume state.
    let cfg_dir = uploader::photodrop_config_dir();
    let probe = cfg_dir.join(".doctor-write-probe");
    let writable = std::fs::create_dir_all(&cfg_dir).is_ok()
        && std::fs::write(&probe, b"ok").is_ok()
        && std::fs::remove_file(&probe).is_ok();
    report("config dir", writable, &cfg_dir.to_string_lossy());
    // Upload endpoint reachability (TCP only; no bytes sent, no auth used).
    let dns_ok = std::net::TcpStream::connect(("photos.googleapis.com", 443)).is_ok();
    report(
        "upload endpoint",
        dns_ok,
        if dns_ok { "photos.googleapis.com:443 reachable" } else { "photos.googleapis.com:443 unreachable — check network/DNS" },
    );
    if std::env::var("PHOTODROP_NO_UPDATE_CHECK").is_ok() {
        report("update check", true, "skipped (PHOTODROP_NO_UPDATE_CHECK=1)");
    } else {
        match latest_release_tag() {
            Some(tag) if version_newer(&tag, env!("CARGO_PKG_VERSION")) => {
                report("update check", true, &format!("{tag} available (you have {}) — see GitHub releases", env!("CARGO_PKG_VERSION")));
            }
            Some(tag) => report("update check", true, &format!("up to date ({tag} is latest)")),
            None => report("update check", true, "could not check (offline?) — not fatal"),
        }
    }
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

// A file still being copied changes size/mtime between two probes a few
// hundred ms apart; uploading it would store a torn copy. Zero-byte files
// are never stable uploads either.
fn file_stable(path: &Path) -> bool {
    let snap = |p: &Path| {
        std::fs::metadata(p)
            .ok()
            .map(|m| (m.len(), uploader::mtime_ns_of(p)))
    };
    let Some(first) = snap(path) else { return false };
    if first.0 == 0 {
        return false;
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    snap(path) == Some(first)
}

fn new_files(files: &[PathBuf], entries: &[uploader::StateEntry]) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|f| {
            let size = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
            if uploader::state_lookup_path(entries, f, size, uploader::mtime_ns_of(f)).is_some() {
                return false; // unchanged since recording — no hash needed
            }
            match uploader::sha1_file(f) {
                Ok(sha) => {
                    uploader::state_lookup(entries, &uploader::sha1_hex(&sha), size).is_none()
                        && file_stable(f)
                }
                Err(_) => false,
            }
        })
        .cloned()
        .collect()
}

fn collect_dirs(roots: &[PathBuf], recursive: bool, exclude: &str) -> Vec<PathBuf> {
    fn walk(dir: &Path, recursive: bool, exclude: &str, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if !exclude.is_empty() && name == exclude {
                    continue;
                }
                out.push(p.clone());
                if recursive {
                    walk(&p, recursive, exclude, out);
                }
            }
        }
    }
    let mut out = Vec::new();
    for r in roots {
        if r.is_dir() {
            out.push(r.clone());
            walk(r, recursive, exclude, &mut out);
        }
    }
    out
}

fn watch_cmd(args: &[String]) -> ExitCode {
    let mut interval: u64 = 30;
    let mut once = false;
    let mut rest: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--once" => once = true,
            "--interval" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse().ok()) {
                    Some(v) => interval = v,
                    None => {
                        eprintln!("--interval needs seconds");
                        return ExitCode::from(2);
                    }
                }
            }
            other => rest.push(other.to_string()),
        }
        i += 1;
    }
    let opts = match parse_upload_args(&rest) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("photodrop watch: {e}");
            return ExitCode::from(2);
        }
    };
    if opts.paths.is_empty() {
        eprintln!("usage: photodrop watch [--once] [--interval <secs>] [upload options] <dir>...");
        return ExitCode::from(2);
    }
    for p in &opts.paths {
        if let Err(e) = std::fs::metadata(p) {
            eprintln!("invalid watch path {:?}: {e}", p.to_string_lossy());
            return ExitCode::FAILURE;
        }
    }
    if !opts.binds.is_empty() {
        uploader::set_interfaces(opts.binds.clone());
    }
    let mode = if opts.quota { "quota" } else if opts.saver { "saver" } else { "free" };
    let (watch_creds, watch_selected) = uploader::load_store();
    let watch_cred = uploader::find_credential(&watch_creds, &opts.account, &watch_selected).cloned();
    let mut last_uploaded: Vec<(PathBuf, String)> = Vec::new();
    let mut known_dirs: std::collections::HashSet<PathBuf> = Default::default();
    // Event-driven wakeups (notify): the OS tells us when something changes,
    // with the interval poll as the safety net. Best-effort — poll-only on
    // any watcher failure. The watcher handle must outlive the loop.
    use notify::Watcher as _;
    let (ev_tx, ev_rx) = std::sync::mpsc::channel::<notify::Result<notify::Event>>();
    let mut watcher = notify::recommended_watcher(move |res| {
        let _ = ev_tx.send(res);
    })
    .ok();
    if let Some(w) = watcher.as_mut() {
        let mode = if opts.recursive {
            notify::RecursiveMode::Recursive
        } else {
            notify::RecursiveMode::NonRecursive
        };
        for p in &opts.paths {
            if p.is_dir() {
                if let Err(e) = w.watch(p, mode) {
                    eprintln!("watch: could not watch {}: {e}", p.to_string_lossy());
                }
            }
        }
        eprintln!("watch: OS file events on ({}s poll safety net)", interval.max(1));
    } else {
        eprintln!("watch: OS file events unavailable — polling every {}s", interval.max(1));
    }
    let mut ev_rx = if watcher.is_some() { Some(ev_rx) } else { None };
    loop {
        last_uploaded = Vec::new();
        // Notice folders that appear while watching (GoogleUnlimited #13):
        // silent on the first sweep, one line per genuinely new folder.
        {
            let now_dirs: std::collections::HashSet<PathBuf> =
                collect_dirs(&opts.paths, opts.recursive, &opts.exclude).into_iter().collect();
            if !known_dirs.is_empty() {
                let mut fresh: Vec<&PathBuf> = now_dirs.difference(&known_dirs).collect();
                fresh.sort();
                for d in fresh {
                    if opts.recursive {
                        eprintln!("watch: new folder detected: {}", d.to_string_lossy());
                    } else {
                        eprintln!("watch: new folder detected: {} (pass --recursive to watch inside it)", d.to_string_lossy());
                    }
                }
            }
            known_dirs = now_dirs;
        }
        let files = expand_inputs(&opts.paths, opts.recursive, &opts.exclude, !opts.disable_filter);
        let entries = uploader::load_state_at(&uploader::state_path());
        let fresh = new_files(&files, &entries);
        // Same account-safety gates as `upload`: daily cap + power.
        let gated = if opts.daily_cap > 0 && uploader::uploaded_today(&entries) >= opts.daily_cap {
            eprintln!("watch: daily cap reached ({} today) — skipping this sweep's uploads", opts.daily_cap);
            true
        } else if opts.require_charging || opts.min_battery > 0 {
            match power_supply_state() {
                Some((ac, batt)) if (opts.require_charging && !ac) || (opts.min_battery > 0 && batt.map(|b| b < opts.min_battery).unwrap_or(false)) => {
                    eprintln!("watch: power gate closed (ac={ac}, battery={batt:?}) — skipping this sweep");
                    true
                }
                _ => false,
            }
        } else {
            false
        };
        if fresh.is_empty() {
            eprintln!("watch: no new files among {}", files.len());
        } else if gated {
            eprintln!("watch: {} new file(s) held back by the gates above", fresh.len());
        } else {
            eprintln!("watch: uploading {} new file(s)", fresh.len());
            let (ok, out) = uploader::upload_files_native(&fresh, mode, &opts.account, opts.threads);
            println!("{out}");
            if !ok {
                eprintln!("watch: some uploads failed this sweep (will retry next sweep)");
            }
            // record successes into resume state; collect failures for
            // the errors file (watch appends sweep by sweep)
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&out) {
                if let Some(results) = v.get("results").and_then(|r| r.as_array()) {
                    let mut failed_paths: Vec<String> = Vec::new();
                    for r in results {
                        if r.get("success").and_then(|x| x.as_bool()) != Some(true)
                            && r.get("skipped").and_then(|x| x.as_bool()) != Some(true)
                        {
                            if let Some(p) = r.get("path").and_then(|x| x.as_str()) {
                                failed_paths.push(p.to_string());
                            }
                        }
                        if r.get("success").and_then(|x| x.as_bool()) == Some(true) {
                            if let (Some(path), Some(key)) = (
                                r.get("path").and_then(|x| x.as_str()),
                                r.get("mediaKey").and_then(|x| x.as_str()),
                            ) {
                                if let Ok(sha) = uploader::sha1_file(Path::new(path)) {
                                    let entry = uploader::StateEntry {
                                        path: path.to_string(),
                                        size: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
                                        sha1: uploader::sha1_hex(&sha),
                                        media_key: key.to_string(),
                                        ts: uploader::now_secs(),
                                        mtime_ns: uploader::mtime_ns_of(Path::new(path)),
                                    };
                                    uploader::record_state_at(&uploader::state_path(), &entry);
                                    last_uploaded.push((PathBuf::from(path), key.to_string()));
                                }
                            }
                        }
                    }
                    if !opts.errors_file.is_empty() && !failed_paths.is_empty() {
                        use std::io::Write;
                        let body = format!("{}\n", failed_paths.join("\n"));
                        let _ = std::fs::OpenOptions::new()
                            .create(true)
                            .append(true)
                            .open(&opts.errors_file)
                            .and_then(|mut f| f.write_all(body.as_bytes()));
                    }
                }
            }
        }
        if !opts.album.is_empty() && !last_uploaded.is_empty() {
            if let Some(cred) = &watch_cred {
                let mut cache2: Option<(String, i64)> = None;
                match apply_album(cred, &mut cache2, "Pixel XL", &opts.album, &last_uploaded) {
                    Ok(note) => println!("{{\"album\":{note}}}"),
                    Err(e) => eprintln!("watch: album step failed: {e}"),
                }
            }
        }
        if once {
            return ExitCode::SUCCESS;
        }
        // Wait for the next change (or the safety-net interval), then
        // debounce: keep sweeping only after 500 ms of quiet. Only
        // create/write/rename/remove events count — our own sweep reads
        // the files, and ACCESS events would otherwise wake us forever.
        let wait = std::time::Duration::from_secs(interval.max(1));
        let interesting = |kind: &notify::EventKind| {
            matches!(
                kind,
                notify::EventKind::Create(_)
                    | notify::EventKind::Modify(notify::event::ModifyKind::Data(_))
                    | notify::EventKind::Modify(notify::event::ModifyKind::Name(_))
                    | notify::EventKind::Remove(_)
            )
        };
        let mut disconnected = false;
        match &ev_rx {
            Some(rx) => {
                while rx.try_recv().is_ok() {}
                let deadline = std::time::Instant::now() + wait;
                let mut wake = false;
                while !wake {
                    let remaining = deadline.saturating_duration_since(std::time::Instant::now());
                    if remaining.is_zero() {
                        break;
                    }
                    match rx.recv_timeout(remaining) {
                        Ok(Ok(ev)) if interesting(&ev.kind) => wake = true,
                        Ok(_) => continue,
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                            disconnected = true;
                            eprintln!("watch: file-event watcher stopped — polling only");
                            break;
                        }
                    }
                }
                if wake {
                    loop {
                        match rx.recv_timeout(std::time::Duration::from_millis(500)) {
                            Ok(_) => continue,
                            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                                disconnected = true;
                                eprintln!("watch: file-event watcher stopped — polling only");
                                break;
                            }
                        }
                    }
                }
            }
            None => std::thread::sleep(wait),
        }
        if disconnected {
            ev_rx = None;
        }
    }
}

fn duplicates_json(rows: &[(PathBuf, String)]) -> String {
    let existing: Vec<serde_json::Value> = rows
        .iter()
        .filter(|(_, k)| !k.is_empty())
        .map(|(p, k)| serde_json::json!({"path": p.to_string_lossy(), "mediaKey": k}))
        .collect();
    let new_files: Vec<serde_json::Value> = rows
        .iter()
        .filter(|(_, k)| k.is_empty())
        .map(|(p, _)| serde_json::json!({"path": p.to_string_lossy()}))
        .collect();
    serde_json::json!({
        "existing": existing,
        "new": new_files,
        "existingCount": existing.len(),
        "newCount": new_files.len(),
    })
    .to_string()
}

fn parse_path_lines(text: &str) -> Vec<PathBuf> {
    text.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with(';'))
        .map(PathBuf::from)
        .collect()
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    #[test]
    fn duplicates_json_splits_existing_and_new() {
        let rows = vec![
            (PathBuf::from("/a.jpg"), "KEY1".to_string()),
            (PathBuf::from("/b.jpg"), String::new()),
        ];
        let v: serde_json::Value = serde_json::from_str(&duplicates_json(&rows)).unwrap();
        assert_eq!(v["existingCount"], 1);
        assert_eq!(v["newCount"], 1);
        assert_eq!(v["existing"][0]["mediaKey"], "KEY1");
        assert_eq!(v["new"][0]["path"], "/b.jpg");
    }

    #[test]
    fn threads_flag_parses_and_rejects_zero() {
        let args: Vec<String> = ["--threads", "4", "/x.jpg"].iter().map(|s| s.to_string()).collect();
        assert_eq!(parse_upload_args(&args).unwrap().threads, 4);
        let args: Vec<String> = ["-t", "0", "/x.jpg"].iter().map(|s| s.to_string()).collect();
        assert!(parse_upload_args(&args).is_err());
        let args: Vec<String> = ["/x.jpg"].iter().map(|s| s.to_string()).collect();
        assert_eq!(parse_upload_args(&args).unwrap().threads, 1);
    }

    #[test]
    fn file_stable_rejects_empty_and_missing() {
        let dir = std::env::temp_dir().join(format!("photodrop-stable-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let empty = dir.join("empty.bin");
        std::fs::write(&empty, b"").unwrap();
        assert!(!file_stable(&empty));
        assert!(!file_stable(&dir.join("missing.bin")));
        let full = dir.join("full.bin");
        std::fs::write(&full, b"data").unwrap();
        assert!(file_stable(&full));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn preflight_skip_names_temp_and_empty() {
        let dir = std::env::temp_dir().join(format!("photodrop-preflight-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let ok = dir.join("a.jpg");
        std::fs::write(&ok, b"x").unwrap();
        assert_eq!(preflight_skip_reason(&ok), None);
        let cr = dir.join("photo.jpg.crdownload");
        std::fs::write(&cr, b"x").unwrap();
        assert!(preflight_skip_reason(&cr).unwrap().contains("unfinished download"));
        let empty = dir.join("empty.jpg");
        std::fs::write(&empty, b"").unwrap();
        assert!(preflight_skip_reason(&empty).unwrap().contains("0 bytes"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn oversize_reason_names_the_limit() {
        let dir = std::env::temp_dir().join(format!("photodrop-oversize-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let small = dir.join("a.jpg");
        std::fs::write(&small, b"x").unwrap();
        assert_eq!(oversize_reason(&small), None);
        assert_eq!(oversize_reason(&dir.join("missing.jpg")), None);
        // sparse file just over the photo limit: metadata only, no big write
        let big = dir.join("big.jpg");
        let f = std::fs::File::create(&big).unwrap();
        f.set_len(200 * 1024 * 1024 + 1).unwrap();
        drop(f);
        assert_eq!(oversize_reason(&big), Some("photo exceeds the Google Photos 200 MB limit"));
        let bigv = dir.join("big.mp4");
        let f = std::fs::File::create(&bigv).unwrap();
        f.set_len(10 * 1024 * 1024 * 1024 + 1).unwrap();
        drop(f);
        assert_eq!(oversize_reason(&bigv), Some("video exceeds the Google Photos 10 GB limit — split it first (photodrop split <file>)"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn version_newer_compares_numeric_parts() {
        assert!(version_newer("v0.2.0", "0.1.9"));
        assert!(version_newer("1.0", "0.9.9"));
        assert!(!version_newer("v0.1.0", "0.1.0"));
        assert!(!version_newer("0.1", "0.1.0"));
        assert!(!version_newer("v0.0.9", "0.1.0"));
    }

    #[test]
    fn sidecar_timestamp_and_precedence() {
        let dir = std::env::temp_dir().join(format!("photodrop-sidecar-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let media = dir.join("IMG_20200101_120000.jpg");
        std::fs::write(&media, b"x").unwrap();
        // no sidecar yet: filename date applies only when requested
        assert!(upload_timestamp(&media, false).is_none());
        let from_name = upload_timestamp(&media, true).expect("filename pattern P1");
        let side = PathBuf::from(format!("{}.json", media.to_string_lossy()));
        std::fs::write(&side, r#"{"photoTakenTime":{"timestamp":"1000000000"}}"#).unwrap();
        assert_eq!(sidecar_timestamp(&media), Some(1_000_000_000));
        assert_eq!(upload_timestamp(&media, true), Some(1_000_000_000)); // sidecar wins
        assert_eq!(media_date(&media), (1_000_000_000, "sidecar"));
        assert_ne!(from_name, 1_000_000_000);
        assert_eq!(
            organize_dest(&media, 2024, 3),
            dir.join("2024").join("03").join("IMG_20200101_120000.jpg")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_path_lines_skips_blanks_and_comments() {
        let got = parse_path_lines("/a/b.jpg\n\n# comment\n ; another\n/c d.mp4\n");
        assert_eq!(got, vec![PathBuf::from("/a/b.jpg"), PathBuf::from("/c d.mp4")]);
    }
}
