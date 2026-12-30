use std::{
    cmp::Ordering,
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use tempfile::NamedTempFile;
use zip::ZipArchive;

use crate::config::Config;

/// Updates come from ProjectVice's own releases only.
pub const REPO: &str = "v7b3n8q1/projectvice";
/// The neural rendering library is vodka-rdna's.
const NR_REPO: &str = "VGLALALA/vodka-rdna";

/// Where releases are published: GitHub.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    GitHub,
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Source::GitHub => "GitHub",
        }
    }

    fn latest_page(self) -> String {
        match self {
            Source::GitHub => format!("https://github.com/{REPO}/releases"),
        }
    }
}

/// The program's archive in the release of `version` (its source is `ProjectVice-<version>-source.zip`).
fn asset_name(version: &str) -> String {
    format!("ProjectVice-{version}.zip")
}

/// The folder every file of that archive lies in.
const ARCHIVE_FOLDER: &str = "ProjectVice";
/// What the last update replaced, beside the programs: [`undo_and_restart`] puts it back.
const BACKUP: &str = "update-backup";
const BACKUP_LIST: &str = "backup.json";
const LAUNCHER: &str = "ProjectVice-Launcher.exe";
const CORE: &str = "ProjectVice.exe";
/// Libraries this launcher may itself have loaded: moved aside where they cannot be written over.
const LOADED: [&str; 4] = ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll", "SDL3.dll"];

/// The neural rendering library (`nr/vodka_nr.dll`), installed from System.
pub const NR_ASSET_NAME: &str = "vodka-nr-win64.zip";
const CHECKSUMS_NAME: &str = "SHA256SUMS.txt";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const MAX_RELEASE_ZIP: u64 = 256 * 1024 * 1024;
const MAX_RELEASE_MEMBER: u64 = 128 * 1024 * 1024;
const CLEAR_SHADER_CACHE_ON_UPDATE: &str = "LARP_CLEAR_SHADER_CACHE_ON_UPDATE";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_name: String,
    pub release_url: String,
    pub notes: String,
    pub asset_url: Option<String>,
    pub asset_size: Option<u64>,
    /// The archive's SHA-256 as GitHub took it when it was uploaded.
    #[serde(skip)]
    sha256: Option<String>,
    #[serde(skip)]
    checksums_url: Option<String>,
    /// A test release: offered only to those who run one.
    pub prerelease: bool,
    /// Which release host this came from ("GitHub").
    pub source: String,
    #[serde(skip)]
    nr_url: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub stage: String,
    pub message: String,
    pub bytes: u64,
    pub total: Option<u64>,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    /// `sha256:<hex>`.
    #[serde(default)]
    digest: Option<String>,
}

fn sha256_of(digest: Option<&str>) -> Option<String> {
    let hash = digest?.trim().strip_prefix("sha256:")?;
    (hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hash.to_ascii_lowercase())
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: String,
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => cmp_pre(&self.pre, &other.pre),
            })
    }
}

/// Pre-release parts compared as SemVer does: piece by piece, numbers as
/// numbers (rdna.10 after rdna.9), a number before a word, fewer pieces first.
fn cmp_pre(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.split('.'), b.split('.'));
    loop {
        match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(m), Ok(n)) => m.cmp(&n),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    _ => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn parse_semver(raw: &str) -> Option<SemVer> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let (core, pre) = match stripped.split_once('-') {
        Some((c, p)) => (c, p.to_owned()),
        None => (stripped, String::new()),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
        pre,
    })
}

pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

fn parse_checksum(contents: &str, filename: &str) -> Option<String> {
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next().unwrap_or("").trim_start_matches('*');
        if hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && (name.eq_ignore_ascii_case(filename)
                || Path::new(name)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case(filename)))
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn allowed_update_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("");
    matches!(
        host,
        "api.github.com"
            | "github.com"
            | "objects.githubusercontent.com"
            | "release-assets.githubusercontent.com"
            | "uploads.github.com"
    )
}

fn http_client(timeout: Duration) -> Result<Client> {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(timeout)
        .user_agent(format!("ProjectVice-Launcher/{CURRENT_VERSION}"))
        .build()
        .context("Creating HTTP client for updater")
}

/// Remove any `.old` / `.new` launcher artifact left behind by a previous self-update.
pub fn cleanup_old_launcher() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let old = append_suffix(&exe, ".old");
    if old.is_file() {
        let _ = fs::remove_file(&old);
    }
    let staged = append_suffix(&exe, ".new");
    if staged.is_file() {
        let _ = fs::remove_file(&staged);
    }
    for name in LOADED {
        let _ = fs::remove_file(append_suffix(&exe.with_file_name(name), ".old"));
    }
}

fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

/// The newest ProjectVice release on GitHub.
pub fn check() -> Result<UpdateInfo> {
    fetch_releases(REPO, "?per_page=30")
        .and_then(|releases| newest(releases, CURRENT_VERSION))
        .map_err(|github| anyhow!("Could not check for updates. GitHub: {github:#}"))
}

/// The newest release that can be installed. Test releases are for those who run one.
fn newest(releases: Vec<GitHubRelease>, current: &str) -> Result<UpdateInfo> {
    let testing = parse_semver(current).is_some_and(|v| !v.pre.is_empty());
    releases
        .into_iter()
        .filter(|release| !release.draft)
        .map(|release| release_info(release, current))
        .filter(|info| info.sha256.is_some() && (testing || !info.prerelease))
        .filter_map(|info| parse_semver(&info.latest_version).map(|v| (v, info)))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, info)| info)
        .context("there is no release to install yet")
}

fn fetch_json(source: Source, url: &str) -> Result<String> {
    let client = http_client(Duration::from_secs(20))?;
    let request = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28");
    let name = source.name();
    let response = request
        .send()
        .with_context(|| format!("Checking {name} for ProjectVice updates"))?;
    ensure!(
        response.status().is_success(),
        "{name} returned HTTP {}",
        response.status()
    );
    response
        .text()
        .with_context(|| format!("Reading the {name} release response"))
}

fn fetch_releases(repo: &str, query: &str) -> Result<Vec<GitHubRelease>> {
    let body = fetch_json(
        Source::GitHub,
        &format!("https://api.github.com/repos/{repo}/releases{query}"),
    )?;
    serde_json::from_str::<Vec<GitHubRelease>>(&body).context("Parsing the GitHub release list")
}

fn release_info(release: GitHubRelease, current: &str) -> UpdateInfo {
    let source = Source::GitHub;
    let latest_version = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_owned();
    let find = |name: &str| {
        release
            .assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(name))
    };
    let asset = find(&asset_name(&latest_version));
    let checksums = find(CHECKSUMS_NAME);
    let nr = find(NR_ASSET_NAME).map(|a| a.browser_download_url.clone());
    let sha256 = asset.and_then(|a| sha256_of(a.digest.as_deref()));
    let update_available = is_newer(current, &latest_version) && sha256.is_some();
    let prerelease = release.prerelease || parse_semver(&latest_version).is_some_and(|v| !v.pre.is_empty());
    UpdateInfo {
        current_version: current.to_owned(),
        latest_version,
        update_available,
        release_name: if release.name.trim().is_empty() {
            release.tag_name.clone()
        } else {
            release.name.clone()
        },
        release_url: if release.html_url.is_empty() {
            source.latest_page()
        } else {
            release.html_url.clone()
        },
        notes: release.body.clone(),
        asset_url: asset.map(|a| a.browser_download_url.clone()),
        asset_size: asset.map(|a| a.size),
        sha256,
        checksums_url: checksums.map(|a| a.browser_download_url.clone()),
        prerelease,
        source: source.name().to_owned(),
        nr_url: nr,
    }
}

