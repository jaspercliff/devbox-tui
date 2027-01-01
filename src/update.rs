//! Version reporting, release update checks and `x update`.
//!
//! Release assets are published by `.github/workflows/release.yml` on every
//! `v*` tag. The updater talks to the GitHub Releases API, downloads the raw
//! binary for the current OS/architecture, verifies it against
//! `checksums.txt` and atomically replaces the running executable.

use std::cmp::Ordering;
use std::fmt::{self, Write as _};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow, bail};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::action::Action;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASE_REPO: &str = "jaspercliff/xdeck";
const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/jaspercliff/xdeck/releases/latest";
const USER_AGENT: &str = concat!("xdeck/", env!("CARGO_PKG_VERSION"));
const CHECKSUM_SIGNATURE_NAME: &str = "checksums.txt.sig";
const ALLOW_UNSIGNED_ENV: &str = "XDECK_ALLOW_UNSIGNED";
const RELEASE_SIGNING_NAMESPACE: &[u8] = b"xdeck-release";
const SSHSIG_MAGIC: &[u8] = b"SSHSIG";
const SSHSIG_VERSION: u32 = 1;
const SSH_ED25519_ALG: &[u8] = b"ssh-ed25519";
/// Raw Ed25519 public key corresponding to `packaging/xdeck-signing.pub`.
const RELEASE_PUBLIC_KEY_HEX: &str =
    "fa50d07a3aed94d9f7d9fe46dd51969cc1477f4465f1c016df738350673a9ef2";

/// A simple `major.minor.patch` semantic version. Leading `v` and pre-release
/// / build suffixes are accepted when parsing and ignored for ordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        let raw = raw
            .strip_prefix('v')
            .or_else(|| raw.strip_prefix('V'))
            .unwrap_or(raw);
        let core = raw.split(['-', '+']).next()?;
        let mut parts = core.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().unwrap_or("0").parse().ok()?;
        let patch = parts.next().unwrap_or("0").parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub html_url: Option<String>,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

impl Release {
    pub fn version(&self) -> Option<Version> {
        Version::parse(&self.tag_name)
    }

    pub fn asset(&self, name: &str) -> Option<&ReleaseAsset> {
        self.assets.iter().find(|asset| asset.name == name)
    }
}

/// Target triple of the running binary, matching the release asset names.
pub fn current_target() -> Option<&'static str> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        return Some("aarch64-apple-darwin");
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        return Some("x86_64-apple-darwin");
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
    {
        return Some("x86_64-unknown-linux-gnu");
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
    {
        return Some("aarch64-unknown-linux-gnu");
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "musl"))]
    {
        return Some("x86_64-unknown-linux-musl");
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "musl"))]
    {
        return Some("aarch64-unknown-linux-musl");
    }
    #[allow(unreachable_code)]
    None
}

pub fn current_asset_name() -> Result<String> {
    let target = current_target().ok_or_else(|| {
        anyhow!(
            "no prebuilt binary for {}-{} ({})",
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::env::consts::ARCH
        )
    })?;
    Ok(format!("xdeck-{target}"))
}

