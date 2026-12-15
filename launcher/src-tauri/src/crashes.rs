//! Hotwire's crash catcher: a report for each game crash, and the crash history.
//!
//! - **History** (`crash-reports\history.json`): every Play session, how long it ran and whether it
//!   crashed, for the crashes-per-hour figure (PortWatch's stability number) on the Tools page.
//! - **Report** (`crash-reports\<UTC time>\` and the same as a `.zip`): `summary.txt` (what happened,
//!   what to try, play time, versions, crash rate, PC Setup's findings), the part of `crashes.log`
//!   written during the session, the end of `launcher.log`, `settings.ini`, the Hotwire key file, the
//!   launcher's settings and the engine's crash dump (`dumps\hotwire-*.dmp`, see the engine's
//!   `hotwire_dump.rs`). The Windows user name in text files reads `<you>`. The newest ten reports
//!   are kept.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::config::{self, Config};

const DIR: &str = "crash-reports";
const HISTORY: &str = "history.json";
const KEEP_SESSIONS: usize = 500;
const KEEP_REPORTS: usize = 10;
/// The stability figure counts this many days back.
const STABILITY_DAYS: u64 = 30;
const LAUNCHER_LOG_LINES: usize = 500;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    /// Unix seconds.
    pub start: u64,
    pub seconds: u64,
    pub crashed: bool,
    /// The exit code as hex (crashes only).
    pub code: Option<String>,
    pub engine: String,
    /// The report's folder name (crashes only).
    pub report: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct History {
    sessions: Vec<Session>,
}