/// Where this launcher's neural rendering package is: the archive and the
/// checksums of the release of this version, else of the newest release
/// that has one. (tag, archive URL, checksums URL)
pub(crate) fn nr_package() -> Result<(String, String, String)> {
    let releases = fetch_releases(NR_REPO, "?per_page=20")?;
    let infos: Vec<UpdateInfo> = releases
        .into_iter()
        .map(|release| release_info(release, CURRENT_VERSION))
        .filter(|info| info.nr_url.is_some() && info.checksums_url.is_some())
        .collect();
    let info = infos
        .iter()
        .find(|info| info.latest_version == CURRENT_VERSION)
        .or_else(|| infos.first())
        .with_context(|| format!("No vodka-rdna release has {NR_ASSET_NAME} yet"))?;
    let url = info.nr_url.clone().unwrap_or_default();
    let sums = info.checksums_url.clone().unwrap_or_default();
    ensure!(
        allowed_update_url(&url) && allowed_update_url(&sums),
        "Refusing a download from an unknown host"
    );
    Ok((format!("v{}", info.latest_version), url, sums))
}

/// Older releases that can be installed again, newest first: the rollback list under Settings → Launcher.
pub fn previous_releases() -> Result<Vec<UpdateInfo>> {
    let releases = fetch_releases(REPO, "?per_page=50")?;
    let mut list: Vec<UpdateInfo> = releases
        .into_iter()
        .filter(|release| !release.draft)
        .map(|release| release_info(release, CURRENT_VERSION))
        .filter(|info| {
            info.sha256.is_some()
                && is_newer(&info.latest_version, CURRENT_VERSION)
        })
        .collect();
    list.sort_by(|a, b| {
        match (
            parse_semver(&a.latest_version),
            parse_semver(&b.latest_version),
        ) {
            (Some(a), Some(b)) => b.cmp(&a),
            _ => Ordering::Equal,
        }
    });
    list.dedup_by(|a, b| a.latest_version == b.latest_version);
    Ok(list)
}

/// One release by its tag, for a rollback: it must be older than this launcher.
fn release_by_tag(tag: &str) -> Result<UpdateInfo> {
    ensure!(
        !tag.is_empty()
            && tag
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_')),
        "Invalid release tag"
    );
    let body = fetch_json(
        Source::GitHub,
        &format!("https://api.github.com/repos/{REPO}/releases/tags/{tag}"),
    )?;
    let release: GitHubRelease =
        serde_json::from_str(&body).context("Parsing the GitHub release")?;
    let info = release_info(release, CURRENT_VERSION);
    ensure!(
        is_newer(&info.latest_version, CURRENT_VERSION),
        "Choose a release older than v{CURRENT_VERSION}"
    );
    ensure!(info.sha256.is_some(), "{tag} has no program to install");
    Ok(info)
}

/// Read the release stamp (`VODKA-BUILD-ID:<id>;`) without executing the program.
pub(crate) fn installed_build_id(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_RELEASE_MEMBER {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_RELEASE_MEMBER + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 != meta.len() {
        return None;
    }
    let stamp = build_stamp(&bytes).ok()?;
    Some(
        std::str::from_utf8(stamp)
            .ok()?
            .trim_end_matches(';')
            .to_owned(),
    )
}

fn build_stamp(exe: &[u8]) -> Result<&[u8]> {
    ensure!(exe.starts_with(b"MZ"), "Not a ProjectVice executable");
    let mut stamp = None;
    for (offset, _) in exe.iter().enumerate().filter(|(_, b)| **b == b'V') {
        let Some(id) = exe[offset..]
            .strip_prefix(b"VODKA-BUILD-ID:")
            .and_then(|tail| tail.get(..28))
        else {
            continue;
        };
        if id[..12].iter().all(u8::is_ascii_hexdigit)
            && id[12] == b'-'
            && id[13..27].iter().all(u8::is_ascii_digit)
            && id[27] == b';'
        {
            ensure!(
                stamp.is_none_or(|prev| prev == id),
                "Conflicting ProjectVice build IDs"
            );
            stamp = Some(id);
        }
    }
    stamp.context("Missing ProjectVice build ID")
}

// Claim either shutdown or the file transaction under one lock. A separate
// "busy" flag checked only by CloseRequested would race a finishing download.
#[derive(Default)]
struct CloseGate(std::sync::Mutex<bool>);

impl CloseGate {
    fn busy(&self) -> bool {
        matches!(self.0.try_lock(), Err(std::sync::TryLockError::WouldBlock))
    }

    fn begin_close(&self) -> bool {
        match self.0.try_lock() {
            Ok(mut closing) => {
                *closing = true;
                true
            }
            Err(std::sync::TryLockError::WouldBlock) => false,
            Err(std::sync::TryLockError::Poisoned(_)) => true,
        }
    }

    fn begin_install(&self) -> Result<std::sync::MutexGuard<'_, bool>> {
        let closing = self
            .0
            .try_lock()
            .map_err(|_| anyhow!("Another update is in progress"))?;
        ensure!(!*closing, "ProjectVice is closing");
        Ok(closing)
    }
}

static CLOSE_GATE: CloseGate = CloseGate(std::sync::Mutex::new(false));

pub(crate) fn begin_file_transaction() -> Result<std::sync::MutexGuard<'static, bool>> {
    CLOSE_GATE.begin_install()
}

pub fn busy() -> bool {
    CLOSE_GATE.busy()
}

pub fn begin_close() -> bool {
    CLOSE_GATE.begin_close()
}

/// Who is told how far an update is: the launcher's page.
trait Told {
    fn tell(&self, progress: UpdateProgress);
}

impl Told for AppHandle {
    fn tell(&self, progress: UpdateProgress) {
        let _ = self.emit("update-progress", progress);
    }
}

fn emit_progress(
    app: &impl Told,
    stage: &str,
    message: impl Into<String>,
    bytes: u64,
    total: Option<u64>,
) {
    app.tell(UpdateProgress {
        stage: stage.to_owned(),
        message: message.into(),
        bytes,
        total,
    });
}

/// The archive of `info`, its SHA-256 the one GitHub names for it.
fn download_verified(
    app: &impl Told,
    client: &Client,
    info: &UpdateInfo,
    dir: &Path,
) -> Result<NamedTempFile> {
    let asset_name = asset_name(&info.latest_version);
    let asset_url = info
        .asset_url
        .as_deref()
        .with_context(|| format!("Release is missing {asset_name}"))?;
    let expected_hash = info
        .sha256
        .as_deref()
        .context("GitHub names no SHA-256 for the release — cannot verify update integrity")?;
    let asset_size = info.asset_size;
    ensure!(
        allowed_update_url(asset_url),
        "Refusing download from an unknown host"
    );

    emit_progress(
        app,
        "downloading",
        format!("Downloading ProjectVice v{}…", info.latest_version),
        0,
        asset_size,
    );
    let mut response = client
        .get(asset_url)
        .send()
        .with_context(|| format!("Downloading {asset_name}"))?;
    ensure!(
        response.status().is_success(),
        "Update download returned HTTP {}",
        response.status()
    );
    let total = response.content_length().or(asset_size);
    if let Some(len) = total {
        ensure!(len <= MAX_RELEASE_ZIP, "Update archive exceeds size limit");
    }

    let mut temp = NamedTempFile::new_in(dir)
        .or_else(|_| NamedTempFile::new())
        .context("Creating temporary download file")?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let mut last_emit = Instant::now();
    loop {
        let n = response
            .read(&mut buffer)
            .context("Reading update archive")?;
        if n == 0 {
            break;
        }
        downloaded += n as u64;
        ensure!(
            downloaded <= MAX_RELEASE_ZIP,
            "Update archive exceeded size limit"
        );
        hasher.update(&buffer[..n]);
        temp.write_all(&buffer[..n])
            .context("Writing update archive")?;
        if last_emit.elapsed() >= Duration::from_millis(100) {
            emit_progress(
                app,
                "downloading",
                format!("Downloading ProjectVice v{}…", info.latest_version),
                downloaded,
                total,
            );
            last_emit = Instant::now();
        }
    }
    temp.flush().context("Flushing update archive")?;
    temp.as_file_mut().seek(SeekFrom::Start(0))?;

    emit_progress(
        app,
        "verifying",
        "Verifying SHA-256 checksum…",
        downloaded,
        total,
    );
    let actual_hash = format!("{:x}", hasher.finalize());
    ensure!(
        actual_hash.eq_ignore_ascii_case(expected_hash),
        "SHA-256 mismatch for {asset_name}: expected {expected_hash}, got {actual_hash}"
    );

    Ok(temp)
}