pub fn is_newer_than_current(tag: &str) -> bool {
    match (Version::parse(tag), Version::parse(CURRENT_VERSION)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

fn api_client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .build()
        .context("failed to build HTTP client")
}

/// Fetch the latest published GitHub release.
pub async fn fetch_latest() -> Result<Release> {
    let response = api_client()?
        .get(LATEST_RELEASE_URL)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await
        .context("failed to query GitHub releases")?;
    if !response.status().is_success() {
        bail!(
            "GitHub releases API returned {} for {}",
            response.status(),
            RELEASE_REPO
        );
    }
    response
        .json::<Release>()
        .await
        .context("failed to parse GitHub release response")
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct UpdateCache {
    #[serde(default)]
    checked_at: u64,
    #[serde(default)]
    latest_tag: Option<String>,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn cache_path() -> Option<PathBuf> {
    crate::storage::state_dir().map(|dir| dir.join("update_check.json"))
}

fn load_cache() -> Option<UpdateCache> {
    let text = std::fs::read_to_string(cache_path()?).ok()?;
    serde_json::from_str(&text).ok()
}

fn save_cache(cache: &UpdateCache) {
    if let Some(path) = cache_path()
        && let Ok(bytes) = serde_json::to_vec_pretty(cache)
    {
        let _ = crate::storage::write_atomic(&path, &bytes);
    }
}

/// Check for a new version, using the on-disk cache for `interval_hours`.
/// Returns the newer tag when an update is available. Network failures are
/// treated as "no update" so startup is never blocked or noisy.
async fn startup_check(interval_hours: u64) -> Option<String> {
    let now = unix_now();
    let interval_secs = interval_hours.saturating_mul(3600);
    if let Some(cache) = load_cache()
        && now.saturating_sub(cache.checked_at) < interval_secs
        && let Some(tag) = cache.latest_tag
    {
        return is_newer_than_current(&tag).then_some(tag);
    }

    let release = fetch_latest().await.ok()?;
    let tag = release.tag_name.clone();
    save_cache(&UpdateCache {
        checked_at: now,
        latest_tag: Some(tag.clone()),
    });
    is_newer_than_current(&tag).then_some(tag)
}

/// Spawn the non-blocking startup update check. Requires an active Tokio
/// runtime; the result is delivered as a regular notification toast.
pub fn spawn_startup_check(tx: mpsc::UnboundedSender<Action>) {
    let config = crate::config::get();
    if !config.check_updates {
        return;
    }
    let interval_hours = config.update_check_interval_hours;
    tokio::spawn(async move {
        if let Some(tag) = startup_check(interval_hours).await {
            let _ = tx.send(Action::Notify {
                message: format!("New version {tag} available · run: x update"),
                is_error: false,
            });
        }
    });
}

/// `x update [--check] [--force]` implementation.
pub async fn run_self_update(check_only: bool, force: bool) -> Result<()> {
    let release = fetch_latest().await?;
    let latest = release
        .version()
        .ok_or_else(|| anyhow!("invalid release tag: {}", release.tag_name))?;
    let current = Version::parse(CURRENT_VERSION)
        .ok_or_else(|| anyhow!("invalid package version: {CURRENT_VERSION}"))?;
    let newer = latest > current;

    if check_only {
        if newer {
            let url = release
                .html_url
                .as_deref()
                .unwrap_or("https://github.com/jaspercliff/xdeck/releases/latest");
            println!(
                "Update available: xdeck {CURRENT_VERSION} -> {} ({url})",
                release.tag_name
            );
        } else {
            println!("xdeck {CURRENT_VERSION} is up to date.");
        }
        return Ok(());
    }

    if !newer && !force {
        println!(
            "xdeck {CURRENT_VERSION} is already up to date (latest: {}).",
            release.tag_name
        );
        return Ok(());
    }

    let asset_name = current_asset_name()?;
    let asset = release.asset(&asset_name).ok_or_else(|| {
        anyhow!(
            "release {} does not contain {asset_name} for this platform",
            release.tag_name
        )
    })?;
    let checksums_asset = release
        .asset("checksums.txt")
        .ok_or_else(|| anyhow!("release {} has no checksums.txt", release.tag_name))?;

    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(300))
        .build()
        .context("failed to build HTTP client")?;

    eprintln!("Downloading {} ...", asset.name);
    let bytes = download(&client, &asset.browser_download_url).await?;
    let checksums =
        String::from_utf8(download(&client, &checksums_asset.browser_download_url).await?)
            .context("checksums.txt is not valid UTF-8")?;
    let signature = match release.asset(CHECKSUM_SIGNATURE_NAME) {
        Some(sig_asset) => Some(download(&client, &sig_asset.browser_download_url).await?),
        None => None,
    };
    let allow_unsigned = env_truthy(ALLOW_UNSIGNED_ENV);
    verify_checksum_signature(&checksums, signature.as_deref(), allow_unsigned)?;
    let expected = parse_checksum(&checksums, &asset.name)
        .ok_or_else(|| anyhow!("checksums.txt has no entry for {}", asset.name))?;
    let actual = sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(&expected) {
        bail!(
            "checksum mismatch for {} (expected {expected}, got {actual})",
            asset.name
        );
    }

    replace_current_exe(&bytes)?;
    println!("Updated xdeck {CURRENT_VERSION} -> {}", release.tag_name);
    println!("Installed to {}", std::env::current_exe()?.display());
    Ok(())
}

async fn download(client: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    let response = client
        .get(url)
        .send()
        .await
        .with_context(|| format!("failed to download {url}"))?;
    if !response.status().is_success() {
        bail!("download {url} failed: HTTP {}", response.status());
    }
    Ok(response.bytes().await?.to_vec())
}

/// Find the SHA-256 hex digest for `name` in a `sha256sum`-style file.
pub fn parse_checksum(contents: &str, name: &str) -> Option<String> {
    for line in contents.lines() {
        let mut fields = line.split_whitespace();
        let Some(hash) = fields.next() else {
            continue;
        };
        let Some(file) = fields.next() else {
            continue;
        };
        if file.trim_start_matches('*') == name {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn env_truthy(name: &str) -> bool {
    std::env::var(name)
        .map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes"
            )
        })
        .unwrap_or(false)
}

fn hex_bytes(hex: &str) -> Result<Vec<u8>> {
    let hex = hex.trim();
    if !hex.len().is_multiple_of(2) {
        bail!("invalid hex string length");
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    for pair in hex.as_bytes().chunks_exact(2) {
        let text = std::str::from_utf8(pair).context("hex is not ASCII")?;
        out.push(u8::from_str_radix(text, 16).context("invalid hex digit")?);
    }
    Ok(out)
}

fn decode_signature(signature: &[u8]) -> Result<Vec<u8>> {
    let text = std::str::from_utf8(signature).context("signature is not valid UTF-8")?;
    if text.contains("-----BEGIN SSH SIGNATURE-----") {
        let encoded: String = text
            .lines()
            .filter(|line| !line.starts_with("-----"))
            .collect::<Vec<_>>()
            .join("");
        return base64::prelude::BASE64_STANDARD
            .decode(encoded.trim())
            .context("invalid SSH signature armor");
    }
    base64::prelude::BASE64_STANDARD
        .decode(text.trim())
        .context("signature is not a valid SSH signature")
}

fn read_u32(data: &[u8], pos: &mut usize) -> Result<u32> {
    let end = pos.checked_add(4).context("signature is truncated")?;
    let bytes: [u8; 4] = data
        .get(*pos..end)
        .context("signature is truncated")?
        .try_into()
        .context("signature is truncated")?;
    *pos = end;
    Ok(u32::from_be_bytes(bytes))
}

fn read_string<'a>(data: &'a [u8], pos: &mut usize) -> Result<&'a [u8]> {
    let len = read_u32(data, pos)? as usize;
    let end = pos.checked_add(len).context("signature is truncated")?;
    let value = data.get(*pos..end).context("signature is truncated")?;
    *pos = end;
    Ok(value)
}

fn push_string(out: &mut Vec<u8>, bytes: &[u8]) -> Result<()> {
    let len = u32::try_from(bytes.len()).context("SSHSIG field too large")?;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(bytes);
    Ok(())
}

fn sshsig_signed_data(
    namespace: &[u8],
    reserved: &[u8],
    hash_algorithm: &[u8],
    message: &[u8],
) -> Result<Vec<u8>> {
    let digest = match hash_algorithm {
        b"sha512" => ring::digest::digest(&ring::digest::SHA512, message),
        b"sha256" => ring::digest::digest(&ring::digest::SHA256, message),
        other => bail!(
            "unsupported SSHSIG hash algorithm: {}",
            String::from_utf8_lossy(other)
        ),
    };
    let mut out = Vec::with_capacity(96 + digest.as_ref().len());
    out.extend_from_slice(SSHSIG_MAGIC);
    push_string(&mut out, namespace)?;
    push_string(&mut out, reserved)?;
    push_string(&mut out, hash_algorithm)?;
    push_string(&mut out, digest.as_ref())?;
    Ok(out)
}

fn verify_sshsig_signature(signature: &[u8], message: &[u8]) -> Result<()> {
    let expected_key = hex_bytes(RELEASE_PUBLIC_KEY_HEX)?;
    let mut pos = 0;
    if signature.get(..SSHSIG_MAGIC.len()) != Some(SSHSIG_MAGIC) {
        bail!("signature is not an SSHSIG document");
    }
    pos += SSHSIG_MAGIC.len();
    let version = read_u32(signature, &mut pos)?;
    if version != SSHSIG_VERSION {
        bail!("unsupported SSHSIG version {version}");
    }
    let public_key_blob = read_string(signature, &mut pos)?;
    let namespace = read_string(signature, &mut pos)?;
    let reserved = read_string(signature, &mut pos)?;
    let hash_algorithm = read_string(signature, &mut pos)?;
    let signature_blob = read_string(signature, &mut pos)?;
    if pos != signature.len() {
        bail!("signature has trailing bytes");
    }
    if namespace != RELEASE_SIGNING_NAMESPACE {
        bail!("unexpected signature namespace");
    }

    let mut key_pos = 0;
    let key_alg = read_string(public_key_blob, &mut key_pos)?;
    let key_bytes = read_string(public_key_blob, &mut key_pos)?;
    if key_alg != SSH_ED25519_ALG {
        bail!("unexpected signature key algorithm");
    }
    if key_pos != public_key_blob.len() || key_bytes != expected_key.as_slice() {
        bail!("signature was made with an unexpected key");
    }

    let mut sig_pos = 0;
    let sig_alg = read_string(signature_blob, &mut sig_pos)?;
    let sig_bytes = read_string(signature_blob, &mut sig_pos)?;
    if sig_alg != SSH_ED25519_ALG {
        bail!("unexpected signature algorithm");
    }
    if sig_pos != signature_blob.len() || sig_bytes.len() != 64 {
        bail!("invalid Ed25519 signature length");
    }

    let signed = sshsig_signed_data(namespace, reserved, hash_algorithm, message)?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &expected_key)
        .verify(&signed, sig_bytes)
        .map_err(|_| anyhow!("checksums.txt signature verification failed"))
}

