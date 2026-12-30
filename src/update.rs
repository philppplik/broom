//! Update check and verified self-update.
//!
//! The check only runs when the user asks for it (`broom update`). Nothing runs in the background
//! and nothing is ever installed without `--yes`.
//!
//! Verification chain for a real update:
//!   1. Download the release asset and `SHA256SUMS.txt` from the tagged GitHub release.
//!   2. Compare the SHA-256 of the downloaded file with the published checksum. Mismatch = abort.
//!   3. If the GitHub CLI is installed and signed in, verify the build provenance attestation
//!      (`gh attestation verify`). A failed verification = abort.
//!   4. Unpack into a temp folder and swap the binary in place. The previous binary is kept as
//!      `<name>.old` until it can be removed (on Windows the running `.exe` is still locked).

use crate::util;

pub const REPO: &str = "philppplik/broom";
const API_LATEST: &str = "https://api.github.com/repos/philppplik/broom/releases/latest";
const SUMS_ASSET: &str = "SHA256SUMS.txt";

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

pub fn sha256_file(path: &std::path::Path) -> Result<String, String> {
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

fn download(url: &str, dest: &std::path::Path) -> Result<(), String> {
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
/// verified when `gh` is present and signed in; skipped when it is not; failed otherwise.
pub fn verify_attestation(path: &std::path::Path) -> Attestation {
    if !util::has_cmd("gh") {
        return Attestation::Skipped("GitHub CLI (gh) is not installed".into());
    }
    if util::run_status("gh", &["auth", "status"]).0 != 0 {
        return Attestation::Skipped("GitHub CLI is not signed in".into());
    }
    let (c, out) = util::run_status("gh", &["attestation", "verify", &path.to_string_lossy(), "--repo", REPO]);
    if c == 0 {
        Attestation::Verified
    } else {
        Attestation::Failed(out.trim().to_string())
    }
}

fn find_file(dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if e.file_name().to_string_lossy() == name {
                return Some(p);
            }
        }
    }
    None
}

fn extract(archive: &std::path::Path, dest: &std::path::Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        util::ps(&format!(
            "$ErrorActionPreference='Stop';Expand-Archive -LiteralPath {} -DestinationPath {} -Force",
            util::ps_quote(&archive.to_string_lossy()),
            util::ps_quote(&dest.to_string_lossy())
        ))
        .map(|_| ())
        .map_err(|e| format!("could not unpack {}: {e}", archive.display()))
    }
    #[cfg(not(windows))]
    {
        let (c, out) = util::run_status("tar", &["-xzf", &archive.to_string_lossy(), "-C", &dest.to_string_lossy()]);
        if c == 0 {
            Ok(())
        } else {
            Err(format!("could not unpack {}: {}", archive.display(), out.trim()))
        }
    }
}

/// Replace `target` with `new_bin`. The old file is kept as `<name>.old` until it is no longer
/// locked (Windows keeps the running executable open), and cleaned up on the next update.
pub fn swap_binary(new_bin: &std::path::Path, target: &std::path::Path) -> Result<(), String> {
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
    // On Windows this fails while the old binary is still running; the next update removes it.
    let _ = std::fs::remove_file(&old);
    Ok(())
}

/// Download, verify and install the release binary. Call only when the user asked for it.
pub fn perform(rel: &Release) -> Result<UpdateResult, String> {
    if !safe_tag(&rel.tag) {
        return Err(format!("refusing unexpected release tag: {}", rel.tag));
    }
    let asset_name =
        current_asset(util::os_name(), &util::native_arch()).ok_or("no prebuilt Broom binary is published for this platform")?;
    let asset = rel.assets.iter().find(|a| a.name == asset_name).ok_or_else(|| format!("release {} has no asset {asset_name}", rel.tag))?;
    let tmp = std::env::temp_dir().join(format!("broom-update-{}-{}", std::process::id(), util::now_stamp()));
    std::fs::create_dir_all(&tmp).map_err(|e| format!("could not create temp folder: {e}"))?;
    let res = (|| -> Result<UpdateResult, String> {
        let archive = tmp.join(&asset.name);
        let sums = tmp.join(SUMS_ASSET);
        download(&asset.url, &archive)?;
        download(&format!("https://github.com/{REPO}/releases/download/{}/{SUMS_ASSET}", rel.tag), &sums)?;
        let sums_text = std::fs::read_to_string(&sums).map_err(|e| format!("could not read {SUMS_ASSET}: {e}"))?;
        let expected = checksum_for(&sums_text, &asset.name).ok_or_else(|| format!("{SUMS_ASSET} has no entry for {}", asset.name))?;
        let actual = sha256_file(&archive)?;
        if actual != expected {
            return Err(format!("checksum mismatch for {} (expected {expected}, got {actual}) - update aborted", asset.name));
        }
        let attestation = verify_attestation(&archive);
        if let Attestation::Failed(why) = &attestation {
            return Err(format!("build provenance check failed - update aborted: {why}"));
        }
        let extract_dir = tmp.join("extract");
        std::fs::create_dir_all(&extract_dir).map_err(|e| format!("could not create extract folder: {e}"))?;
        extract(&archive, &extract_dir)?;
        let new_bin = find_file(&extract_dir, if cfg!(windows) { "broom.exe" } else { "broom" })
            .ok_or("the downloaded archive does not contain the Broom binary")?;
        let target = std::env::current_exe().map_err(|e| format!("cannot locate the running Broom binary: {e}"))?;
        swap_binary(&new_bin, &target)?;
        Ok(UpdateResult {
            from: util::VERSION.to_string(),
            to: rel.tag.trim_start_matches(['v', 'V']).to_string(),
            asset: asset.name.clone(),
            sha256: actual,
            checksum_verified: true,
            attestation,
            installed_to: target.display().to_string(),
        })
    })();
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
}