/// Relative path allowed to be extracted from a VODKA release archive.
/// Never touches `data/`, `cache/`, `players/`, `launcher-config.json`, or game files.
fn allowed_release_entry(raw: &str) -> Option<PathBuf> {
    let normalized = raw.replace('\\', "/");
    let trimmed = normalized.trim_start_matches("./");
    if trimmed.is_empty() || trimmed.ends_with('/') {
        return None;
    }

    let path = Path::new(trimmed);
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            _ => return None,
        }
    }
    // Everything lies in one folder of the archive.
    if let Ok(inner) = clean.strip_prefix(ARCHIVE_FOLDER)
        && !inner.as_os_str().is_empty()
    {
        clean = inner.to_owned();
    }
    let mut iter = clean.components();
    let first = iter.next()?.as_os_str().to_str()?;
    let second = iter.next();
    match (first, second) {
        (
            "ProjectVice.exe" | "vodka-znver5.exe" | "larp.exe" | "ProjectVice-Launcher.exe" | "LICENSE"
            | "README.md" | "README.zh-CN.md" | "README.txt" | "CHANGELOG.md" | "play.ps1"
            | "SDL3.dll" | "sdl3-license.txt" | "msvcp140.dll" | "vcruntime140.dll"
            | "vcruntime140_1.dll" | "shader-pack-manifest.json",
            None,
        ) => Some(clean),
        // (`fsr`: only what is not there, see [`plan`].)
        ("scripts" | "licenses" | "shader-replace" | "D3D12" | "fsr", Some(_)) => Some(clean),
        // The list of the game's pipelines: hashes and render state only,
        // never its shaders (`created-shaders.bin` is made locally).
        ("pipelines-list", Some(name))
            if iter.next().is_none()
                && matches!(
                    name.as_os_str().to_str(),
                    Some("created-pipelines.bin" | "quad-pipelines.txt")
                ) =>
        {
            Some(clean)
        }
        // The troubleshooting skill for a player's own AI.
        ("vodka-rdna-fix", Some(name))
            if iter.next().is_none()
                && matches!(
                    name.as_os_str().to_str(),
                    Some(
                        "SKILL.md"
                            | "switches.md"
                            | "collect.ps1"
                            | "switch.ps1"
                            | "HOW-TO-USE.md"
                            | "HOW-TO-USE.zh-CN.md"
                    )
                ) =>
        {
            Some(clean)
        }
        _ => None,
    }
}

fn clear_shader_cache_on_update(value: Option<&str>) -> bool {
    value.is_some_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

fn clear_shader_and_pipeline_cache(cache_dir: &Path) -> Result<()> {
    if cache_dir.as_os_str().is_empty() {
        return Ok(());
    }
    for subdir in ["shaders", "pipelines"] {
        let path = cache_dir.join(subdir);
        match fs::remove_dir_all(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(error).with_context(|| format!("Clearing {}", path.display()));
            }
        }
    }
    Ok(())
}

fn clear_shader_cache_best_effort(cache_dir: Option<&Path>) -> bool {
    let Some(cache_dir) = cache_dir else {
        return false;
    };
    match clear_shader_and_pipeline_cache(cache_dir) {
        Ok(()) => true,
        Err(error) => {
            eprintln!("Could not clear shader cache; continuing update: {error:#}");
            false
        }
    }
}

fn write_atomic_file(dest: &Path, bytes: &[u8]) -> Result<()> {
    let parent = dest
        .parent()
        .context("Missing destination parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("Creating folder {}", parent.display()))?;
    let mut temp = NamedTempFile::new_in(parent)
        .with_context(|| format!("Creating temp file in {}", parent.display()))?;
    temp.write_all(bytes)
        .with_context(|| format!("Writing {}", dest.display()))?;
    temp.flush()?;
    match temp.persist(dest) {
        Ok(_) => Ok(()),
        Err(err) => {
            // On Windows `persist` fails if destination is read-only or locked; try explicit replace.
            let file = err.file;
            if dest.exists() {
                // A library in use can be moved aside, not removed.
                let loaded = dest.file_name().and_then(|n| n.to_str()).is_some_and(|n| LOADED.contains(&n));
                let removed = fs::remove_file(dest).or_else(|e| {
                    if loaded { fs::rename(dest, append_suffix(dest, ".old")) } else { Err(e) }
                });
                removed.with_context(|| {
                    format!(
                        "Could not replace {} — close ProjectVice / the game before updating",
                        dest.display()
                    )
                })?;
            }
            file.persist(dest)
                .map(|_| ())
                .map_err(|e| anyhow!("Replacing {}: {}", dest.display(), e.error))
        }
    }
}

fn self_replace_executable(current_exe: &Path, new_bytes: &[u8]) -> Result<()> {
    let parent = current_exe
        .parent()
        .context("Current launcher path has no parent directory")?;
    let staged = append_suffix(current_exe, ".new");
    let backup = append_suffix(current_exe, ".old");

    {
        let mut f =
            File::create(&staged).with_context(|| format!("Staging {}", staged.display()))?;
        f.write_all(new_bytes)
            .with_context(|| format!("Writing {}", staged.display()))?;
        f.flush()?;
    }

    if backup.exists() {
        let _ = fs::remove_file(&backup);
    }

    // Windows allows renaming a running executable on the same volume.
    fs::rename(current_exe, &backup).with_context(|| {
        format!(
            "Backing up running launcher in {} before replacement",
            parent.display()
        )
    })?;

    if let Err(err) = fs::rename(&staged, current_exe) {
        let _ = fs::rename(&backup, current_exe);
        let _ = fs::remove_file(&staged);
        return Err(err).with_context(|| format!("Installing updated {}", current_exe.display()));
    }

    Ok(())
}

/// Fails, naming the program, when `path` exists, the update `touches` it, and it
/// cannot be opened for writing: on Windows a running program's file cannot be.
fn ensure_replaceable(path: &Path, touches: bool) -> Result<()> {
    if !touches || !path.is_file() {
        return Ok(());
    }
    fs::OpenOptions::new()
        .write(true)
        .open(path)
        .map(drop)
        .with_context(|| {
            format!(
                "{} is in use — close the game before updating (nothing was changed)",
                path.file_name().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned()
                )
            )
        })
}

/// What an archive changes in an installation.
struct Plan {
    /// Files to write, the game's programs first; one that is there with the same bytes is not among them.
    writes: Vec<(PathBuf, Vec<u8>)>,
    /// Files an earlier release left that this one no longer has.
    removes: Vec<PathBuf>,
    /// The launcher, replaced last and by its own means: it is running.
    launcher: Option<Vec<u8>>,
    installs_core: bool,
}

