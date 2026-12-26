//! Achievements without Xbox Live. The title reports each one to the service; the request it asks
//! a token for already holds all of it. It is kept beside the saves, and what is new is shown at
//! the bottom of the picture with a sound. Nothing is ever sent.

mod names;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use larp_overlay::Notice;

const SOUNDS: [&[u8]; 3] = [
    include_bytes!("../assets/achievement-1.wav"),
    include_bytes!("../assets/achievement-2.wav"),
    include_bytes!("../assets/achievement-3.wav"),
];

/// Which of [`SOUNDS`] plays, from 1; 0 is none.
static SOUND: AtomicU32 = AtomicU32::new(1);
static VOLUME: AtomicU32 = AtomicU32::new(70);
static FILE: OnceLock<PathBuf> = OnceLock::new();
static STORE: Mutex<Option<Vec<Entry>>> = Mutex::new(None);

pub fn ask_sound(index: u32) {
    SOUND.store(index.min(SOUNDS.len() as u32), Ordering::Relaxed);
}

pub fn ask_volume(percent: u32) {
    VOLUME.store(percent.min(100), Ordering::Relaxed);
}

/// Where the player's list is kept.
pub fn open(path: PathBuf) {
    let _ = FILE.set(path);
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    id: String,
    /// Seconds since 1970; 0 while in progress.
    unlocked: u64,
    progress: u32,
}

/// The value of `"name":` in one flat JSON object, quoted or not.
fn field<'a>(object: &'a str, name: &str) -> Option<&'a str> {
    let after = object.split_once(&format!("\"{name}\""))?.1.trim_start().strip_prefix(':')?.trim_start();
    Some(match after.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"')?.0,
        None => after.split([',', '}', ']']).next()?.trim(),
    })
}

/// The flat objects of a JSON array of them.
fn objects(array: &str) -> impl Iterator<Item = &str> {
    array.split('{').skip(1).filter_map(|rest| Some(rest.split_once('}')?.0))
}

fn valid(id: &str) -> bool {
    (1..=32).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// `{"action":"progressUpdate",...,"achievements":[{"id":"34","percentComplete":"100"}]}`
fn reported(body: &str) -> Vec<(String, u32)> {
    let Some((_, list)) = body.split_once("\"achievements\"") else { return Vec::new() };
    objects(list)
        .filter_map(|o| {
            let id = field(o, "id").filter(|id| valid(id))?;
            Some((id.to_owned(), field(o, "percentComplete")?.parse::<f64>().ok()?.clamp(0.0, 100.0) as u32))
        })
        .collect()
}

fn read(text: &str) -> Vec<Entry> {
    objects(text)
        .filter_map(|o| {
            Some(Entry {
                id: field(o, "id").filter(|id| valid(id))?.to_owned(),
                unlocked: field(o, "unlocked")?.parse().ok()?,
                progress: field(o, "progress")?.parse().ok()?,
            })
        })
        .collect()
}

fn written(entries: &[Entry]) -> String {
    let rows: Vec<_> = entries
        .iter()
        .map(|e| format!("{{\"id\":\"{}\",\"unlocked\":{},\"progress\":{}}}", e.id, e.unlocked, e.progress))
        .collect();
    format!("[{}]\n", rows.join(",\n"))
}

/// Takes a report into the list: what is newly unlocked, and whether anything changed.
fn take(entries: &mut Vec<Entry>, report: Vec<(String, u32)>, now: u64) -> (Vec<String>, bool) {
    let mut new = Vec::new();
    let mut changed = false;
    for (id, percent) in report {
        let entry = match entries.iter_mut().position(|e| e.id == id) {
            Some(i) => &mut entries[i],
            None if percent == 0 => continue,
            None => {
                entries.push(Entry { id: id.clone(), unlocked: 0, progress: 0 });
                entries.last_mut().unwrap()
            }
        };
        if entry.unlocked != 0 || percent <= entry.progress {
            continue;
        }
        entry.progress = percent;
        changed = true;
        if percent == 100 {
            entry.unlocked = now.max(1);
            new.push(id);
        }
    }
    (new, changed)
}

/// A request the title is about to send to Xbox Live.
pub fn request(url: &str, body: &[u8]) {
    if !url.starts_with("https://achievements.xboxlive.com/") || !url.ends_with("/update") {
        return;
    }
    let report = reported(&String::from_utf8_lossy(body));
    let Some(path) = FILE.get() else { return };
    let mut store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let entries = store.get_or_insert_with(|| std::fs::read_to_string(path).map(|t| read(&t)).unwrap_or_default());
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (new, changed) = take(entries, report, now);
    if changed {
        // Beside the file first: a crash never leaves half a list.
        let staged = path.with_extension("json.new");
        let saved = std::fs::write(&staged, written(entries)).and_then(|()| std::fs::rename(&staged, path));
        if let Err(error) = saved {
            tracing::warn!(%error, "achievements: list not saved");
        }
    }
    drop(store);
    for id in new {
        tracing::info!(id, "achievements: unlocked");
        if let Some(show) = shower() {
            let _ = show.send(id);
        }
    }
}

fn shower() -> Option<&'static Sender<String>> {
    static SHOWER: OnceLock<Option<Sender<String>>> = OnceLock::new();
    SHOWER.get_or_init(|| {
        let (send, receive) = mpsc::channel();
        std::thread::Builder::new().name("larp-achievements".into()).spawn(move || show_all(receive)).ok()?;
        Some(send)
    }).as_ref()
}