/// What the crash window shows.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashInfo {
    /// The report's folder name.
    pub id: String,
    pub dir: String,
    pub zip: Option<String>,
    pub code: Option<String>,
    pub played_seconds: u64,
    pub diagnosis: String,
    pub steps: Vec<String>,
    /// Crashes in the last hour of wall time, this one included.
    pub recent: usize,
    pub has_dump: bool,
    /// summary.txt, for "Copy summary".
    pub summary: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stability {
    pub days: u64,
    pub sessions: usize,
    pub hours: f64,
    pub crashes: usize,
    /// None until there's half an hour of play to divide by.
    pub per_hour: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportEntry {
    pub id: String,
    pub dir: String,
    pub zip: Option<String>,
    /// Unix seconds (from the folder name).
    pub time: u64,
    pub code: Option<String>,
    pub diagnosis: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub stability: Stability,
    pub reports: Vec<ReportEntry>,
    pub folder: String,
}

/* ------------------------------------------------------------ history */

pub fn dir(base: &Path) -> PathBuf {
    base.join(DIR)
}

fn read_history(base: &Path) -> History {
    fs::read_to_string(dir(base).join(HISTORY))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn record(base: &Path, session: Session) -> Result<()> {
    let mut history = read_history(base);
    history.sessions.push(session);
    let extra = history.sessions.len().saturating_sub(KEEP_SESSIONS);
    history.sessions.drain(..extra);
    fs::create_dir_all(dir(base))?;
    fs::write(dir(base).join(HISTORY), serde_json::to_string_pretty(&history)?).context("Saving the crash history")
}

pub fn stability_of(sessions: &[Session], now: u64) -> Stability {
    let since = now.saturating_sub(STABILITY_DAYS * 86_400);
    let recent: Vec<&Session> = sessions.iter().filter(|s| s.start >= since).collect();
    let hours = recent.iter().map(|s| s.seconds).sum::<u64>() as f64 / 3600.0;
    let crashes = recent.iter().filter(|s| s.crashed).count();
    Stability {
        days: STABILITY_DAYS,
        sessions: recent.len(),
        hours: (hours * 10.0).round() / 10.0,
        crashes,
        per_hour: (hours >= 0.5).then(|| ((crashes as f64 / hours) * 100.0).round() / 100.0),
    }
}

/// Crashes that ended within the last hour (wall time).
fn recent_crashes(sessions: &[Session], now: u64) -> usize {
    sessions.iter().filter(|s| s.crashed && s.start + s.seconds + 3600 >= now).count()
}

pub fn overview(base: &Path) -> Overview {
    let history = read_history(base);
    let mut reports: Vec<ReportEntry> = report_dirs(base)
        .into_iter()
        .filter_map(|(time, path)| {
            let id = path.file_name()?.to_string_lossy().into_owned();
            let session = history.sessions.iter().find(|s| s.report.as_deref() == Some(id.as_str()));
            let diagnosis = fs::read_to_string(path.join("summary.txt"))
                .ok()
                .and_then(|t| t.lines().find_map(|l| l.strip_prefix("What happened: ").map(str::to_owned)))
                .unwrap_or_default();
            let zip = path.with_extension("zip");
            Some(ReportEntry {
                dir: path.display().to_string(),
                zip: zip.is_file().then(|| zip.display().to_string()),
                time,
                code: session.and_then(|s| s.code.clone()),
                diagnosis,
                id,
            })
        })
        .collect();
    reports.sort_by(|a, b| b.time.cmp(&a.time));
    Overview { stability: stability_of(&history.sessions, now()), reports, folder: dir(base).display().to_string() }
}

/// Deletes the reports (and the history, so the figure starts over).
pub fn clear(base: &Path) -> Result<()> {
    let d = dir(base);
    if d.is_dir() {
        fs::remove_dir_all(&d).with_context(|| format!("Deleting {}", d.display()))?;
    }
    Ok(())
}

/* ------------------------------------------------------------ report */

pub struct Crash<'a> {
    pub config: &'a Config,
    pub base: &'a Path,
    pub started: SystemTime,
    pub ended: SystemTime,
    pub code: Option<i32>,
    pub diagnosis: String,
    pub engine_line: String,
}

pub fn now() -> u64 {
    secs(SystemTime::now())
}

fn secs(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `2026-12-14_19-40-05` (UTC) from unix seconds.
pub fn stamp(unix: u64) -> String {
    let (days, rest) = (unix / 86_400, unix % 86_400);
    let (y, m, d) = civil(days as i64);
    format!("{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

/// `2026-12-14 19:40:05` (UTC).
pub fn human(unix: u64) -> String {
    let s = stamp(unix);
    format!("{} {}", &s[..10], s[11..].replace('-', ":"))
}

fn unstamp(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[10] != b'_' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| text.get(r)?.parse::<i64>().ok();
    let days = days_from_civil(n(0..4)?, n(5..7)?, n(8..10)?);
    Some((days * 86_400 + n(11..13)? * 3600 + n(14..16)? * 60 + n(17..19)?) as u64)
}

/// Days since 1970-01-01 to (year, month, day) (Howard Hinnant's civil_from_days).
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Hides the Windows user name in paths: `C:\Users\Name\…` reads `C:\Users\<you>\…`.
pub fn redact(text: &str, user: Option<&str>) -> String {
    let Some(user) = user.filter(|u| u.len() > 1) else { return text.to_owned() };
    let mut out = text.to_owned();
    for sep in ['\\', '/'] {
        let needle = format!("{sep}users{sep}{}", user.to_ascii_lowercase());
        loop {
            let lower = out.to_ascii_lowercase();
            let Some(at) = lower.find(&needle) else { break };
            let end = at + needle.len();
            // Only a whole folder name.
            if lower[end..].chars().next().is_some_and(|c| c.is_alphanumeric()) {
                break;
            }
            out.replace_range(at..end, &format!("{sep}Users{sep}<you>"));
        }
    }
    out
}

pub(crate) fn user() -> Option<String> {
    std::env::var("USERNAME").ok()
}

/// The folders crashes.log can be in (as the crash reader looks).
pub(crate) fn crash_log(config: &Config, root: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if !config.paths.data_dir.as_os_str().is_empty() {
        candidates.push(config.paths.data_dir.join("7952987A").join("crashes.log"));
    }
    if let Ok(default_dir) = config::data_dir(root) {
        candidates.push(default_dir.join("7952987A").join("crashes.log"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// The entries of crashes.log written since `since` (its `unix time N, process P` headers), or,
/// with none, nothing.
pub fn crash_log_since(text: &str, since: u64) -> String {
    let mut out = String::new();
    let mut keep = false;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("unix time ") {
            keep = rest.split(',').next().and_then(|n| n.trim().parse::<u64>().ok()).is_some_and(|t| t + 5 >= since);
        }
        if keep {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

pub(crate) fn tail(text: &str, lines: usize) -> String {
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

/// What to try, after the diagnosis.
pub fn steps(recent: usize) -> Vec<String> {
    let mut out = vec!["Click Play again. Shaders that are already prepared are kept.".to_owned()];
    if recent >= 2 {
        out.push(format!(
            "It has crashed {recent} times in the last hour. For one session, try the Series S profile with Frame Generation and ray tracing off. If it stops crashing, turn them back on one at a time to find the cause."
        ));
    }
    out.push("If it keeps happening, open the report and attach the zip to your bug report.".to_owned());
    out
}

fn newest_dump(log: &Path, since: u64) -> Option<PathBuf> {
    let dir = log.parent()?.join("dumps");
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".dmp"))
        .filter_map(|e| Some((secs(e.metadata().ok()?.modified().ok()?), e.path())))
        .filter(|(t, _)| t + 5 >= since)
        .max()
        .map(|(_, p)| p)
}

fn report_dirs(base: &Path) -> Vec<(u64, PathBuf)> {
    fs::read_dir(dir(base))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| Some((unstamp(&e.file_name().to_string_lossy())?, e.path())))
        .collect()
}

fn prune(base: &Path) {
    let mut dirs = report_dirs(base);
    dirs.sort();
    let extra = dirs.len().saturating_sub(KEEP_REPORTS);
    for (_, old) in dirs.into_iter().take(extra) {
        let _ = fs::remove_dir_all(&old);
        let _ = fs::remove_file(old.with_extension("zip"));
    }
}

pub(crate) fn zip_dir(dir: &Path) -> Result<PathBuf> {
    let out = dir.with_extension("zip");
    let file = fs::File::create(&out).with_context(|| format!("Creating {}", out.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for entry in fs::read_dir(dir)?.flatten() {
        if entry.path().is_file() {
            zip.start_file(format!("{name}/{}", entry.file_name().to_string_lossy()), options)?;
            zip.write_all(&fs::read(entry.path())?)?;
        }
    }
    zip.finish()?;
    Ok(out)
}

fn format_minutes(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{} min", seconds / 60),
        _ => format!("{} h {} min", seconds / 3600, seconds / 60 % 60),
    }
}

/// Records the crashed session and writes its report.
pub fn report(crash: Crash<'_>, root: &Path, pc: Vec<String>) -> Result<CrashInfo> {
    let start = secs(crash.started);
    let played = secs(crash.ended).saturating_sub(start);
    let code = crash.code.map(|c| format!("{:#010X}", c as u32).replace("0X", "0x"));
    let id = stamp(secs(crash.ended));
    let folder = dir(crash.base).join(&id);
    fs::create_dir_all(&folder).with_context(|| format!("Creating {}", folder.display()))?;
    let user = user();
    let user = user.as_deref();
    let write_text = |name: &str, text: &str| fs::write(folder.join(name), redact(text, user));

    let mut files = vec!["summary.txt".to_owned()];
    let log = crash_log(crash.config, root);
    if let Some(log) = &log
        && let Ok(text) = fs::read_to_string(log)
    {
        let part = crash_log_since(&text, start);
        let part = if part.is_empty() { tail(&text, 80) } else { part };
        write_text("crashes.log", &part)?;
        files.push("crashes.log".into());
    }
    if let Ok(text) = fs::read_to_string(crash.base.join("logs").join("launcher.log")) {
        write_text("launcher.log", &tail(&text, LAUNCHER_LOG_LINES))?;
        files.push("launcher.log".into());
    }
    if let Ok(text) = fs::read_to_string(crate::settings::path(&crash.config.paths.data_dir)) {
        write_text("settings.ini", &text)?;
        files.push("settings.ini".into());
    }
    if let Some(keys) = crash.config.hotwire_controls_path()
        && let Ok(text) = fs::read_to_string(keys)
    {
        write_text("hotwire-controls.ini", &text)?;
        files.push("hotwire-controls.ini".into());
    }
    if let Ok(json) = serde_json::to_string_pretty(crash.config) {
        write_text("launcher-config.json", &json)?;
        files.push("launcher-config.json".into());
    }
    let dump = log.as_deref().and_then(|l| newest_dump(l, start));
    if let Some(dump) = &dump
        && fs::copy(dump, folder.join("crash.dmp")).is_ok()
    {
        files.push("crash.dmp".into());
    }

    let mut history = read_history(crash.base);
    let session = Session {
        start,
        seconds: played,
        crashed: true,
        code: code.clone(),
        engine: crash.config.engine.clone(),
        report: Some(id.clone()),
    };
    history.sessions.push(session.clone());
    let recent = recent_crashes(&history.sessions, now());
    let stability = stability_of(&history.sessions, now());
    record(crash.base, session)?;
    let steps = steps(recent);

    let mut summary = String::new();
    summary.push_str("Hotwire crash report\n\n");
    summary.push_str(&format!("When: {} UTC\n", human(secs(crash.ended))));
    summary.push_str(&format!("Played: {} before the crash\n", format_minutes(played)));
    summary.push_str(&format!("Exit code: {}\n", code.as_deref().unwrap_or("none")));
    summary.push_str(&format!("What happened: {}\n\n", crash.diagnosis));
    summary.push_str("What to try:\n");
    for (i, step) in steps.iter().enumerate() {
        summary.push_str(&format!("{}. {step}\n", i + 1));
    }
    summary.push_str(&format!(
        "\nHotwire launcher {}\nEngine: {}\n",
        crate::updater::CURRENT_VERSION,
        crash.engine_line
    ));
    summary.push_str(&format!(
        "Stability, last {} days: {} sessions, {:.1} h played, {} crashes{}\n",
        stability.days,
        stability.sessions,
        stability.hours,
        stability.crashes,
        stability.per_hour.map(|p| format!(" ({p:.2} per hour)")).unwrap_or_default()
    ));
    if !pc.is_empty() {
        summary.push_str("\nPC (from PC Setup):\n");
        for line in &pc {
            summary.push_str(&format!("- {line}\n"));
        }
    }
    summary.push_str(&format!("\nFiles: {}\n", files.join(", ")));
    if dump.is_none() {
        summary.push_str("No crash dump: the engine writes one only for crashes it catches.\n");
    }
    write_text("summary.txt", &summary)?;
    let zip = zip_dir(&folder).ok();
    prune(crash.base);
    Ok(CrashInfo {
        dir: folder.display().to_string(),
        zip: zip.map(|z| z.display().to_string()),
        code,
        played_seconds: played,
        diagnosis: crash.diagnosis,
        steps,
        recent,
        has_dump: dump.is_some(),
        summary: redact(&summary, user),
        id,
    })
}

/// Records a session that ended without a crash.
pub fn record_clean(base: &Path, engine: &str, started: SystemTime) {
    let start = secs(started);
    let _ = record(
        base,
        Session { start, seconds: now().saturating_sub(start), engine: engine.to_owned(), ..Session::default() },
    );
}

/// A short pause so the engine's crash handler can finish writing its dump.
pub fn settle() {
    std::thread::sleep(Duration::from_millis(400));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_read_back() {
        let t = 1_797_288_000; // 2026-12-14
        let s = stamp(t);
        assert_eq!(&s[..10], "2026-12-14");
        assert_eq!(unstamp(&s), Some(t));
        assert_eq!(stamp(0), "1970-01-01_00-00-00");
        assert_eq!(human(3_723), "1970-01-01 01:02:03");
        assert_eq!(unstamp("2024-02-29_23-59-59"), Some(1_709_251_199));
        assert_eq!(unstamp("history.json"), None);
    }

    #[test]
    fn the_user_name_is_hidden_only_as_a_whole_folder() {
        let text = r"C:\Users\JRad\AppData and C:/users/jrad/x and C:\Users\JRadley\y";
        let out = redact(text, Some("JRad"));
        assert_eq!(out, r"C:\Users\<you>\AppData and C:/Users/<you>/x and C:\Users\JRadley\y");
        assert_eq!(redact("nothing", None), "nothing");
    }

    #[test]
    fn crash_log_keeps_this_sessions_entries() {
        let text = "unix time 100, process 1\nold crash\nunix time 500, process 2\nlarp: unhandled exception 0xc0000005\ntitle said: boom\n";
        assert_eq!(crash_log_since(text, 498), "unix time 500, process 2\nlarp: unhandled exception 0xc0000005\ntitle said: boom\n");
        assert_eq!(crash_log_since(text, 1000), "");
    }

    #[test]
    fn crashes_per_hour_waits_for_half_an_hour_of_play() {
        let now = 10_000_000;
        let s = |start: u64, seconds: u64, crashed: bool| Session { start, seconds, crashed, ..Session::default() };
        let few = [s(now - 600, 600, true)];
        assert_eq!(stability_of(&few, now).per_hour, None);
        let many = [s(now - 9000, 3600, false), s(now - 5000, 1800, true), s(now - 40 * 86_400, 3600, true)];
        let st = stability_of(&many, now);
        assert_eq!((st.sessions, st.crashes, st.hours, st.per_hour), (2, 1, 1.5, Some(0.67)));
        assert_eq!(recent_crashes(&many, now), 1);
        assert_eq!(steps(1).len(), 2);
        assert!(steps(2)[1].contains("2 times"));
    }

    #[test]
    fn a_report_has_its_files_a_zip_and_a_history_entry() {
        let base = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let title = data.path().join("7952987A");
        fs::create_dir_all(title.join("dumps")).unwrap();
        let started = SystemTime::now() - Duration::from_secs(700);
        fs::write(title.join("crashes.log"), format!("unix time {}, process 9\nlarp: unhandled exception\n", now())).unwrap();
        fs::write(title.join("settings.ini"), "[Display]\nupscaler = quality\n").unwrap();
        fs::write(title.join("dumps").join("hotwire-1-9.dmp"), b"MDMP").unwrap();
        fs::create_dir_all(base.path().join("logs")).unwrap();
        fs::write(base.path().join("logs").join("launcher.log"), "[launcher] Play\n").unwrap();
        let mut config = Config::initial(base.path());
        config.paths.data_dir = data.path().to_owned();
        let info = report(
            Crash {
                config: &config,
                base: base.path(),
                started,
                ended: SystemTime::now(),
                code: Some(0xC000_0005_u32 as i32),
                diagnosis: "Crash (0xC0000005 access violation)".into(),
                engine_line: "hotwire-core 0.7.0".into(),
            },
            data.path(),
            vec!["GPU: RTX 4070 Ti Super".into()],
        )
        .unwrap();
        assert_eq!(info.code.as_deref(), Some("0xC0000005"));
        assert!(info.played_seconds >= 699 && info.has_dump);
        let folder = Path::new(&info.dir);
        for f in ["summary.txt", "crashes.log", "launcher.log", "settings.ini", "launcher-config.json", "crash.dmp"] {
            assert!(folder.join(f).is_file(), "{f}");
        }
        assert!(Path::new(info.zip.as_deref().unwrap()).is_file());
        assert!(info.summary.contains("What happened: Crash (0xC0000005") && info.summary.contains("11 min"));
        let ov = overview(base.path());
        assert_eq!(ov.reports.len(), 1);
        assert_eq!(ov.reports[0].diagnosis, "Crash (0xC0000005 access violation)");
        assert_eq!(ov.stability.crashes, 1);
        clear(base.path()).unwrap();
        assert!(overview(base.path()).reports.is_empty());
    }
}
