//! The people who play on this PC. Each has a name the game shows, a data folder (so
//! saves and achievements) of their own, a look for the launcher, and local statistics.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::ExitStatus,
    sync::LazyLock,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use regex::Regex;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::{
    Launcher, Reply, begin_operation,
    config::{self, Config, Theme},
    process::Kind,
    profiles, reply,
    settings::{self, Values},
};

/// The F9 counter's own look. Everything else in settings.ini is shared by the players.
const PANEL_KEYS: &[&str] = &[
    "panel_style",
    "panel_scale",
    "panel_position",
    "panel_x",
    "panel_y",
    "overlay_opacity",
];
const MAX_PLAYERS: usize = 12;
const MAX_NAME: usize = 15;
const MAX_PICTURE: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub background: String,
    pub overlay_color: String,
    pub photo: u32,
    pub wallpaper: u32,
    pub theme: Theme,
    pub language: String,
    pub data_dir: PathBuf,
    pub profile: String,
    pub panel: Values,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "Player".into(),
            background: "sunset".into(),
            overlay_color: String::new(),
            photo: 0,
            wallpaper: 0,
            theme: Theme::default(),
            language: crate::config::default_language(),
            data_dir: PathBuf::new(),
            profile: String::new(),
            panel: Values::new(),
        }
    }
}

fn valid_id(id: &str) -> bool {
    (1..=24).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn hex(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn validate(config: &Config) -> Result<()> {
    ensure!(config.players.len() <= MAX_PLAYERS, "Too many players");
    let mut ids = Vec::new();
    for player in &config.players {
        ensure!(valid_id(&player.id), "Invalid player");
        ensure!(!ids.contains(&&player.id), "Duplicate player");
        ids.push(&player.id);
        ensure!(
            !player.name.trim().is_empty()
                && player.name.chars().count() <= MAX_NAME
                && !player.name.chars().any(char::is_control),
            "Use a player name of 1 to 15 characters."
        );
        ensure!(
            matches!(player.background.as_str(), "sunset" | "photo" | "plain"),
            "Invalid start screen background"
        );
        ensure!(
            player.overlay_color.is_empty() || hex(&player.overlay_color),
            "Invalid counter color"
        );
    }
    ensure!(
        config.active_player.is_empty() || ids.contains(&&config.active_player),
        "Invalid player"
    );
    Ok(())
}

/// The player the game starts for.
pub fn active(config: &Config) -> Option<&Player> {
    config.players.iter().find(|p| p.id == config.active_player)
}

/// Where a new player's saves go: under the first player's folder, which keeps the saves
/// made before there were players and is the folder chosen in Settings.
fn folder(players: &[Player], id: &str) -> Result<PathBuf> {
    let root = players
        .iter()
        .map(|p| &p.data_dir)
        .find(|dir| !dir.as_os_str().is_empty())
        .context("Choose the data directory in Settings → Launcher → Folders first.")?;
    // The active player's folder may itself be one of these.
    let root = root
        .ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == "players"))
        .and_then(Path::parent)
        .unwrap_or(root);
    Ok(root.join("players").join(id))
}

fn switch(base: &Path, mut config: Config, id: &str) -> Result<(Config, Values)> {
    validate(&config)?;
    let next = config
        .players
        .iter()
        .position(|p| p.id == id)
        .context("Invalid player")?;
    let from = config::data_dir(&config.paths.data_dir)?;
    let text = match fs::read_to_string(settings::path(&from)) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error).context("Reading settings.ini"),
    };
    let values = settings::load(&from)?;
    let active = config.active_player.clone();
    if let Some(current) = config.players.iter_mut().find(|p| p.id == active) {
        current.theme = config.theme.clone();
        current.language = config.language.clone();
        current.data_dir = config.paths.data_dir.clone();
        current.profile = config.active_profile.clone();
        current.panel = PANEL_KEYS
            .iter()
            .filter_map(|key| Some(((*key).to_owned(), values.get(*key)?.clone())))
            .collect();
    }
    if config.players[next].data_dir.as_os_str().is_empty() {
        config.players[next].data_dir = folder(&config.players, id)?;
    }
    let player = config.players[next].clone();
    fs::create_dir_all(&player.data_dir)
        .with_context(|| format!("Creating {}", player.data_dir.display()))?;
    let to = config::data_dir(&player.data_dir)?;
    // The graphics and controls stay as they are on this PC; the next player only brings
    // the settings profile and the counter they used last.
    if let Some(text) = text
        && to != from
    {
        settings::atomic_write(&settings::path(&to), text.as_bytes())?;
    }
    let keys = config.paths.data_dir.join("bindings.ini");
    if to != from && keys.is_file() && !to.join("bindings.ini").exists() {
        let _ = fs::copy(&keys, to.join("bindings.ini"));
    }
    config.paths.data_dir = player.data_dir.clone();
    config.theme = player.theme.clone();
    config.language = player.language.clone();
    config.active_player = player.id.clone();
    if player.profile != config.active_profile
        && (player.profile == "Default" || config.profiles.contains_key(&player.profile))
    {
        config = profiles::edit(base, config, profiles::Action::Select(player.profile.clone()))?.0;
    } else {
        config.save(base)?;
    }
    let panel: Values = PANEL_KEYS
        .iter()
        .map(|key| {
            let value = player.panel.get(*key).cloned();
            ((*key).to_owned(), value.unwrap_or_else(|| "default".into()))
        })
        .collect();
    let values = settings::save(&config.paths.data_dir, &panel)?;
    Ok((config, values))
}

