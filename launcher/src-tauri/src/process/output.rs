use super::*;
use std::{borrow::Cow, sync::LazyLock};

const TRUNCATED: &str = " [truncated]";

// Adapted from GPL-3.0-or-later code (988fe7da and 92932246).
// Strip complete CSI controls (including SGR) only at the log boundary. Keep
// raw evidence for startup and preparation, and never consume the next line.
fn plain_logs(lines: &[Line]) -> Cow<'_, [Line]> {
    static CSI: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?:\x1b\[|\x{9b})[0-?]*[ -/]*[@-~]").unwrap());
    let mut plain = Cow::Borrowed(lines);
    for (i, line) in lines.iter().enumerate() {
        if !line.text.contains(['\x1b', '\u{9b}']) {
            continue;
        }
        // A truncated CSI could otherwise absorb the marker's opening bracket.
        let body = line.text.strip_suffix(TRUNCATED).unwrap_or(&line.text);
        if let Cow::Owned(mut text) = CSI.replace_all(body, "") {
            text.push_str(&line.text[body.len()..]);
            plain.to_mut()[i].text = text;
        }
    }
    plain
}

/// The program's name in launcher.log and the Console: `larp_gpu::host` is
/// written `scarlettgrey_gpu::host`. Module names and the `larp:` prefix only;
/// switches (`LARP_...`), file names and paths stay as they are.
fn log_name(text: &str) -> Cow<'_, str> {
    static NAME: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(^|[\s\[(])(?:larp|vodka)((?:_[a-z0-9_]+)?(?:::[a-z0-9_:]*[a-z0-9_])?:(?:\s|$))").unwrap()
    });
    NAME.replace_all(text, "${1}scarlettgrey${2}")
}

pub(super) fn read_lines(stream: impl Read, source: &'static str, output: mpsc::SyncSender<Line>) {
    let mut reader = BufReader::new(stream);
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        const LIMIT: u64 = 16 * 1024;
        match (&mut reader).take(LIMIT).read_until(b'\n', &mut bytes) {
            Ok(0) => break,
            Ok(_) => {
                if bytes.len() == LIMIT as usize && bytes.last() != Some(&b'\n') {
                    // Drain a single oversized record without parsing its suffix as evidence.
                    if reader.skip_until(b'\n').is_err() {
                        break;
                    }
                    bytes.extend_from_slice(TRUNCATED.as_bytes());
                }
                let text = String::from_utf8_lossy(&bytes)
                    .trim_end_matches(['\n', '\r'])
                    .to_owned();
                if output.send(Line { source, text }).is_err() {
                    break;
                }
            }
            Err(error) => {
                let _ = output.send(Line {
                    source,
                    text: format!("Reading process output: {error}"),
                });
                break;
            }
        }
    }
}

pub(crate) struct Output {
    pub(super) installation: crate::instance::Installation,
    pub(super) app: AppHandle,
    pub(super) log: File,
    pub(super) status: Status,
    pub(super) history: Arc<Mutex<crate::diagnostics::History>>,
    /// Whose time this run counts to.
    pub(super) player: String,
}

impl Output {
    pub(crate) fn message(&mut self, message: impl Into<String>) {
        self.status.message = message.into();
        let _ = self.app.emit("process-status", &self.status);
    }

    pub(super) fn lines(&mut self, lines: &[Line]) {
        let lines = plain_logs(lines);
        let shown: Vec<Line> = lines
            .iter()
            .map(|line| Line {
                source: if line.source == "launcher" { "scarlettgrey" } else { line.source },
                text: log_name(&line.text).into_owned(),
            })
            .collect();
        for line in &shown {
            let _ = writeln!(self.log, "[{}] {}", line.source, line.text);
        }
        let events: Vec<_> = lines
            .iter()
            .zip(&shown)
            .map(|(line, shown)| {
                crate::diagnostics::LogEvent::new(line, self.status.kind, self.status.failed)
                    .shown_as(&shown.text)
            })
            .collect();
        self.history
            .lock()
            .unwrap()
            .record(&events, self.status.crash.as_ref());
        let _ = self.app.emit("process-log", &events);
    }

    /// Writes `text` to launcher.log only (session headers, crash tails).
    pub(super) fn log_only(&mut self, text: &str) {
        for line in text.lines() {
            let _ = writeln!(self.log, "[scarlettgrey] {line}");
        }
        let _ = self.log.flush();
    }

    pub(crate) fn note(&mut self, text: impl Into<String>) {
        self.lines(&[Line {
            source: "launcher",
            text: text.into(),
        }]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> Line {
        Line {
            source: "stderr",
            text: text.into(),
        }
    }

    #[test]
    fn colored_logs_match_plain_queries_without_changing_evidence() {
        let lines = [
            line("\x1b[?25l🔎 \x1b[1;32mshader_misses\x1b[0m=\u{9b}38:5:2m0\x1b[m"),
            line("unchanged [31m"),
        ];
        let plain = plain_logs(&lines);
        assert!(plain[0].text.contains("shader_misses=0"));
        assert_eq!(plain[0].text, "🔎 shader_misses=0");
        assert_eq!(plain[0].source, "stderr");
        assert_eq!(plain[1].text, lines[1].text);
        assert!(lines[0].text.contains('\x1b'));
        assert!(matches!(plain_logs(&plain), Cow::Borrowed(_)));
    }

    #[test]
    fn log_name_changes_module_names_and_nothing_else() {
        for (from, to) in [
            ("Z  INFO larp_gpu::host: ready", "Z  INFO scarlettgrey_gpu::host: ready"),
            ("Z  INFO vodka::hooks: hook: x", "Z  INFO scarlettgrey::hooks: hook: x"),
            ("Z  INFO larp_gpu::list::thin: x", "Z  INFO scarlettgrey_gpu::list::thin: x"),
            ("larp: host GPU failure: x", "scarlettgrey: host GPU failure: x"),
        ] {
            assert_eq!(log_name(from), to);
        }
        for same in [r"C:\larp\data LARP_RT=off", "larp-image-2d.dll+0x1", r"D:\vodka: x", "a larp thing"] {
            assert_eq!(log_name(same), same);
        }
    }

    #[test]
    fn incomplete_controls_do_not_consume_neighboring_text_or_lines() {
        let lines = [
            line("a\x1b[31"),
            line("mshader_misses=0\x1b"),
            line("\x1b[12💡\x1b[0mOK"),
            line("\x1b[0mOK\x1b[31 [truncated]"),
        ];
        let plain = plain_logs(&lines);
        assert_eq!(plain[0].text, lines[0].text);
        assert_eq!(plain[1].text, lines[1].text);
        assert_eq!(plain[2].text, "\x1b[12💡OK");
        assert_eq!(plain[3].text, "OK\x1b[31 [truncated]");
    }
}