/// One at a time. A save from before this list reports everything it has at once: that is one notice.
fn show_all(unlocked: Receiver<String>) {
    while let Ok(first) = unlocked.recv() {
        let mut waiting = vec![first];
        while !waiting.is_empty() {
            waiting.extend(unlocked.try_iter());
            let title = if waiting.len() > 2 {
                (words().2.replace("{}", &std::mem::take(&mut waiting).len().to_string()), words().1.to_owned())
            } else {
                titled(&waiting.remove(0))
            };
            show(&title.0, &title.1);
        }
    }
}

/// The two lines of one achievement: its name, and that it is unlocked with what it is worth.
fn titled(id: &str) -> (String, String) {
    let known = id.parse::<usize>().ok().and_then(|n| names::NAMES.get(n.checked_sub(1)?));
    match known {
        Some((name, 0)) => ((*name).to_owned(), words().1.to_owned()),
        Some((name, score)) => ((*name).to_owned(), format!("{}  +{score} G", words().1)),
        None => (format!("{} #{id}", words().0), words().1.to_owned()),
    }
}

fn show(title: &str, detail: &str) {
    const STEPS: u32 = 14;
    let notice = |rise: u32| Notice::Award { title: title.to_owned(), detail: detail.to_owned(), rise: rise as u8 };
    let slide = |steps: &mut dyn Iterator<Item = u32>| {
        for step in steps {
            // Fast, then slower: the rest of the way shrinks with its square.
            let left = 1.0 - step as f32 / STEPS as f32;
            larp_gpu::overlay::show_award(notice(((1.0 - left * left) * 100.0) as u32));
            std::thread::sleep(Duration::from_millis(16));
        }
    };
    play();
    slide(&mut (1..=STEPS));
    std::thread::sleep(Duration::from_millis(5200));
    slide(&mut (0..STEPS).rev());
    larp_gpu::overlay::hide_award();
    std::thread::sleep(Duration::from_millis(350));
}

/// The heading of one, what happened, and the heading of many. The overlays' own font has Latin
/// letters only, so other languages read English, and Chinese has its font.
fn words() -> (&'static str, &'static str, &'static str) {
    static WORDS: OnceLock<(&str, &str, &str)> = OnceLock::new();
    *WORDS.get_or_init(|| {
        if larp_overlay::lang::chinese() {
            return ("成就", "已解锁", "{} 项成就");
        }
        let language = std::env::var("LARP_OVERLAY_LANG").unwrap_or_default().to_ascii_lowercase();
        match language.get(..2).unwrap_or_default() {
            "pl" => ("Osiągnięcie", "Odblokowane", "Osiągnięcia: {}"),
            "de" => ("Erfolg", "Freigeschaltet", "Erfolge: {}"),
            "fr" => ("Succès", "Débloqué", "Succès : {}"),
            "es" => ("Logro", "Desbloqueado", "Logros: {}"),
            "pt" => ("Conquista", "Desbloqueada", "Conquistas: {}"),
            "it" => ("Obiettivo", "Sbloccato", "Obiettivi: {}"),
            "tr" => ("Başarım", "Kilidi açıldı", "Başarımlar: {}"),
            _ => ("Achievement", "Unlocked", "Achievements: {}"),
        }
    })
}