/// Verify the Ed25519 SSHSIG signature over `checksums.txt` so a compromised
/// release account cannot swap both the binary and its checksum. Unsigned
/// releases are refused unless the user explicitly opts out.
pub fn verify_checksum_signature(
    checksums: &str,
    signature: Option<&[u8]>,
    allow_unsigned: bool,
) -> Result<()> {
    let Some(signature) = signature else {
        if allow_unsigned {
            eprintln!("warning: {ALLOW_UNSIGNED_ENV} is set; installing an unsigned release");
            return Ok(());
        }
        bail!(
            "release is missing {CHECKSUM_SIGNATURE_NAME}; refusing to install an unsigned update (set {ALLOW_UNSIGNED_ENV}=1 to override)"
        );
    };
    let raw = decode_signature(signature)?;
    verify_sshsig_signature(&raw, checksums.as_bytes())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, bytes);
    let mut out = String::with_capacity(64);
    for byte in digest.as_ref() {
        // Writing to a String cannot fail.
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn replace_current_exe(bytes: &[u8]) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let exe = std::env::current_exe().context("cannot locate the current executable")?;
        // Resolve `x -> xdeck` symlinks so we replace the real binary.
        let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
        let tmp = exe.with_file_name(format!(".xdeck-update-{}", std::process::id()));

        let result = (|| -> Result<()> {
            use std::io::Write as _;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)
                .with_context(|| format!("cannot write {}", tmp.display()))?;
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
            std::fs::rename(&tmp, &exe).with_context(|| format!("cannot replace {}", exe.display()))
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        result.with_context(|| {
            format!(
                "failed to update {}; check permissions or upgrade with your package manager (apt/dnf/brew)",
                exe.display()
            )
        })
    }
    #[cfg(not(unix))]
    {
        let _ = bytes;
        bail!("update is only supported on macOS and Linux")
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Release, Version, current_target, is_newer_than_current, parse_checksum, sha256_hex,
        verify_checksum_signature,
    };
    const TEST_CHECKSUMS: &str = "xdeck-test-checksums\n";
    const TEST_SIGNATURE: &str = r#"-----BEGIN SSH SIGNATURE-----
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAg+lDQejrtlNn32f5G3VGWnMFHf0
Rl8cAW33ODUGc6nvIAAAANeGRlY2stcmVsZWFzZQAAAAAAAAAGc2hhNTEyAAAAUwAAAAtz
c2gtZWQyNTUxOQAAAEAmqvvHlZLW7nYMKZxNXxwNIY8jeYYACGamIoVTaMkR6Rk7aGUlzI
sbHEUbMuHW92BkFSPsncAHY6oA1zR2OhUG
-----END SSH SIGNATURE-----
"#;

    #[test]
    fn test_version_parse_and_order() {
        assert_eq!(
            Version::parse("v1.2.3"),
            Some(Version {
                major: 1,
                minor: 2,
                patch: 3
            })
        );
        assert_eq!(
            Version::parse("0.2.0-rc.1"),
            Some(Version {
                major: 0,
                minor: 2,
                patch: 0
            })
        );
        assert!(Version::parse("not-a-version").is_none());
        assert!(Version::parse("1.2.3.4").is_none());
        assert!(Version::parse("v0.2.0") > Version::parse("0.1.9"));
        assert!(!is_newer_than_current(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn test_parse_checksum() {
        let sums = "aa11  xdeck-x86_64-unknown-linux-gnu\n\
                    BB22 *xdeck-aarch64-apple-darwin\n";
        assert_eq!(
            parse_checksum(sums, "xdeck-x86_64-unknown-linux-gnu").as_deref(),
            Some("aa11")
        );
        assert_eq!(
            parse_checksum(sums, "xdeck-aarch64-apple-darwin").as_deref(),
            Some("bb22")
        );
        assert!(parse_checksum(sums, "missing").is_none());
    }

    #[test]
    fn test_verify_checksum_signature() {
        assert!(
            verify_checksum_signature(TEST_CHECKSUMS, Some(TEST_SIGNATURE.as_bytes()), false)
                .is_ok()
        );
        // Raw base64 without armor is accepted as well.
        let unarmored: String = TEST_SIGNATURE
            .lines()
            .filter(|line| !line.starts_with("-----"))
            .collect();
        assert!(
            verify_checksum_signature(TEST_CHECKSUMS, Some(unarmored.as_bytes()), false).is_ok()
        );
        assert!(
            verify_checksum_signature("tampered\n", Some(TEST_SIGNATURE.as_bytes()), false)
                .is_err()
        );
        assert!(verify_checksum_signature(TEST_CHECKSUMS, None, false).is_err());
        assert!(verify_checksum_signature(TEST_CHECKSUMS, None, true).is_ok());
    }

    #[test]
    fn test_sha256() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn test_release_asset_lookup() {
        let release: Release = serde_json::from_str(
            r#"{
                "tag_name": "v0.2.0",
                "html_url": "https://example.test/release",
                "assets": [
                    {"name": "checksums.txt", "browser_download_url": "https://example.test/sums"}
                ]
            }"#,
        )
        .unwrap();
        assert_eq!(release.version(), Version::parse("0.2.0"));
        assert!(release.asset("checksums.txt").is_some());
        assert!(release.asset("missing").is_none());
    }

    #[test]
    fn test_current_target_on_supported_platforms() {
        if cfg!(any(target_os = "macos", target_os = "linux")) {
            assert!(current_target().is_some());
        }
    }
}
