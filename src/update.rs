//! Update check and verified self-update.
//!
//! The check only runs when the user asks for it (`broom update`). Nothing runs in the background
//! and nothing is ever installed without `--yes`.
//!
//! Verification chain for a real update:
//!   1. Download the release asset and `SHA256SUMS.txt` from the tagged GitHub release.
//!   2. Compare the SHA-256 of the downloaded file with the published checksum. Mismatch = abort.
//!   3. If the GitHub CLI is installed and signed in, verify the build provenance attestation
//!      (`gh attestation verify`, pinned to the release workflow). A failed verification = abort.
//!   4. Unpack into a temp folder and swap the binary in place. The previous binary is kept as
//!      `<name>.old` until it can be removed. On Windows the running `.exe` cannot be renamed, so
//!      the verified binary is staged and a helper swaps it as soon as this process has exited.
//!
//! Every failure during download or verification removes the temporary files and leaves the
//! installed binary untouched.

use crate::util;
use std::path::{Path, PathBuf};

pub const REPO: &str = "philppplik/broom";
const API_LATEST: &str = "https://api.github.com/repos/philppplik/broom/releases/latest";
const SUMS_ASSET: &str = "SHA256SUMS.txt";
/// Only provenance from this workflow is accepted, not from any other workflow in the repository.
const RELEASE_WORKFLOW: &str = "philppplik/broom/.github/workflows/release.yml";

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Asset {
    pub name: String,
    #[serde(rename = "browser_download_url")]
    pub url: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Release {
    #[serde(rename = "tag_name")]
    pub tag: String,
    #[serde(rename = "html_url", default)]
    pub url: String,
    #[serde(rename = "published_at", default)]
    pub published_at: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Check {
    pub current: String,
    pub latest: String,
    pub newer: bool,
    pub release_url: String,
    pub published_at: String,
    pub notes: String,
    pub asset: Option<String>,
    pub download_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(tag = "status", content = "detail", rename_all = "snake_case")]
pub enum Attestation {
    Verified,
    Skipped(String),
    Failed(String),
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct UpdateResult {
    pub from: String,
    pub to: String,
    pub asset: String,
    pub sha256: String,
    pub checksum_verified: bool,
    pub attestation: Attestation,
    pub installed_to: String,
    /// Windows: the running binary was locked, so the swap runs right after this process exits.
    pub apply_after_exit: bool,
}

/// How the new binary reached the target path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Install {
    /// The new binary is in place; a restart picks it up.
    Now,
    /// Windows: the running `.exe` was staged and will be swapped when this process exits.
    AfterExit,
}

// ---------------------------------------------------------------- version + checksum math

/// `2.3.1`, `v2.3.1`, `2.3.1-beta.1` -> (2, 3, 1).
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let v = s.trim().trim_start_matches(['v', 'V']);
    let core = v.split(['-', '+']).next()?;
    let mut it = core.split('.');
    let major = it.next()?.parse().ok()?;
    let minor = it.next()?.parse().ok()?;
    let patch = it.next().unwrap_or("0").parse().ok()?;
    if it.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// True only if `latest` is strictly newer than `current` and both parse.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

/// The release asset that fits this OS and native architecture.
pub fn current_asset(os: &str, arch: &str) -> Option<&'static str> {
    let arm = arch.eq_ignore_ascii_case("arm64") || arch.eq_ignore_ascii_case("aarch64");
    match os {
        "windows" => Some(if arm { "broom-windows-arm64.zip" } else { "broom-windows-x64.zip" }),
        "macos" => Some("broom-macos-universal.tar.gz"),
        "linux" => Some(if arm { "broom-linux-arm64.tar.gz" } else { "broom-linux-x64.tar.gz" }),
        _ => None,
    }
}

/// Releases are tagged `vX.Y.Z`; reject anything that is not a plain tag before it goes into a URL.
fn safe_tag(tag: &str) -> bool {
    !tag.is_empty() && tag.len() <= 64 && tag.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
    0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
    0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
    0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
    0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
    0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 (FIPS 180-4) in plain Rust, so the updater needs no extra crate.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let bits = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            *word = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(v);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let data = std::fs::read(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    Ok(sha256_hex(&data))
}

/// Find the hash for `asset` in a `sha256sum`-style sums file.
pub fn checksum_for(sums: &str, asset: &str) -> Option<String> {
    for line in sums.lines() {
        let mut it = line.split_whitespace();
        let (Some(hash), Some(name)) = (it.next(), it.next()) else { continue };
        let name = name.trim_start_matches('*');
        if name == asset && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

// ---------------------------------------------------------------- network

fn fetch(url: &str) -> Result<String, String> {
    if util::has_cmd("curl") {
        let (c, out) = util::run_status(
            "curl",
            &["-fsSL", "--max-time", "20", "-H", "Accept: application/vnd.github+json", "-H", "User-Agent: broom", url],
        );
        if c == 0 {
            return Ok(out);
        }
        return Err(format!("request failed: {}", out.trim()));
    }
    #[cfg(windows)]
    {
        let script = format!(
            "$ProgressPreference='SilentlyContinue';[Console]::OutputEncoding=[Text.Encoding]::UTF8;(Invoke-WebRequest -UseBasicParsing -Uri {} -Headers @{{'User-Agent'='broom';'Accept'='application/vnd.github+json'}}).Content",
            util::ps_quote(url)
        );
        util::ps(&script).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    Err("could not check for updates: curl is not installed".into())
}

fn download(url: &str, dest: &Path) -> Result<(), String> {
    if util::has_cmd("curl") {
        let (c, out) =
            util::run_status("curl", &["-fsSL", "--max-time", "180", "-H", "User-Agent: broom", "-o", &dest.to_string_lossy(), url]);
        if c == 0 {
            return Ok(());
        }
        return Err(format!("download failed: {}", out.trim()));
    }
    #[cfg(windows)]
    {
        let script = format!(
            "$ProgressPreference='SilentlyContinue';Invoke-WebRequest -UseBasicParsing -Uri {} -OutFile {}",
            util::ps_quote(url),
            util::ps_quote(&dest.to_string_lossy())
        );
        util::ps(&script).map(|_| ()).map_err(|e| format!("download failed: {e}"))
    }
    #[cfg(not(windows))]
    Err("download failed: curl is not installed".into())
}

pub fn latest_release() -> Result<Release, String> {
    let body = fetch(API_LATEST)?;
    let rel: Release = serde_json::from_str(&body).map_err(|e| format!("unexpected release data: {e}"))?;
    if rel.tag.trim().is_empty() {
        return Err("release data has no tag".into());
    }
    Ok(rel)
}

/// Read-only update check: asks GitHub for the latest release and compares versions.
/// Returns the summary and the raw release (used by `perform`).
pub fn check() -> Result<(Check, Release), String> {
    let rel = latest_release()?;
    let current = util::VERSION.to_string();
    let newer = is_newer(&rel.tag, &current);
    let want = current_asset(util::os_name(), &util::native_arch());
    let asset = want.and_then(|w| rel.assets.iter().find(|a| a.name == w).cloned());
    let chk = Check {
        current,
        latest: rel.tag.trim_start_matches(['v', 'V']).to_string(),
        newer,
        release_url: rel.url.clone(),
        published_at: rel.published_at.clone(),
        notes: rel.body.clone(),
        download_url: asset.as_ref().map(|a| a.url.clone()),
        asset: asset.map(|a| a.name),
    };
    Ok((chk, rel))
}

// ---------------------------------------------------------------- verification + install

/// Build provenance attestation of the downloaded archive:
/// verified when `gh` is present and signed in to github.com; skipped when it is not; failed otherwise.
/// The release workflow is pinned as the only accepted signer.
pub fn verify_attestation(path: &Path) -> Attestation {
    if !util::has_cmd("gh") {
        return Attestation::Skipped("GitHub CLI (gh) is not installed".into());
    }
    if util::run_status("gh", &["auth", "status", "--hostname", "github.com"]).0 != 0 {
        return Attestation::Skipped("GitHub CLI is not signed in to github.com".into());
    }
    let (c, out) =
        util::run_status("gh", &["attestation", "verify", &path.to_string_lossy(), "--repo", REPO, "--signer-workflow", RELEASE_WORKFLOW]);
    if c == 0 {
        Attestation::Verified
    } else {
        let msg = out.trim();
        Attestation::Failed(if msg.is_empty() { "gh attestation verify failed".into() } else { msg.to_string() })
    }
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            // Never follow or return links: a malicious archive must not point the update at
            // another file on disk.
            let Ok(md) = std::fs::symlink_metadata(&p) else { continue };
            if md.file_type().is_symlink() {
                continue;
            }
            if md.is_dir() {
                stack.push(p);
            } else if md.is_file() && e.file_name().to_string_lossy() == name {
                return Some(p);
            }
        }
    }
    None
}

/// Pick the Broom binary from a `tar -tzf` listing after checking every entry for path tricks
/// (`..`, absolute paths, backslashes, control characters) and rejecting duplicate binaries.
#[cfg(not(windows))]
fn safe_tar_member(listing: &str, want: &str) -> Result<String, String> {
    let mut found: Option<String> = None;
    for raw in listing.lines() {
        let entry = raw.trim_end_matches('\r');
        if entry.is_empty() {
            continue;
        }
        if entry.starts_with('/') || entry.starts_with('\\') || entry.contains('\\') || entry.chars().any(|c| c.is_control()) {
            return Err(format!("refusing archive with unsafe entry: {entry}"));
        }
        let parts: Vec<&str> = entry.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
        if parts.is_empty() || parts.iter().any(|p| *p == ".." || p.starts_with('-')) {
            return Err(format!("refusing archive with unsafe entry: {entry}"));
        }
        if entry.ends_with('/') {
            continue;
        }
        if parts.last() == Some(&want) {
            if found.is_some() {
                return Err(format!("refusing archive with more than one {want}"));
            }
            found = Some(entry.to_string());
        }
    }
    found.ok_or_else(|| format!("the downloaded archive does not contain the Broom binary ({want})"))
}

fn extract(archive: &Path, dest: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        // Check every zip entry before Expand-Archive touches the disk: rooted paths, `..`
        // segments and drive/stream separators are rejected (zip-slip protection).
        let script = format!(
            "$ErrorActionPreference='Stop'; try {{\n\
Add-Type -AssemblyName System.IO.Compression.FileSystem;\n\
$z=[IO.Compression.ZipFile]::OpenRead({arch});\n\
try {{ foreach($e in $z.Entries){{ $n=$e.FullName; $p=$n.Replace('\\','/'); $parts=$p.Split('/'); if([IO.Path]::IsPathRooted($n) -or $p.StartsWith('/') -or $n.Contains(':') -or ($parts -contains '..')){{ throw ('unsafe archive entry: ' + $n) }} }} }} finally {{ $z.Dispose() }};\n\
Expand-Archive -LiteralPath {arch} -DestinationPath {dest} -Force;\n\
'BROOM_ARCHIVE_OK' }} catch {{ 'BROOM_ARCHIVE_ERR: ' + $_.Exception.Message }}",
            arch = util::ps_quote(&archive.to_string_lossy()),
            dest = util::ps_quote(&dest.to_string_lossy())
        );
        let out = util::ps(&script).map_err(|e| format!("could not unpack {}: {e}", archive.display()))?;
        let ok = out.lines().any(|l| l.trim() == "BROOM_ARCHIVE_OK");
        if !ok {
            let msg = out.trim();
            return Err(format!("could not unpack {}: {}", archive.display(), if msg.is_empty() { "archive check failed" } else { msg }));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let (c, list) = util::run_status("tar", &["-tzf", &archive.to_string_lossy()]);
        if c != 0 {
            return Err(format!("could not read {}: {}", archive.display(), list.trim()));
        }
        let member = safe_tar_member(&list, bin_name())?;
        // Extract only the checked binary member, never the whole archive (no symlinks, no
        // links to other paths, no directory entries created from the archive).
        let (c, out) =
            util::run_status("tar", &["-xzf", &archive.to_string_lossy(), "-C", &dest.to_string_lossy(), "--no-same-owner", &member]);
        if c == 0 {
            Ok(())
        } else {
            Err(format!("could not unpack {}: {}", archive.display(), out.trim()))
        }
    }
}

/// Replace `target` with `new_bin`. The old file is kept as `<name>.old` until it is no longer
/// locked (Windows keeps the running executable open), and cleaned up on the next update.
pub fn swap_binary(new_bin: &Path, target: &Path) -> Result<(), String> {
    let Some(dir) = target.parent() else { return Err("target binary has no parent folder".into()) };
    let Some(name) = target.file_name().and_then(|n| n.to_str()) else { return Err("target binary has no file name".into()) };
    std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let staged = dir.join(format!(".{name}.new"));
    std::fs::copy(new_bin, &staged).map_err(|e| format!("could not stage the update: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755));
    }
    let old = dir.join(format!("{name}.old"));
    let _ = std::fs::remove_file(&old);
    let had_old = target.exists();
    if had_old {
        if let Err(e) = std::fs::rename(target, &old) {
            let _ = std::fs::remove_file(&staged);
            return Err(format!("could not replace {}: {e}", target.display()));
        }
    }
    if let Err(e) = std::fs::rename(&staged, target) {
        if had_old {
            let _ = std::fs::rename(&old, target);
        }
        let _ = std::fs::remove_file(&staged);
        return Err(format!("could not replace {}: {e}", target.display()));
    }
    // On Windows this fails while the old binary is still locked; the next update removes it.
    let _ = std::fs::remove_file(&old);
    Ok(())
}

/// Install the new binary, falling back to a deferred swap when Windows has the running `.exe`
/// locked. A direct swap is attempted first so tests and non-running targets behave normally.
pub fn install_binary(new_bin: &Path, target: &Path) -> Result<Install, String> {
    match swap_binary(new_bin, target) {
        Ok(()) => Ok(Install::Now),
        Err(e) => {
            #[cfg(windows)]
            {
                if is_current_exe(target) {
                    schedule_deferred_swap(new_bin, target).map_err(|d| format!("{e}; could not schedule the swap after exit: {d}"))?;
                    return Ok(Install::AfterExit);
                }
            }
            Err(e)
        }
    }
}

#[cfg(windows)]
fn is_current_exe(target: &Path) -> bool {
    let Ok(cur) = std::env::current_exe() else { return false };
    match (std::fs::canonicalize(&cur), std::fs::canonicalize(target)) {
        (Ok(a), Ok(b)) => a == b,
        _ => cur == target,
    }
}

/// PowerShell script for the deferred Windows swap: wait until `pid` has exited, then replace
/// `target` with the staged binary and remove the old one. Kept separate so it can be tested.
#[cfg(windows)]
fn deferred_swap_script(pid: u32, staged: &Path, target: &Path, old: &Path) -> String {
    format!(
        "$ErrorActionPreference='SilentlyContinue'\n\
$deadline=(Get-Date).AddSeconds(120)\n\
while ((Get-Process -Id {pid} -ErrorAction SilentlyContinue) -and ((Get-Date) -lt $deadline)) {{ Start-Sleep -Milliseconds 250 }}\n\
if (Get-Process -Id {pid} -ErrorAction SilentlyContinue) {{ exit 1 }}\n\
Remove-Item -LiteralPath {old} -Force\n\
Move-Item -LiteralPath {target} -Destination {old} -Force\n\
Move-Item -LiteralPath {staged} -Destination {target} -Force\n\
Remove-Item -LiteralPath {old} -Force\n",
        old = util::ps_quote(&old.to_string_lossy()),
        target = util::ps_quote(&target.to_string_lossy()),
        staged = util::ps_quote(&staged.to_string_lossy()),
    )
}

#[cfg(windows)]
fn schedule_deferred_swap(new_bin: &Path, target: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let dir = target.parent().ok_or("target binary has no parent folder")?;
    let name = target.file_name().and_then(|n| n.to_str()).ok_or("target binary has no file name")?;
    let staged = dir.join(format!(".{name}.new"));
    let old = dir.join(format!("{name}.old"));
    std::fs::copy(new_bin, &staged).map_err(|e| format!("could not stage the update: {e}"))?;
    let script = deferred_swap_script(std::process::id(), &staged, target, &old);
    let utf16: Vec<u8> = script.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
    let encoded = util::base64(&utf16);
    std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-EncodedCommand", &encoded])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("could not start the background swap: {e}"))
}

fn bin_name() -> &'static str {
    if cfg!(windows) {
        "broom.exe"
    } else {
        "broom"
    }
}

fn release_sums_url(tag: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/{tag}/{SUMS_ASSET}")
}

/// Download, verify and install the release binary. Call only when the user asked for it.
pub fn perform(rel: &Release) -> Result<UpdateResult, String> {
    let target = std::env::current_exe().map_err(|e| format!("cannot locate the running Broom binary: {e}"))?;
    perform_with(rel, &release_sums_url(&rel.tag), &target, &verify_attestation)
}

/// The whole pipeline of `perform` with the checksum source, the target file and the provenance
/// check passed in. Used by `perform` and exercised end-to-end by the offline pipeline tests.
///
/// Order matters: the checksum is required before the provenance check runs, and nothing is
/// unpacked or written to the target until both checks passed.
pub fn perform_with(rel: &Release, sums_url: &str, target: &Path, verify: &dyn Fn(&Path) -> Attestation) -> Result<UpdateResult, String> {
    if !safe_tag(&rel.tag) {
        return Err(format!("refusing unexpected release tag: {}", rel.tag));
    }
    let asset_name =
        current_asset(util::os_name(), &util::native_arch()).ok_or("no prebuilt Broom binary is published for this platform")?;
    let asset = rel.assets.iter().find(|a| a.name == asset_name).ok_or_else(|| format!("release {} has no asset {asset_name}", rel.tag))?;
    // PID + timestamp + counter: unique also when tests call the pipeline from several threads.
    static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("broom-update-{}-{}-{seq}", std::process::id(), util::now_stamp()));
    std::fs::create_dir_all(&tmp).map_err(|e| format!("could not create temp folder: {e}"))?;
    let res = (|| -> Result<UpdateResult, String> {
        let archive = tmp.join(&asset.name);
        let sums = tmp.join(SUMS_ASSET);
        download(&asset.url, &archive)?;
        download(sums_url, &sums)?;
        let sums_text = std::fs::read_to_string(&sums).map_err(|e| format!("could not read {SUMS_ASSET}: {e}"))?;
        let expected = checksum_for(&sums_text, &asset.name).ok_or_else(|| format!("{SUMS_ASSET} has no entry for {}", asset.name))?;
        let actual = sha256_file(&archive)?;
        if actual != expected {
            return Err(format!("checksum mismatch for {} (expected {expected}, got {actual}) - update aborted", asset.name));
        }
        let attestation = verify(&archive);
        if let Attestation::Failed(why) = &attestation {
            return Err(format!("build provenance check failed - update aborted: {why}"));
        }
        let extract_dir = tmp.join("extract");
        std::fs::create_dir_all(&extract_dir).map_err(|e| format!("could not create extract folder: {e}"))?;
        extract(&archive, &extract_dir)?;
        let new_bin = find_file(&extract_dir, bin_name()).ok_or("the downloaded archive does not contain the Broom binary")?;
        let mode = install_binary(&new_bin, target)?;
        Ok(UpdateResult {
            from: util::VERSION.to_string(),
            to: rel.tag.trim_start_matches(['v', 'V']).to_string(),
            asset: asset.name.clone(),
            sha256: actual,
            checksum_verified: true,
            attestation,
            installed_to: target.display().to_string(),
            apply_after_exit: matches!(mode, Install::AfterExit),
        })
    })();
    // Always remove the downloaded files, also when a check failed.
    let _ = std::fs::remove_dir_all(&tmp);
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            sha256_hex(b"The quick brown fox jumps over the lazy dog"),
            "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592"
        );
    }

    #[test]
    fn sha256_handles_block_boundaries() {
        // 55, 56 and 64 bytes force the padding to spill into an extra block.
        assert_eq!(sha256_hex(&[b'a'; 55]), "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318");
        assert_eq!(sha256_hex(&[b'a'; 56]), "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a");
        assert_eq!(sha256_hex(&[b'a'; 64]), "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb");
    }

    #[test]
    fn version_compare() {
        assert_eq!(parse_version("v2.2.0"), Some((2, 2, 0)));
        assert_eq!(parse_version("2.10.0-beta.1"), Some((2, 10, 0)));
        assert_eq!(parse_version("nope"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert!(is_newer("v2.3.0", "2.2.0"));
        assert!(is_newer("2.10.0", "2.9.9"));
        assert!(!is_newer("v2.2.0", "2.2.0"));
        assert!(!is_newer("v2.1.9", "2.2.0"));
        assert!(!is_newer("garbage", "2.2.0"));
    }

    #[test]
    fn checksum_lookup() {
        let sums = "aaaa000000000000000000000000000000000000000000000000000000000000  broom-windows-x64.zip\n\
                    bbbb000000000000000000000000000000000000000000000000000000000000 *broom-linux-x64.tar.gz\n";
        assert_eq!(
            checksum_for(sums, "broom-windows-x64.zip"),
            Some("aaaa000000000000000000000000000000000000000000000000000000000000".into())
        );
        assert_eq!(
            checksum_for(sums, "broom-linux-x64.tar.gz"),
            Some("bbbb000000000000000000000000000000000000000000000000000000000000".into())
        );
        assert_eq!(checksum_for(sums, "broom-linux-arm64.tar.gz"), None);
        assert_eq!(checksum_for("not-a-hash  broom-windows-x64.zip", "broom-windows-x64.zip"), None);
    }

    #[test]
    fn asset_names_per_platform() {
        assert_eq!(current_asset("windows", "x64"), Some("broom-windows-x64.zip"));
        assert_eq!(current_asset("windows", "ARM64"), Some("broom-windows-arm64.zip"));
        assert_eq!(current_asset("linux", "x64"), Some("broom-linux-x64.tar.gz"));
        assert_eq!(current_asset("linux", "ARM64"), Some("broom-linux-arm64.tar.gz"));
        assert_eq!(current_asset("macos", "x64"), Some("broom-macos-universal.tar.gz"));
        assert_eq!(current_asset("plan9", "x64"), None);
        assert!(!safe_tag("../evil"));
        assert!(safe_tag("v2.3.0"));
    }

    #[cfg(not(windows))]
    #[test]
    fn tar_listing_rejects_traversal_and_ambiguous_binaries() {
        let good = "broom-linux-x64/\nbroom-linux-x64/broom\nbroom-linux-x64/README.md\n";
        assert_eq!(safe_tar_member(good, "broom").unwrap(), "broom-linux-x64/broom");
        let good_dot = "./broom\n";
        assert_eq!(safe_tar_member(good_dot, "broom").unwrap(), "./broom");
        for bad in ["../evil/broom\n", "/abs/broom\n", "a/../../broom\n", "a\\..\\broom\n", "-C/broom\n", "bad\u{1}/broom\n"] {
            assert!(safe_tar_member(bad, "broom").is_err(), "must reject {bad:?}");
        }
        assert_eq!(safe_tar_member("a/broom\n", "broom").unwrap(), "a/broom", "nested binary is fine");
        assert!(safe_tar_member("a/broom\nb/broom\n", "broom").is_err(), "duplicate binaries must be rejected");
        assert!(safe_tar_member("broom-linux-x64/\n", "broom").is_err(), "missing binary must be an error");
    }

    #[test]
    fn find_file_skips_symlinks() {
        let base = std::env::temp_dir().join(format!("broom-update-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("real")).unwrap();
        let outside = base.join("outside");
        std::fs::write(&outside, b"outside").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, base.join("real").join("broom")).unwrap();
            assert!(find_file(&base, "broom").is_none(), "a symlink must never be returned as the update binary");
            std::fs::remove_file(base.join("real").join("broom")).unwrap();
        }
        std::fs::write(base.join("real").join("broom"), b"real").unwrap();
        assert_eq!(find_file(&base, "broom").unwrap(), base.join("real").join("broom"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn swap_binary_replaces_and_creates() {
        let base = std::env::temp_dir().join(format!("broom-update-swap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let new_bin = base.join("downloaded");
        std::fs::write(&new_bin, b"new binary").unwrap();
        let target = base.join("bin").join("broom");
        // creates a missing target with its parent folder
        swap_binary(&new_bin, &target).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"new binary");
        // replaces an existing target and leaves no staging/backup file behind
        std::fs::write(&new_bin, b"even newer").unwrap();
        swap_binary(&new_bin, &target).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"even newer");
        assert!(!base.join("bin").join("broom.old").exists());
        assert!(!base.join("bin").join(".broom.new").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(windows)]
    #[test]
    fn deferred_swap_script_waits_and_quotes_paths() {
        let s = deferred_swap_script(
            4242,
            Path::new(r"C:\Apps\Broom\.broom.exe.new"),
            Path::new(r"C:\Apps\Broom\broom.exe"),
            Path::new(r"C:\Apps\Broom\broom.exe.old"),
        );
        assert!(s.contains("Get-Process -Id 4242"), "script must wait for the running process: {s}");
        assert!(s.contains("Move-Item -LiteralPath 'C:\\Apps\\Broom\\.broom.exe.new' -Destination 'C:\\Apps\\Broom\\broom.exe'"));
        assert!(s.contains("Remove-Item -LiteralPath 'C:\\Apps\\Broom\\broom.exe.old'"));
        let tricky = deferred_swap_script(
            1,
            Path::new(r"C:\it's here\.b.new"),
            Path::new(r"C:\it's here\b.exe"),
            Path::new(r"C:\it's here\b.exe.old"),
        );
        assert!(tricky.contains("'C:\\it''s here\\.b.new'"), "single quotes must be doubled: {tricky}");
    }
}

/// Offline integration tests for the whole update pipeline: download (local `file://` release),
/// SHA-256 verification, archive extraction, swap and every verification failure mode.
#[cfg(test)]
mod pipeline_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("broom-update-pipeline-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// `file://` URL for a local path (curl-compatible, also on Windows drive letters).
    fn file_url(p: &Path) -> String {
        let mut s = p.to_string_lossy().replace('\\', "/");
        if !s.starts_with('/') {
            s.insert(0, '/');
        }
        let enc: String = s
            .chars()
            .map(|c| match c {
                '%' => "%25".to_string(),
                ' ' => "%20".to_string(),
                '#' => "%23".to_string(),
                '?' => "%3F".to_string(),
                other => other.to_string(),
            })
            .collect();
        format!("file://{enc}")
    }

    fn make_archive(dir: &Path, asset_name: &str, file_name: &str, content: &[u8]) -> PathBuf {
        let pkg = dir.join("pkg");
        let _ = std::fs::remove_dir_all(&pkg);
        std::fs::create_dir_all(&pkg).unwrap();
        let inner = pkg.join(file_name);
        std::fs::write(&inner, content).unwrap();
        let archive = dir.join(asset_name);
        let _ = std::fs::remove_file(&archive);
        #[cfg(windows)]
        {
            let script = format!(
                "Compress-Archive -LiteralPath {} -DestinationPath {} -Force",
                util::ps_quote(&inner.to_string_lossy()),
                util::ps_quote(&archive.to_string_lossy())
            );
            util::ps(&script).expect("create zip archive");
        }
        #[cfg(not(windows))]
        {
            let status = std::process::Command::new("tar")
                .args(["-czf", &archive.to_string_lossy(), "-C", &pkg.to_string_lossy(), file_name])
                .status()
                .expect("run tar");
            assert!(status.success(), "tar could not create the test archive");
        }
        assert!(archive.is_file(), "test archive was not created");
        archive
    }

    /// A fake release on disk: archive + `SHA256SUMS.txt` + a target binary with old content.
    struct Fake {
        dir: PathBuf,
        rel: Release,
        sums_url: String,
        sums_path: PathBuf,
        target: PathBuf,
        archive: PathBuf,
    }

    impl Fake {
        fn new(tag: &str, content: &[u8]) -> Fake {
            let dir = temp_root(tag);
            let asset_name = current_asset(util::os_name(), &util::native_arch()).expect("asset for this platform").to_string();
            let archive = make_archive(&dir, &asset_name, bin_name(), content);
            let sums_path = dir.join("SHA256SUMS.txt");
            let hash = sha256_file(&archive).unwrap();
            std::fs::write(&sums_path, format!("{hash}  {asset_name}\n")).unwrap();
            let rel = Release {
                tag: "v9.9.9".into(),
                url: "https://example.invalid/release".into(),
                published_at: String::new(),
                body: String::new(),
                assets: vec![Asset { name: asset_name, url: file_url(&archive) }],
            };
            let target = dir.join("bin").join(bin_name());
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(&target, b"old binary").unwrap();
            let sums_url = file_url(&sums_path);
            Fake { dir, rel, sums_url, sums_path, target, archive }
        }

        fn files_next_to_target(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(self.target.parent().unwrap())
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            names.sort();
            names
        }

        fn assert_untouched(&self) {
            assert_eq!(std::fs::read(&self.target).unwrap(), b"old binary", "the installed binary must stay untouched");
            let expected = self.target.file_name().unwrap().to_string_lossy().to_string();
            assert_eq!(self.files_next_to_target(), vec![expected], "no staging files may be left next to the target");
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn pipeline_downloads_verifies_extracts_and_swaps() {
        let fake = Fake::new("ok", b"new binary v9.9.9");
        let calls = AtomicUsize::new(0);
        let archive_bytes = std::fs::read(&fake.archive).unwrap();
        let verify = |p: &Path| {
            calls.fetch_add(1, Ordering::SeqCst);
            assert_eq!(std::fs::read(p).unwrap(), archive_bytes, "attestation must check the downloaded archive");
            Attestation::Verified
        };
        let r = perform_with(&fake.rel, &fake.sums_url, &fake.target, &verify).expect("pipeline must succeed");
        assert_eq!(r.from, util::VERSION);
        assert_eq!(r.to, "9.9.9");
        assert_eq!(r.asset, fake.rel.assets[0].name);
        assert_eq!(r.sha256, sha256_file(&fake.archive).unwrap());
        assert!(r.checksum_verified);
        assert_eq!(r.attestation, Attestation::Verified);
        assert!(!r.apply_after_exit);
        assert_eq!(r.installed_to, fake.target.display().to_string());
        assert_eq!(std::fs::read(&fake.target).unwrap(), b"new binary v9.9.9");
        assert_eq!(calls.load(Ordering::SeqCst), 1, "attestation runs exactly once");
        let expected = bin_name().to_string();
        assert_eq!(fake.files_next_to_target(), vec![expected], "staging and backup files must be cleaned up");
    }

    #[test]
    fn skipped_attestation_is_reported_and_install_proceeds() {
        let fake = Fake::new("skip", b"new binary without gh");
        let verify = |_: &Path| Attestation::Skipped("GitHub CLI (gh) is not installed".into());
        let r = perform_with(&fake.rel, &fake.sums_url, &fake.target, &verify).expect("checksum-only install must succeed");
        assert_eq!(r.attestation, Attestation::Skipped("GitHub CLI (gh) is not installed".into()));
        assert!(r.checksum_verified);
        assert_eq!(std::fs::read(&fake.target).unwrap(), b"new binary without gh");
    }

    #[test]
    fn checksum_mismatch_aborts_before_attestation_and_keeps_the_binary() {
        let fake = Fake::new("badsum", b"tampered payload");
        let wrong = sha256_hex(b"something else entirely");
        std::fs::write(&fake.sums_path, format!("{wrong}  {}\n", fake.rel.assets[0].name)).unwrap();
        let calls = AtomicUsize::new(0);
        let verify = |_: &Path| {
            calls.fetch_add(1, Ordering::SeqCst);
            Attestation::Verified
        };
        let err = perform_with(&fake.rel, &fake.sums_url, &fake.target, &verify).expect_err("checksum mismatch must abort");
        assert!(err.contains("checksum mismatch"), "unexpected error: {err}");
        assert_eq!(calls.load(Ordering::SeqCst), 0, "attestation must not run after a checksum mismatch");
        fake.assert_untouched();
    }

    #[test]
    fn failed_attestation_aborts_and_keeps_the_binary() {
        let fake = Fake::new("badattest", b"payload with bad provenance");
        let verify = |_: &Path| Attestation::Failed("no attestation found for this artifact".into());
        let err = perform_with(&fake.rel, &fake.sums_url, &fake.target, &verify).expect_err("failed attestation must abort");
        assert!(err.contains("build provenance check failed"), "unexpected error: {err}");
        assert!(err.contains("no attestation found"), "reason must be preserved: {err}");
        fake.assert_untouched();
    }

    #[test]
    fn missing_checksum_entry_aborts() {
        let fake = Fake::new("nosums", b"payload");
        std::fs::write(&fake.sums_path, format!("{}  some-other-asset.zip\n", sha256_hex(b"x"))).unwrap();
        let verify = |_: &Path| Attestation::Verified;
        let err = perform_with(&fake.rel, &fake.sums_url, &fake.target, &verify).expect_err("missing checksum entry must abort");
        assert!(err.contains("has no entry for"), "unexpected error: {err}");
        fake.assert_untouched();
    }

    #[test]
    fn missing_asset_aborts_before_download() {
        let mut fake = Fake::new("noasset", b"payload");
        fake.rel.assets.clear();
        let verify = |_: &Path| Attestation::Verified;
        let err = perform_with(&fake.rel, &fake.sums_url, &fake.target, &verify).expect_err("missing asset must abort");
        assert!(err.contains("has no asset"), "unexpected error: {err}");
        fake.assert_untouched();
    }

    #[test]
    fn archive_without_binary_aborts_and_keeps_the_binary() {
        let dir = temp_root("nobin");
        let asset_name = current_asset(util::os_name(), &util::native_arch()).expect("asset for this platform").to_string();
        // valid checksum, valid attestation, but the archive contains only a readme
        let archive = make_archive(&dir, &asset_name, "readme.txt", b"just notes");
        let sums_path = dir.join("SHA256SUMS.txt");
        std::fs::write(&sums_path, format!("{}  {asset_name}\n", sha256_file(&archive).unwrap())).unwrap();
        let rel = Release {
            tag: "v9.9.9".into(),
            url: String::new(),
            published_at: String::new(),
            body: String::new(),
            assets: vec![Asset { name: asset_name, url: file_url(&archive) }],
        };
        let target = dir.join("bin").join(bin_name());
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, b"old binary").unwrap();
        let verify = |_: &Path| Attestation::Verified;
        let err = perform_with(&rel, &file_url(&sums_path), &target, &verify).expect_err("archive without the binary must abort");
        assert!(err.contains("does not contain the Broom binary"), "unexpected error: {err}");
        assert_eq!(std::fs::read(&target).unwrap(), b"old binary");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unsafe_tag_is_rejected_before_any_work() {
        let fake = Fake::new("badtag", b"payload");
        let mut rel = fake.rel.clone();
        rel.tag = "../../evil".into();
        let verify = |_: &Path| {
            panic!("verifier must not run for an invalid tag");
        };
        let err = perform_with(&rel, &fake.sums_url, &fake.target, &verify).expect_err("unsafe tag must be rejected");
        assert!(err.contains("refusing unexpected release tag"), "unexpected error: {err}");
        fake.assert_untouched();
    }
}