#[tauri::command]
pub(crate) fn switch_player(
    state: State<'_, Launcher>,
    config: Config,
    id: String,
) -> Reply<(Config, Values)> {
    let (_operation, _settings) = begin_operation(&state, "profile-busy")?;
    if state.runner.busy() {
        return Err("profile-busy".into());
    }
    reply(switch(&state.base, config, &id))
}

fn picture_path(base: &Path, id: &str, kind: &str) -> Result<PathBuf> {
    ensure!(
        valid_id(id) && matches!(kind, "photo" | "wallpaper"),
        "Invalid player"
    );
    Ok(base.join("players").join(format!("{id}-{kind}.jpg")))
}

/// A JPEG the page made from the chosen picture; empty removes it.
#[tauri::command]
pub(crate) fn save_player_picture(
    state: State<'_, Launcher>,
    id: String,
    kind: String,
    data: Vec<u8>,
) -> Reply<()> {
    reply((|| {
        let path = picture_path(&state.base, &id, &kind)?;
        if data.is_empty() {
            return match fs::remove_file(&path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
                _ => Ok(()),
            };
        }
        ensure!(
            data.len() <= MAX_PICTURE && data.starts_with(&[0xff, 0xd8, 0xff]),
            "Choose a picture file."
        );
        fs::create_dir_all(path.parent().unwrap())?;
        settings::atomic_write(&path, &data)
    })())
}

#[tauri::command]
pub(crate) fn player_picture(
    state: State<'_, Launcher>,
    id: String,
    kind: String,
) -> Reply<tauri::ipc::Response> {
    reply((|| {
        let bytes = fs::read(picture_path(&state.base, &id, &kind)?)?;
        Ok(tauri::ipc::Response::new(bytes))
    })())
}

/// What a player has done, kept beside the launcher and never sent anywhere.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Stats {
    total_seconds: u64,
    /// Seconds since 1970 when the game was last seen running.
    last_played: u64,
    last_seconds: u64,
    last_fps: f64,
    /// The rate of the slowest tenth of that game.
    last_slow_fps: f64,
}

fn stats_path(base: &Path, id: &str) -> PathBuf {
    base.join("players").join(format!("{id}.json"))
}

fn load_stats(path: &Path) -> Option<Stats> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).ok(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(Stats::default()),
        Err(_) => None,
    }
}

/// One achievement as the game's side of ProjectVice writes it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Achievement {
    id: String,
    /// Seconds since 1970; 0 while it is still in progress.
    unlocked: u64,
    progress: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Record {
    stats: Stats,
    achievements: Vec<Achievement>,
    saves: usize,
}