/// Reads the archive and compares it with `install_dir`; writes nothing.
fn plan(archive_file: File, install_dir: &Path) -> Result<Plan> {
    let mut archive = ZipArchive::new(archive_file).context("Opening downloaded ZIP archive")?;
    let mut plan = Plan { writes: Vec::new(), removes: Vec::new(), launcher: None, installs_core: false };
    let mut shaders = std::collections::HashSet::new();
    let (mut files, mut zen5) = (0usize, false);
    for i in 0..archive.len() {
        let mut member = archive.by_index(i).context("Reading ZIP entry")?;
        if member.is_dir() {
            continue;
        }
        let Some(rel) = allowed_release_entry(member.name()) else {
            continue;
        };
        ensure!(
            member.size() <= MAX_RELEASE_MEMBER,
            "Archive member {} exceeds size limit",
            rel.display()
        );
        let mut bytes = Vec::with_capacity(member.size().min(MAX_RELEASE_MEMBER) as usize);
        member
            .by_ref()
            .take(MAX_RELEASE_MEMBER + 1)
            .read_to_end(&mut bytes)
            .with_context(|| format!("Extracting {}", rel.display()))?;
        ensure!(
            bytes.len() as u64 <= MAX_RELEASE_MEMBER,
            "Archive member {} exceeded size limit",
            rel.display()
        );
        files += 1;
        if rel == Path::new(LAUNCHER) {
            plan.launcher = Some(bytes);
            continue;
        }
        plan.installs_core |= rel == Path::new(CORE);
        zen5 |= rel == Path::new(crate::cpu::ZEN5);
        if let Ok(inner) = rel.strip_prefix("shader-replace")
            && let Some(name) = inner.file_name()
        {
            shaders.insert(name.to_ascii_lowercase());
        }
        let dest = install_dir.join(&rel);
        // FSR's libraries can be newer than the release's: System, in the launcher, updates them.
        let keep = rel.starts_with("fsr") && dest.is_file();
        if !keep && !fs::read(&dest).is_ok_and(|there| there == bytes) {
            plan.writes.push((rel, bytes));
        }
    }
    ensure!(files > 0, "Downloaded release archive contained no ProjectVice files");
    plan.writes.sort_by_key(|(rel, _)| rel != Path::new(CORE) && rel != Path::new(crate::cpu::ZEN5));

    // A release with ProjectVice.exe but no Zen 5 build: the old one must not stay
    // beside the new ProjectVice.exe (the launcher also checks their build IDs match).
    if plan.installs_core && !zen5 && install_dir.join(crate::cpu::ZEN5).is_file() {
        plan.removes.push(crate::cpu::ZEN5.into());
    }
    // Replacement shaders retired since the installed release.
    if !shaders.is_empty()
        && let Ok(there) = fs::read_dir(install_dir.join("shader-replace"))
    {
        for entry in there.flatten() {
            if entry.path().is_file() && !shaders.contains(&entry.file_name().to_ascii_lowercase()) {
                plan.removes.push(Path::new("shader-replace").join(entry.file_name()));
            }
        }
    }
    Ok(plan)
}

/// What was there before an update: the list beside the files (`files/`, by their places).
#[derive(Serialize, Deserialize)]
struct Backup {
    version: String,
    /// Files the update wrote over or removed; the launcher among them.
    replaced: Vec<PathBuf>,
    /// Files the update brought.
    added: Vec<PathBuf>,
}

impl Backup {
    fn read(install_dir: &Path) -> Option<Backup> {
        let bytes = fs::read(install_dir.join(BACKUP).join(BACKUP_LIST)).ok()?;
        let backup: Backup = serde_json::from_slice(&bytes).ok()?;
        // Places in the installation only, and the files all there.
        let plain = |rel: &PathBuf| !rel.as_os_str().is_empty() && rel.components().all(|c| matches!(c, Component::Normal(_)));
        let files = install_dir.join(BACKUP).join("files");
        (backup.replaced.iter().chain(&backup.added).all(plain)
            && backup.replaced.iter().all(|rel| files.join(rel).is_file()))
        .then_some(backup)
    }
}

/// Keeps what `plan` replaces and the launcher `current_exe`, in place of what the update before kept.
fn back_up(plan: &Plan, install_dir: &Path, current_exe: &Path, base: &Path) -> Result<Backup> {
    let mut backup = Backup { version: CURRENT_VERSION.to_owned(), replaced: Vec::new(), added: Vec::new() };
    let staged = install_dir.join(format!("{BACKUP}.new"));
    if staged.exists() {
        fs::remove_dir_all(&staged).with_context(|| format!("Clearing {}", staged.display()))?;
    }
    let copy = |from: &Path, rel: &Path| -> Result<()> {
        let to = staged.join("files").join(rel);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).with_context(|| format!("Creating folder {}", parent.display()))?;
        }
        fs::copy(from, &to).with_context(|| format!("Keeping {} for undoing the update", rel.display()))?;
        Ok(())
    };
    for rel in plan.writes.iter().map(|(rel, _)| rel).chain(&plan.removes) {
        let there = install_dir.join(rel);
        if there.is_file() {
            copy(&there, rel)?;
            backup.replaced.push(rel.clone());
        } else {
            backup.added.push(rel.clone());
        }
    }
    if plan.launcher.is_some() {
        copy(current_exe, Path::new(LAUNCHER))?;
        backup.replaced.push(LAUNCHER.into());
    }
    // The settings are not put back by an undo; a copy, should an older launcher not read the newer ones.
    let settings = base.join("launcher-config.json");
    if settings.is_file() {
        let _ = fs::copy(&settings, staged.join("launcher-config.json"));
    }
    write_atomic_file(&staged.join(BACKUP_LIST), &serde_json::to_vec_pretty(&backup)?)?;
    let kept = install_dir.join(BACKUP);
    if kept.exists() {
        fs::remove_dir_all(&kept).with_context(|| format!("Clearing {}", kept.display()))?;
    }
    fs::rename(&staged, &kept).with_context(|| format!("Keeping {}", kept.display()))?;
    Ok(backup)
}