/// The 16-bit samples after the header, at `percent` of their level.
fn quieter(wav: &[u8], percent: u32) -> Vec<u8> {
    let mut out = wav.to_vec();
    let start = wav.windows(4).position(|w| w == b"data").map_or(wav.len(), |at| at + 8);
    for sample in out[start.min(wav.len())..].as_chunks_mut::<2>().0 {
        let v = i32::from(i16::from_le_bytes(*sample)) * percent.min(100) as i32 / 100;
        *sample = (v as i16).to_le_bytes();
    }
    out
}

fn play() {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    static PLAYING: Mutex<Vec<u8>> = Mutex::new(Vec::new());
    let (sound, volume) = (SOUND.load(Ordering::Relaxed) as usize, VOLUME.load(Ordering::Relaxed));
    let Some(wav) = sound.checked_sub(1).and_then(|i| SOUNDS.get(i)).filter(|_| volume > 0) else { return };
    let mut playing = PLAYING.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: stops the sound that reads the old samples before they are replaced; the new ones
    // stay in the static until the next call.
    unsafe {
        PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
        *playing = quieter(wav, volume);
        PlaySoundW(playing.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{"action":"progressUpdate","serviceConfigId":"0","titleId":"2039060858","userId":"1",
        "achievements":[{"id":"34","percentComplete":"100"},{"id":"7", "percentComplete":48},{"id":"../x","percentComplete":"100"}]}"#;

    #[test]
    fn a_report_is_kept_once_and_only_a_full_one_unlocks() {
        let mut list = Vec::new();
        let report = reported(BODY);
        assert_eq!(report, [("34".to_owned(), 100), ("7".to_owned(), 48)]);
        assert_eq!(take(&mut list, report.clone(), 9), (vec!["34".into()], true));
        // The title sends the same again whenever a save loads.
        assert_eq!(take(&mut list, report, 10), (vec![], false));
        assert_eq!(take(&mut list, vec![("7".into(), 20)], 10), (vec![], false));
        assert_eq!(take(&mut list, vec![("7".into(), 100)], 11), (vec!["7".into()], true));
        assert_eq!(take(&mut list, vec![("8".into(), 0)], 11), (vec![], false));
        assert_eq!(list[0].unlocked, 9);
        assert_eq!(read(&written(&list)), list);
        assert!(reported("{}").is_empty() && reported("").is_empty() && read("[{").is_empty());
    }

    #[test]
    fn numbers_have_names_and_the_whole_list_is_worth_a_thousand() {
        assert_eq!(names::NAMES.iter().map(|(_, score)| score).sum::<u32>(), 1000);
        assert_eq!(titled("34").0, "Whip It Good");
        assert!(titled("34").1.ends_with("+20 G"));
        assert_eq!(titled("54").0, "On the Spot");
        assert!(!titled("55").1.contains('G'));
        for unknown in ["0", "56", "x"] {
            assert!(titled(unknown).0.ends_with(&format!("#{unknown}")));
        }
    }

    #[test]
    fn every_sound_is_a_wave_and_the_volume_leaves_its_header() {
        for wav in SOUNDS {
            assert!(wav.starts_with(b"RIFF") && &wav[8..12] == b"WAVE");
            let start = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
            assert_eq!(quieter(wav, 100), wav);
            let half = quieter(wav, 50);
            assert_eq!(half[..start], wav[..start]);
            let peak = |b: &[u8]| b[start..].as_chunks::<2>().0.iter().map(|s| i16::from_le_bytes(*s).unsigned_abs()).max().unwrap();
            assert!(peak(&half).abs_diff(peak(wav) / 2) <= 1);
        }
    }
}