fn achievements(data_dir: &Path) -> Vec<Achievement> {
    fs::read(data_dir.join("7952987A").join("achievements.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

#[tauri::command]
pub(crate) fn player_records(state: State<'_, Launcher>, config: Config) -> BTreeMap<String, Record> {
    config
        .players
        .iter()
        .filter(|p| valid_id(&p.id))
        .map(|player| {
            let dir = if player.id == config.active_player {
                &config.paths.data_dir
            } else {
                &player.data_dir
            };
            let record = Record {
                stats: load_stats(&stats_path(&state.base, &player.id)).unwrap_or_default(),
                achievements: achievements(dir),
                saves: fs::read_dir(dir.join("7952987A").join("saves"))
                    .map_or(0, |entries| entries.flatten().filter(|e| e.path().is_dir()).count()),
            };
            (player.id.clone(), record)
        })
        .collect()
}

/// Times one run of the game and averages its frame rate, saving every minute so a closed
/// launcher or a crash loses little.
pub(crate) struct Session {
    path: PathBuf,
    before: Stats,
    last: Option<Instant>,
    elapsed: Duration,
    next_save: u64,
    /// The frame rates the game reported while its world was drawn.
    rates: Vec<f64>,
}

/// The mean of `rates`, and that of its slowest tenth (one at least), to a tenth.
fn mean_and_slowest(rates: &[f64]) -> Option<(f64, f64)> {
    let mut sorted = rates.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mean = |part: &[f64]| (part.iter().sum::<f64>() * 10.0 / part.len() as f64).round() / 10.0;
    (!sorted.is_empty()).then(|| (mean(&sorted), mean(&sorted[..sorted.len().div_ceil(10)])))
}

impl Session {
    pub(crate) fn start(base: &Path, id: &str, kind: Kind, wrapped: bool, now: Instant) -> Option<Self> {
        if kind != Kind::Play || !valid_id(id) {
            return None;
        }
        let path = stats_path(base, id);
        fs::create_dir_all(path.parent()?).ok()?;
        // A damaged file is set aside, never overwritten.
        let before = load_stats(&path).or_else(|| {
            fs::rename(&path, path.with_extension("json.bad")).ok()?;
            Some(Stats::default())
        })?;
        Some(Self {
            path,
            before,
            last: (!wrapped).then_some(now),
            elapsed: Duration::ZERO,
            next_save: 60,
            rates: Vec::new(),
        })
    }

    pub(crate) fn guest_started(&mut self, now: Instant) {
        self.last = Some(now);
    }

    /// Reads the frame rate the game writes to its log every few seconds. Menus and loading
    /// screens draw little and run fast, so only the world counts.
    pub(crate) fn line(&mut self, text: &str) {
        const WORLD_DRAWS: u32 = 1000;
        static REPORT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\b(\d+(?:\.\d+)?) fps, .*\), (\d+) draws/frame").unwrap()
        });
        if let Some(found) = REPORT.captures(text)
            && let (Ok(rate), Ok(draws)) = (found[1].parse::<f64>(), found[2].parse::<u32>())
            && draws >= WORLD_DRAWS
        {
            self.rates.push(rate);
        }
    }

    /// True once the statistics on disk have changed.
    pub(crate) fn observe(&mut self, now: Instant, poll: &Result<Option<ExitStatus>>) -> bool {
        let Some(previous) = self.last else { return false };
        let finished = !matches!(poll, Ok(None));
        self.last = (!finished).then_some(now);
        // A longer gap is a PC that slept.
        let step = now.saturating_duration_since(previous);
        if step <= Duration::from_secs(30) {
            self.elapsed += step;
        }
        let seconds = self.elapsed.as_secs();
        if !finished && seconds < self.next_save {
            return false;
        }
        self.next_save = seconds + 60;
        let (last_fps, last_slow_fps) =
            mean_and_slowest(&self.rates).unwrap_or((self.before.last_fps, self.before.last_slow_fps));
        let stats = Stats {
            total_seconds: self.before.total_seconds.saturating_add(seconds),
            last_played: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            last_seconds: seconds,
            last_fps,
            last_slow_fps,
        };
        serde_json::to_vec(&stats)
            .is_ok_and(|bytes| settings::atomic_write(&self.path, &bytes).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two(dir: &Path) -> Config {
        let data = dir.join("data");
        fs::create_dir_all(data.join("7952987A")).unwrap();
        let mut config = Config::default();
        config.paths.data_dir = data;
        config.players = ["one", "two"]
            .map(|id| Player { id: id.into(), name: id.into(), ..Player::default() })
            .into();
        config.active_player = "one".into();
        config
    }

    fn ini(dir: &Path) -> PathBuf {
        dir.join("7952987A").join("settings.ini")
    }

    #[test]
    fn a_new_player_gets_an_empty_folder_and_the_first_keeps_their_saves() {
        let temp = tempfile::tempdir().unwrap();
        let config = two(temp.path());
        let first = config.paths.data_dir.clone();
        let save = first.join("7952987A").join("saves").join("SGTA50000");
        fs::create_dir_all(&save).unwrap();
        fs::write(save.join("data"), b"mine").unwrap();
        fs::write(ini(&first), "vignette = off\npanel_scale = 125%\n").unwrap();

        let (config, values) = switch(temp.path(), config, "two").unwrap();
        let second = first.join("players").join("two");
        assert_eq!(config.paths.data_dir, second);
        assert_eq!(config.active_player, "two");
        assert!(!second.join("7952987A").join("saves").exists());
        assert_eq!(values.get("vignette").map(String::as_str), Some("off"));
        assert!(!values.contains_key("panel_scale"), "the counter is each player's own");
        assert_eq!(fs::read(save.join("data")).unwrap(), b"mine");

        settings::save(&second, &Values::from([("vignette".into(), "default".into())])).unwrap();
        let (config, values) = switch(temp.path(), config, "one").unwrap();
        assert_eq!(config.paths.data_dir, first);
        assert_eq!(values.get("vignette"), None);
        assert_eq!(values.get("panel_scale").map(String::as_str), Some("125%"));
        assert_eq!(fs::read(save.join("data")).unwrap(), b"mine");
    }

    #[test]
    fn the_look_and_the_language_follow_the_player() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = two(temp.path());
        config.theme.colors.insert("accent".into(), "#3f8cff".into());
        config.language = "pl".into();
        let (config, _) = switch(temp.path(), config, "two").unwrap();
        assert!(config.theme.colors.is_empty());
        assert_eq!(config.language, "en");
        let (config, _) = switch(temp.path(), config, "one").unwrap();
        assert_eq!(config.theme.colors.get("accent").map(String::as_str), Some("#3f8cff"));
        assert_eq!(config.language, "pl");
        // The third player's folder stands beside the second's, not inside it.
        let (mut config, _) = switch(temp.path(), config, "two").unwrap();
        let second = config.paths.data_dir.clone();
        config.players.remove(0);
        config.players.push(Player { id: "three".into(), ..Player::default() });
        let (config, _) = switch(temp.path(), config, "three").unwrap();
        assert_eq!(config.paths.data_dir.parent(), second.parent());
    }

    #[test]
    fn names_and_ids_are_checked() {
        let temp = tempfile::tempdir().unwrap();
        let check = |change: fn(&mut Config)| {
            let mut config = two(temp.path());
            change(&mut config);
            validate(&config).is_ok()
        };
        assert!(check(|_| {}));
        assert!(check(|c| c.players[0].name = "Żółta Łódź".into()));
        assert!(!check(|c| c.players[0].name = " ".into()));
        assert!(!check(|c| c.players[0].name = "x".repeat(16)));
        assert!(!check(|c| c.players[0].name = "a\nb".into()));
        assert!(!check(|c| c.players[0].id = "../x".into()));
        assert!(!check(|c| c.players[1].id = "one".into()));
        assert!(!check(|c| c.active_player = "gone".into()));
        assert!(!check(|c| c.players[0].overlay_color = "red".into()));
        assert!(picture_path(temp.path(), "one", "../../x").is_err());
    }

    #[test]
    fn a_session_adds_time_and_averages_the_frame_rate() {
        let temp = tempfile::tempdir().unwrap();
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mut session = Session::start(temp.path(), "one", Kind::Play, false, start).unwrap();
        for (fps, draws) in [("60.0", 10), ("30.0", 3017), ("20.0", 3288)] {
            session.line(&format!("2026-12-26T16:53:35.213877Z  INFO larp_gpu::host: {fps} fps, 31.4 ms/frame (4.7 ms preparing: copies 0.1 ms 0.3 MB; 2.2 ms on the GPU; 0.1 ms copying back 0.0 MB), {draws} draws/frame; dropped per frame: 0"));
        }
        session.line("INFO larp_gpu::frame: frame interval: configured base fps cap fps=Some(60)");
        assert!(!session.observe(at(20), &Ok(None)));
        assert!(!session.observe(at(50), &Ok(None)));
        assert!(session.observe(at(70), &Ok(None)));
        // The PC slept for an hour.
        assert!(!session.observe(at(3670), &Ok(None)));
        assert!(session.observe(at(3680), &Ok(Some(ExitStatus::default()))));
        let path = stats_path(temp.path(), "one");
        let stats = load_stats(&path).unwrap();
        assert_eq!((stats.total_seconds, stats.last_seconds, stats.last_fps), (80, 80, 25.0));
        assert_eq!(stats.last_slow_fps, 20.0);
        let long: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(mean_and_slowest(&long), Some((50.5, 5.5)));
        assert_eq!(mean_and_slowest(&[]), None);
        assert!(stats.last_played > 0);

        let mut again = Session::start(temp.path(), "one", Kind::Play, false, start).unwrap();
        assert!(again.observe(at(5), &Ok(Some(ExitStatus::default()))));
        let stats = load_stats(&path).unwrap();
        assert_eq!((stats.total_seconds, stats.last_fps), (85, 25.0));
        assert!(Session::start(temp.path(), "one", Kind::Shaders, false, start).is_none());

        fs::write(&path, b"{").unwrap();
        assert!(Session::start(temp.path(), "one", Kind::Play, false, start).is_some());
        assert!(path.with_extension("json.bad").is_file());
    }
}