/// Puts back everything `backup` holds but the launcher. It can be done over again.
fn put_back(backup: &Backup, install_dir: &Path) -> Result<()> {
    let files = install_dir.join(BACKUP).join("files");
    for rel in backup.replaced.iter().filter(|rel| *rel != Path::new(LAUNCHER)) {
        let bytes = fs::read(files.join(rel)).with_context(|| format!("Reading the kept {}", rel.display()))?;
        let dest = install_dir.join(rel);
        if !fs::read(&dest).is_ok_and(|there| there == bytes) {
            write_atomic_file(&dest, &bytes)?;
        }
    }
    for rel in &backup.added {
        match fs::remove_file(install_dir.join(rel)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(e).with_context(|| format!("Removing {}", rel.display()));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Writes `plan`. A running game (either build) stops it before any file is written.
/// If a file cannot be written later on, what was replaced is put back.
fn apply(plan: &Plan, install_dir: &Path, current_exe: &Path, base: &Path) -> Result<()> {
    let touched = |name: &str| {
        plan.writes.iter().map(|(rel, _)| rel).chain(&plan.removes).any(|rel| rel == Path::new(name))
    };
    for name in [CORE, crate::cpu::ZEN5] {
        ensure_replaceable(&install_dir.join(name), touched(name))?;
    }
    let backup = back_up(plan, install_dir, current_exe, base)?;
    let write = || -> Result<()> {
        for (rel, bytes) in &plan.writes {
            write_atomic_file(&install_dir.join(rel), bytes)?;
        }
        for rel in &plan.removes {
            let old = install_dir.join(rel);
            fs::remove_file(&old).with_context(|| format!("Removing old {}", old.display()))?;
        }
        Ok(())
    };
    write().map_err(|error| match put_back(&backup, install_dir) {
        Ok(()) => error.context("The update was not installed; the version before it is back"),
        Err(second) => error.context(format!("The update stopped halfway and could not be undone ({second:#}); undo it from the version menu")),
    })
}

/// The folder of the programs: the core's, else this launcher's.
fn install_dir(core_exe: &Path, current_exe: &Path) -> Result<PathBuf> {
    core_exe
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .or_else(|| current_exe.parent())
        .map(Path::to_owned)
        .context("Could not determine ProjectVice install directory")
}

/// The version [`undo_and_restart`] goes back to; `None` where nothing is kept.
pub fn backup_version(core_exe: &Path) -> Option<String> {
    let current_exe = std::env::current_exe().ok()?;
    Backup::read(&install_dir(core_exe, &current_exe).ok()?).map(|backup| backup.version)
}

/// Replaces this running launcher, and the one beside the core where that is another; the one to start.
fn replace_launcher(current_exe: &Path, install_dir: &Path, bytes: &[u8]) -> Result<PathBuf> {
    self_replace_executable(current_exe, bytes)?;
    let beside_core = install_dir.join(LAUNCHER);
    if beside_core != current_exe && write_atomic_file(&beside_core, bytes).is_ok() {
        return Ok(beside_core);
    }
    Ok(current_exe.to_owned())
}

/// Puts back the version the last update replaced, from the files kept on this PC, and starts it.
/// Settings, saves and the shader cache stay as they are.
pub fn undo_and_restart(app: &AppHandle, base: &Path, core_exe: &Path) -> Result<String> {
    let current_exe = std::env::current_exe().context("Locating current launcher executable")?;
    let dir = install_dir(core_exe, &current_exe)?;
    let _transaction = begin_file_transaction()?;
    let backup = Backup::read(&dir).context("Nothing is kept from before the last update")?;
    for name in [CORE, crate::cpu::ZEN5] {
        let touched = backup.replaced.iter().chain(&backup.added).any(|rel| rel == Path::new(name));
        ensure_replaceable(&dir.join(name), touched)?;
    }
    crate::save_import::before_update(base, &backup.version)
        .context("Backing up saves before undoing the update")?;
    emit_progress(app, "installing", format!("Installing ProjectVice v{}…", backup.version), 0, None);
    let kept = dir.join(BACKUP);
    let launcher = kept.join("files").join(LAUNCHER);
    let launcher = launcher.is_file().then(|| fs::read(&launcher)).transpose().context("Reading the kept launcher")?;
    put_back(&backup, &dir)?;
    let start = match launcher {
        Some(bytes) => replace_launcher(&current_exe, &dir, &bytes)?,
        None => current_exe,
    };
    let _ = fs::remove_dir_all(&kept);
    emit_progress(app, "restarting", format!("Installed v{} - restarting ProjectVice...", backup.version), 0, None);
    crate::instance::restart(app, &start)?;
    app.exit(0);
    Ok(backup.version)
}

/// Download, SHA-256 verify, extract, self-replace, and relaunch from ProjectVice's newest
/// GitHub release, or with `version` (a tag) that older release: a rollback.
pub fn install_and_restart(
    app: &AppHandle,
    base: &Path,
    core_exe: &Path,
    version: Option<&str>,
) -> Result<UpdateInfo> {
    let info = match version {
        Some(tag) => release_by_tag(tag)?,
        None => check()?,
    };
    if version.is_none() && !info.update_available {
        bail!("ProjectVice v{} is already up to date", info.current_version);
    }

    let current_exe = std::env::current_exe().context("Locating current launcher executable")?;
    let install_dir = install_dir(core_exe, &current_exe)?;

    // (The limit is for the whole download: some 80 MB, also over a slow line.)
    let client = http_client(Duration::from_secs(3600))?;
    let temp = download_verified(app, &client, &info, &install_dir)?;

    let _transaction = begin_file_transaction()?;
    crate::save_import::before_update(base, &info.latest_version)
        .context("Backing up saves before installing the update")?;

    emit_progress(
        app,
        "installing",
        format!("Installing ProjectVice v{}…", info.latest_version),
        0,
        None,
    );
    let archive_file = temp
        .reopen()
        .context("Reopening downloaded update archive")?;
    let plan = plan(archive_file, &install_dir)?;
    drop(temp);
    apply(&plan, &install_dir, &current_exe, base)?;

    // The runtime validates cache entries against shader and pipeline inputs.
    // Keep the player's caches unless they explicitly opt in to clearing them.
    let clear_cache =
        clear_shader_cache_on_update(std::env::var(CLEAR_SHADER_CACHE_ON_UPDATE).ok().as_deref());
    let cache_dir = match Config::load(base) {
        Ok(mut cfg) => {
            if plan.installs_core
                && crate::config::migrate_core_exe(&mut cfg.paths, Some(&install_dir))
            {
                let _ = cfg.save(base);
            }
            Some(if cfg.paths.cache_dir.as_os_str().is_empty() {
                base.join("cache")
            } else {
                cfg.paths.cache_dir
            })
        }
        Err(error) if clear_cache => {
            eprintln!(
                "Could not read launcher config; continuing update without clearing shader cache: {error:#}"
            );
            None
        }
        Err(_) => None,
    };
    if clear_cache {
        emit_progress(
            app,
            "installing",
            "Clearing shader and pipeline cache (requested)…",
            0,
            None,
        );
        if !clear_shader_cache_best_effort(cache_dir.as_deref()) {
            emit_progress(
                app,
                "installing",
                "Could not clear shader cache; continuing update (see launcher log).",
                0,
                None,
            );
        }
    }
    let start = match &plan.launcher {
        Some(bytes) => replace_launcher(&current_exe, &install_dir, bytes)
            .inspect_err(|_| {
                if let Some(backup) = Backup::read(&install_dir) {
                    let _ = put_back(&backup, &install_dir);
                }
            })?,
        None => current_exe,
    };

    emit_progress(
        app,
        "restarting",
        format!("Installed v{} - restarting ProjectVice...", info.latest_version),
        0,
        None,
    );

    crate::instance::restart(app, &start)?;
    app.exit(0);
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    const ASSET_NAME: &str = "vodka-rdna-win64.zip";

    /// An archive installed in `dir`, a launcher running from there; the launcher's bytes, and whether a core came.
    fn apply_archive(archive: File, dir: &Path) -> Result<(Option<Vec<u8>>, bool)> {
        let running = dir.join(LAUNCHER);
        if !running.exists() {
            fs::write(&running, b"RUNNING").unwrap();
        }
        let plan = plan(archive, dir)?;
        apply(&plan, dir, &running, dir)?;
        Ok((plan.launcher, plan.installs_core))
    }

    #[test]
    fn shader_cache_clearing_is_opt_in_and_limited_to_shader_entries() {
        assert!(!clear_shader_cache_on_update(None));
        assert!(!clear_shader_cache_on_update(Some("0")));
        assert!(clear_shader_cache_on_update(Some("1")));
        assert!(clear_shader_cache_on_update(Some(" TRUE ")));

        let dir = tempfile::tempdir().unwrap();
        for subdir in ["shaders", "pipelines", "dstorage", "images"] {
            fs::create_dir_all(dir.path().join(subdir)).unwrap();
            fs::write(dir.path().join(subdir).join("entry.bin"), b"entry").unwrap();
        }
        clear_shader_and_pipeline_cache(dir.path()).unwrap();
        assert!(!dir.path().join("shaders").exists());
        assert!(!dir.path().join("pipelines").exists());
        assert!(dir.path().join("dstorage/entry.bin").is_file());
        assert!(dir.path().join("images/entry.bin").is_file());
    }

    #[test]
    fn failed_opt_in_cache_clear_is_non_fatal() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("pipelines"), b"not a directory").unwrap();

        assert!(!clear_shader_cache_best_effort(Some(dir.path())));
        assert!(!clear_shader_cache_best_effort(None));
    }

    #[test]
    fn semver_ordering_handles_v_prefix_and_prereleases() {
        assert!(is_newer("0.1.1", "0.2.0"));
        assert!(is_newer("0.1.1", "v0.2.0"));
        assert!(is_newer("0.2.9", "0.2.10"));
        assert!(is_newer("0.2.0-beta.1", "0.2.0"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.2.0", "0.1.9"));
        assert!(!is_newer("0.2.0", "0.2.0-rc.1"));
        assert!(!is_newer("0.2.0", "not-a-version"));
        assert!(is_newer("0.5.5-rdna.9", "0.5.5-rdna.10"));
        assert!(is_newer("0.5.5-rdna.2", "v0.5.5-rdna.3"));
        assert!(!is_newer("0.5.5-rdna.10", "0.5.5-rdna.9"));
        assert!(!is_newer("0.5.5-rdna.2", "0.5.5-rdna.2"));
        assert!(is_newer("0.5.5", "v1.0.0"));
        assert!(is_newer("0.5.5-rdna.2", "v1.0.0"));
        assert!(!is_newer("1.0.0", "v1.0.0"));
    }

    #[test]
    fn the_pipelines_list_is_taken_but_never_its_shaders() {
        assert!(allowed_release_entry("pipelines-list/created-pipelines.bin").is_some());
        assert!(allowed_release_entry("pipelines-list/quad-pipelines.txt").is_some());
        assert!(allowed_release_entry("pipelines-list/created-shaders.bin").is_none());
        assert!(allowed_release_entry("pipelines-list/x/created-pipelines.bin").is_none());
        assert!(allowed_release_entry("pipelines-list/../ProjectVice.exe").is_none());
        assert!(allowed_release_entry("vodka-rdna-fix/SKILL.md").is_some());
        assert!(allowed_release_entry("vodka-rdna-fix/collect.ps1").is_some());
        assert!(allowed_release_entry("vodka-rdna-fix/HOW-TO-USE.zh-CN.md").is_some());
        assert!(allowed_release_entry("vodka-rdna-fix/other.ps1").is_none());
        assert!(allowed_release_entry("vodka-rdna-fix/x/SKILL.md").is_none());
    }

    #[test]
    fn parses_sha256sums_lines() {
        let hash = "6d8e088e9e26c112fccf49f4655b974637f537947412da59fe8942ec71a720ae";
        let text = format!("# release sums\n{hash}  vodka-rdna-win64.zip\n");
        assert_eq!(parse_checksum(&text, ASSET_NAME).as_deref(), Some(hash));
        let star = format!("{} *dist/vodka-rdna-win64.zip\n", hash.to_uppercase());
        assert_eq!(parse_checksum(&star, ASSET_NAME).as_deref(), Some(hash));
        assert_eq!(
            parse_checksum("badhash  vodka-rdna-win64.zip", ASSET_NAME),
            None
        );
    }

    #[test]
    fn archive_extraction_updates_release_files_and_preserves_user_data() {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join("data");
        fs::create_dir_all(&data_dir).unwrap();
        let save_file = data_dir.join("settings.ini");
        fs::write(&save_file, b"heat_haze=off\n").unwrap();

        let zip_path = dir.path().join("release.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            zw.start_file("ProjectVice.exe", opts).unwrap();
            zw.write_all(b"NEW-VODKA-CORE").unwrap();
            zw.start_file("ProjectVice-Launcher.exe", opts).unwrap();
            zw.write_all(b"NEW-LAUNCHER").unwrap();
            zw.start_file("shader-replace/0123456789abcdef.pixel.dxil", opts)
                .unwrap();
            zw.write_all(b"SHADER").unwrap();
            // Disallowed entries (traversal and user data) must be ignored.
            zw.start_file("../escape.txt", opts).unwrap();
            zw.write_all(b"NOPE").unwrap();
            zw.start_file("data/settings.ini", opts).unwrap();
            zw.write_all(b"OVERWRITE").unwrap();
            zw.finish().unwrap();
        }

        let (launcher, installed_vodka) =
            apply_archive(File::open(&zip_path).unwrap(), dir.path()).unwrap();
        assert!(installed_vodka);
        assert_eq!(launcher.as_deref(), Some(b"NEW-LAUNCHER".as_slice()));
        assert_eq!(
            fs::read(dir.path().join("ProjectVice.exe")).unwrap(),
            b"NEW-VODKA-CORE"
        );
        assert_eq!(
            fs::read(
                dir.path()
                    .join("shader-replace/0123456789abcdef.pixel.dxil")
            )
            .unwrap(),
            b"SHADER"
        );
        // User data untouched!
        assert_eq!(fs::read(&save_file).unwrap(), b"heat_haze=off\n");
        assert!(!dir.path().parent().unwrap().join("escape.txt").exists());
    }

    /// A release ZIP at `path` holding `files` (name, bytes).
    fn release_zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut zw = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in files {
            zw.start_file(*name, SimpleFileOptions::default()).unwrap();
            zw.write_all(bytes).unwrap();
        }
        zw.finish().unwrap();
    }

    #[test]
    fn release_archive_cannot_replace_local_shader_and_pipeline_entries() {
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("release.zip");
        let shader = "cache/shaders/partial.bin";
        let pipelines = "cache/pipelines/created-pipelines.bin";
        for path in [shader, pipelines] {
            let file = dir.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, b"local").unwrap();
        }
        release_zip(
            &zip,
            &[
                ("ProjectVice.exe", b"updated"),
                ("pipelines-list/created-pipelines.bin", b"shipped"),
                (shader, b"foreign"),
                (pipelines, b"foreign"),
            ],
        );
        let (_, installed) = apply_archive(File::open(zip).unwrap(), dir.path()).unwrap();
        assert!(installed);
        assert_eq!(
            fs::read(dir.path().join("pipelines-list/created-pipelines.bin")).unwrap(),
            b"shipped"
        );
        for path in [shader, pipelines] {
            assert_eq!(fs::read(dir.path().join(path)).unwrap(), b"local");
        }
    }

    #[test]
    fn the_zen5_build_is_installed_with_vodka_exe_and_removed_without_it() {
        let dir = tempfile::tempdir().unwrap();
        let zen5 = dir.path().join(crate::cpu::ZEN5);
        let zip_path = dir.path().join("release.zip");

        release_zip(
            &zip_path,
            &[("ProjectVice.exe", b"NEW-CORE"), (crate::cpu::ZEN5, b"NEW-ZEN5")],
        );
        apply_archive(File::open(&zip_path).unwrap(), dir.path()).unwrap();
        assert_eq!(fs::read(&zen5).unwrap(), b"NEW-ZEN5");

        // A later release without it: the old Zen 5 build must not outlive it.
        release_zip(&zip_path, &[("ProjectVice.exe", b"NEWER-CORE")]);
        apply_archive(File::open(&zip_path).unwrap(), dir.path()).unwrap();
        assert!(!zen5.exists());
        assert_eq!(
            fs::read(dir.path().join("ProjectVice.exe")).unwrap(),
            b"NEWER-CORE"
        );

        // A release without ProjectVice.exe (launcher only) leaves the game programs alone.
        fs::write(&zen5, b"KEPT").unwrap();
        release_zip(&zip_path, &[("ProjectVice-Launcher.exe", b"L")]);
        apply_archive(File::open(&zip_path).unwrap(), dir.path()).unwrap();
        assert_eq!(fs::read(&zen5).unwrap(), b"KEPT");
    }

    /// A running game (here: a file held open with no sharing, as Windows holds a
    /// running program's image) stops the update before anything is written.
    #[cfg(windows)]
    #[test]
    fn an_update_stops_before_writing_while_either_game_program_is_in_use() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let core = dir.path().join("ProjectVice.exe");
        let zen5 = dir.path().join(crate::cpu::ZEN5);
        fs::write(&core, b"OLD-CORE").unwrap();
        fs::write(&zen5, b"OLD-ZEN5").unwrap();
        let zip_path = dir.path().join("release.zip");
        let hold = |path: &Path| {
            fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(path)
                .unwrap()
        };

        // The Zen 5 build running, a release with both: ProjectVice.exe must stay as it was.
        release_zip(
            &zip_path,
            &[
                ("ProjectVice.exe", b"NEW-CORE"),
                (crate::cpu::ZEN5, b"NEW-ZEN5"),
                ("README.md", b"NEW"),
            ],
        );
        let running = hold(&zen5);
        let error = apply_archive(File::open(&zip_path).unwrap(), dir.path()).unwrap_err();
        assert!(format!("{error:#}").contains(crate::cpu::ZEN5), "{error:#}");
        drop(running);
        assert_eq!(fs::read(&core).unwrap(), b"OLD-CORE");
        assert!(!dir.path().join("README.md").exists());

        // The Zen 5 build running, a release without it (so it would be removed).
        release_zip(
            &zip_path,
            &[("ProjectVice.exe", b"NEW-CORE"), ("README.md", b"NEW")],
        );
        let running = hold(&zen5);
        assert!(apply_archive(File::open(&zip_path).unwrap(), dir.path()).is_err());
        drop(running);
        assert_eq!(fs::read(&core).unwrap(), b"OLD-CORE");
        assert!(!dir.path().join("README.md").exists());

        // ProjectVice.exe running.
        let running = hold(&core);
        assert!(apply_archive(File::open(&zip_path).unwrap(), dir.path()).is_err());
        drop(running);
        assert!(zen5.exists() && !dir.path().join("README.md").exists());

        // Nothing running: the update goes through.
        apply_archive(File::open(&zip_path).unwrap(), dir.path()).unwrap();
        assert_eq!(fs::read(&core).unwrap(), b"NEW-CORE");
        assert!(!zen5.exists());
    }

    #[test]
    fn allowed_github_hosts_rejects_untrusted_urls() {
        assert!(allowed_update_url(
            "https://github.com/VGLALALA/vodka-rdna/releases/download/v0.2.0/vodka-rdna-win64.zip"
        ));
        assert!(allowed_update_url(
            "https://objects.githubusercontent.com/abc/vodka-win64.zip"
        ));
        assert!(!allowed_update_url("http://github.com/skuza-oss/vodka"));
        assert!(!allowed_update_url(
            "https://mirror.example/attachments/0b5a598c-ceb8-453a-b96b-795148bcf850"
        ));
        assert!(!allowed_update_url("https://github.com.evil.example/x.zip"));
        assert!(!allowed_update_url(
            "https://evil.example.com/vodka-win64.zip"
        ));
    }

    fn release(tag: &str, prerelease: bool, digest: Option<&str>) -> GitHubRelease {
        let version = tag.trim_start_matches('v');
        serde_json::from_value(serde_json::json!({
            "tag_name": tag, "prerelease": prerelease,
            "assets": [
                { "name": format!("ProjectVice-{version}-source.zip"), "browser_download_url": "https://github.com/s", "digest": digest },
                { "name": format!("ProjectVice-{version}.zip"), "browser_download_url": "https://github.com/p", "size": 5, "digest": digest },
            ],
        }))
        .unwrap()
    }

    #[test]
    fn the_newest_release_is_offered_and_test_ones_only_to_testers() {
        let hash = format!("sha256:{}", "a".repeat(64));
        let releases = || {
            vec![
                release("v0.1.8-beta", true, Some(&hash)),
                release("v0.1.7", false, Some(&hash)),
                release("v0.1.9", false, None),
                release("v0.1.6", false, Some(&hash)),
            ]
        };
        let stable = newest(releases(), "0.1.6").unwrap();
        assert_eq!((stable.latest_version.as_str(), stable.update_available), ("0.1.7", true));
        assert_eq!(stable.asset_url.as_deref(), Some("https://github.com/p"), "never the source");
        let tester = newest(releases(), "0.1.7-beta").unwrap();
        assert_eq!((tester.latest_version.as_str(), tester.update_available), ("0.1.8-beta", true));
        assert!(!newest(releases(), "0.1.7").unwrap().update_available);
        assert!(!newest(releases(), "0.2.0").unwrap().update_available);
        assert!(newest(Vec::new(), "0.1.6").is_err());
        let mut draft = release("v0.3.0", false, Some(&hash));
        draft.draft = true;
        assert!(newest(vec![draft], "0.1.6").is_err());
    }

    #[test]
    fn only_a_whole_sha256_counts() {
        let hash = "AB".repeat(32);
        assert_eq!(sha256_of(Some(&format!("sha256:{hash}"))), Some(hash.to_lowercase()));
        for bad in [None, Some(""), Some("sha256:12"), Some("sha512:00"), Some(hash.as_str())] {
            assert_eq!(sha256_of(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_archives_folder_is_taken_off_and_the_players_files_are_not_named() {
        let of = |p| allowed_release_entry(p).map(|p| p.to_string_lossy().replace('\\', "/"));
        assert_eq!(of("ProjectVice/ProjectVice.exe").as_deref(), Some("ProjectVice.exe"));
        assert_eq!(of("ProjectVice/D3D12/D3D12Core.dll").as_deref(), Some("D3D12/D3D12Core.dll"));
        assert_eq!(of("ProjectVice/SDL3.dll").as_deref(), Some("SDL3.dll"));
        for not in [
            "ProjectVice/launcher-config.json",
            "ProjectVice/data/7952987A/saves/a",
            "ProjectVice/players/x.json",
            "ProjectVice/cache/shaders/a.bin",
            "ProjectVice/../ProjectVice.exe",
            "ProjectVice/projectvice-portable.txt",
            "ProjectVice/update-backup/backup.json",
        ] {
            assert_eq!(of(not), None, "{not}");
        }
    }

    /// Every file under `dir` but the kept ones, with its bytes.
    fn tree(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
        let mut all = std::collections::BTreeMap::new();
        let mut open = vec![dir.to_owned()];
        while let Some(at) = open.pop() {
            for entry in fs::read_dir(at).unwrap().flatten() {
                let path = entry.path();
                if path == dir.join(BACKUP) || path.extension().is_some_and(|e| e == "zip") {
                    continue;
                }
                if path.is_dir() { open.push(path) } else { all.insert(path.strip_prefix(dir).unwrap().to_owned(), fs::read(&path).unwrap()); }
            }
        }
        all
    }

    fn installed(dir: &Path) {
        for (name, bytes) in [
            ("ProjectVice.exe", "OLD-CORE"), ("ProjectVice-Launcher.exe", "OLD-LAUNCHER"), ("LICENSE", "SAME"),
            ("shader-replace/retired.dxil", "OLD-SHADER"), ("shader-replace/kept.dxil", "A"), ("fsr/up.dll", "NEWER-FSR"),
            ("data/7952987A/saves/slot", "SAVE"), ("launcher-config.json", "{}"), ("cache/shaders/x", "CACHE"),
        ] {
            write_atomic_file(&dir.join(name), bytes.as_bytes()).unwrap();
        }
    }

    const NEWER: &[(&str, &[u8])] = &[
        ("ProjectVice/ProjectVice.exe", b"NEW-CORE"), ("ProjectVice/ProjectVice-Launcher.exe", b"NEW-LAUNCHER"),
        ("ProjectVice/LICENSE", b"SAME"), ("ProjectVice/shader-replace/kept.dxil", b"B"),
        ("ProjectVice/D3D12/new.dll", b"D3D"), ("ProjectVice/fsr/up.dll", b"OLDER-FSR"),
        ("ProjectVice/data/7952987A/saves/slot", b"NOPE"),
    ];

    #[test]
    fn an_update_is_undone_from_the_kept_files_and_touches_nothing_of_the_player() {
        let dir = tempfile::tempdir().unwrap();
        let (dir, zip) = (dir.path(), dir.path().join("release.zip"));
        installed(dir);
        let before = tree(dir);
        assert_eq!(backup_version(&dir.join(CORE)), None);
        release_zip(&zip, NEWER);
        let (launcher, _) = apply_archive(File::open(&zip).unwrap(), dir).unwrap();
        fs::write(dir.join(LAUNCHER), launcher.unwrap()).unwrap();
        let after = tree(dir);
        let read = |rel: &str| after.get(Path::new(rel)).map(|b| String::from_utf8_lossy(b).into_owned());
        assert_eq!(read("ProjectVice.exe").as_deref(), Some("NEW-CORE"));
        assert_eq!(read("D3D12/new.dll").as_deref(), Some("D3D"));
        assert_eq!(read("shader-replace/retired.dxil"), None);
        assert_eq!(read("fsr/up.dll").as_deref(), Some("NEWER-FSR"), "a newer library of the player's stays");
        for own in ["data/7952987A/saves/slot", "launcher-config.json", "cache/shaders/x"] {
            assert_eq!(after.get(Path::new(own)), before.get(Path::new(own)), "{own}");
        }

        assert_eq!(backup_version(&dir.join(CORE)).as_deref(), Some(CURRENT_VERSION));
        let backup = Backup::read(dir).unwrap();
        assert!(!backup.replaced.contains(&PathBuf::from("LICENSE")), "unchanged files are not copied");
        put_back(&backup, dir).unwrap();
        fs::copy(dir.join(BACKUP).join("files").join(LAUNCHER), dir.join(LAUNCHER)).unwrap();
        assert_eq!(tree(dir), before);
        put_back(&backup, dir).expect("over again");
    }

    /// A file that cannot be written halfway through: the version before it is whole again.
    #[cfg(windows)]
    #[test]
    fn an_update_that_fails_halfway_puts_the_old_files_back() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (dir, zip) = (dir.path(), dir.path().join("release.zip"));
        installed(dir);
        let before = tree(dir);
        release_zip(&zip, NEWER);
        // Read by another program that lets nobody else write or remove it.
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(dir.join("shader-replace/kept.dxil")).unwrap();
        let error = apply_archive(File::open(&zip).unwrap(), dir).unwrap_err();
        assert!(format!("{error:#}").contains("the version before it is back"), "{error:#}");
        drop(held);
        assert_eq!(tree(dir), before);
    }

    #[test]
    fn a_kept_list_with_a_place_outside_or_a_missing_file_is_not_used() {
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join(BACKUP).join(BACKUP_LIST);
        for text in [
            r#"{"version":"1","replaced":["../x"],"added":[]}"#,
            r#"{"version":"1","replaced":[],"added":["C:/x"]}"#,
            r#"{"version":"1","replaced":["gone.dll"],"added":[]}"#,
            "not json",
        ] {
            write_atomic_file(&list, text.as_bytes()).unwrap();
            assert!(Backup::read(dir.path()).is_none(), "{text}");
        }
    }

    impl Told for std::cell::RefCell<Vec<String>> {
        fn tell(&self, progress: UpdateProgress) {
            let mut stages = self.borrow_mut();
            if stages.last() != Some(&progress.stage) {
                stages.push(progress.stage);
            }
        }
    }

    /// The whole way with a real release from GitHub, on a copy of an unpacked one: `PV_TRY_FROM` (its folder),
    /// `PV_TRY_TAG` (the older release to install) or
    /// `PV_TRY_AS` (the version to look for a newer one as) and `PV_TRY_CORE` (that release's core, to compare with).
    #[test]
    #[ignore = "downloads a release; see PV_TRY_FROM"]
    fn a_real_release_is_installed_on_a_copy_and_undone() {
        let env = |name| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
        let work = tempfile::tempdir().unwrap();
        let dir = work.path();
        let from = PathBuf::from(env("PV_TRY_FROM"));
        for (rel, bytes) in tree(&from) {
            write_atomic_file(&dir.join(rel), &bytes).unwrap();
        }
        for own in ["data/7952987A/saves/slot", "launcher-config.json", "players/players.json", "cache/shaders/x"] {
            write_atomic_file(&dir.join(own), own.as_bytes()).unwrap();
        }
        let before = tree(dir);
        println!("newest for this one: {:?}", check().map(|i| (i.latest_version, i.update_available)));
        println!("older ones: {:?}", previous_releases().unwrap().iter().map(|i| &i.latest_version).collect::<Vec<_>>());
        let info = match std::env::var("PV_TRY_AS") {
            // As a launcher of that version: what it is offered.
            Ok(older) => {
                let offered = newest(fetch_releases(REPO, "?per_page=30").unwrap(), &older).unwrap();
                println!("{older} is offered {}: {}", offered.latest_version, offered.update_available);
                assert!(offered.update_available);
                offered
            }
            Err(_) => release_by_tag(&env("PV_TRY_TAG")).unwrap(),
        };
        let told = std::cell::RefCell::new(Vec::new());
        let began = Instant::now();
        let zip = download_verified(&told, &http_client(Duration::from_secs(900)).unwrap(), &info, dir).unwrap();
        println!("{} downloaded and checked in {:.1} s: {:?}", info.latest_version, began.elapsed().as_secs_f32(), told.borrow());
        let plan = plan(zip.reopen().unwrap(), dir).unwrap();
        drop(zip);
        let launcher = dir.join(LAUNCHER);
        apply(&plan, dir, &launcher, dir).unwrap();
        replace_launcher(&launcher, dir, plan.launcher.as_ref().unwrap()).unwrap();
        fs::remove_file(append_suffix(&launcher, ".old")).unwrap();
        assert!(fs::read(dir.join(CORE)).unwrap() == fs::read(env("PV_TRY_CORE")).unwrap(), "the release's core");
        let after = tree(dir);
        for own in ["data/7952987A/saves/slot", "launcher-config.json", "players/players.json", "cache/shaders/x"] {
            assert_eq!(after[Path::new(own)], before[Path::new(own)], "{own}");
        }
        let backup = Backup::read(dir).unwrap();
        println!("{} files replaced, {} added, of {}", backup.replaced.len(), backup.added.len(), after.len());
        put_back(&backup, dir).unwrap();
        let kept = fs::read(dir.join(BACKUP).join("files").join(LAUNCHER)).unwrap();
        replace_launcher(&launcher, dir, &kept).unwrap();
        fs::remove_file(append_suffix(&launcher, ".old")).unwrap();
        assert!(tree(dir) == before, "all as it was");
    }
}
