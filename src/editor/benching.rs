//! The Bench button: runs the game's worst-case benchmark (`bench`) on the Map being edited and
//! reports its p99 frame time against the 60 fps budget.
//!
//! The bench takes over the game (it skips the menu, plays a Run and quits), so it runs as a second
//! copy of the game in its own window: the editor stays as it is, and the bench's own
//! `free_cursor` leaves the mouse free. The Map is written to a scratch folder and named by
//! `ZOMBIES_BENCH_FILE`; the child's `HOME` is scratch too, so no Run Record or setting reaches
//! the dev's own `~/.zombies`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::maps::validate;
use crate::storage::map_file::load::{self, ASSETS_DIR, MapSource};
use crate::storage::map_file::model::MapFile;

/// The frame time the bench is held to, in ms: 60 fps.
pub const BUDGET_MS: f64 = 16.6;
/// A bench that hasn't reported in this long is stopped.
const LONGEST: Duration = Duration::from_secs(15 * 60);

/// What a finished bench said.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub p99_ms: f64,
    pub mean_ms: f64,
    pub fps: f64,
    /// `ok`, or `UNTRUSTED(reasons)`: the run was disturbed and says nothing of the game's speed.
    pub verdict: String,
}

impl Report {
    pub fn trusted(&self) -> bool {
        self.verdict == "ok"
    }

    pub fn within_budget(&self) -> bool {
        self.p99_ms <= BUDGET_MS
    }

    /// The result as a sentence.
    pub fn summary(&self) -> String {
        let against = if self.within_budget() { "within" } else { "over" };
        let trust = if self.trusted() { String::new() } else { format!(" ({}: run it again)", self.verdict) };
        format!("p99 {:.2} ms, {against} the {BUDGET_MS} ms budget (mean {:.2} ms, {:.0} fps){trust}", self.p99_ms, self.mean_ms, self.fps)
    }
}

/// The value of `key=` in the bench's one-line report.
fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split_whitespace().find_map(|word| word.strip_prefix(key)?.strip_prefix('='))
}

/// Reads the bench's report line (see `bench::report`).
pub fn parse(text: &str) -> Option<Report> {
    let line = text.lines().find(|line| line.starts_with("bench map="))?;
    let number = |key: &str| field(line, key)?.parse::<f64>().ok();
    // The verdict runs to the end of the line: its reasons have spaces in them.
    let verdict = line.split_once("verdict=")?.1.trim().to_string();
    Some(Report { p99_ms: number("p99_ms")?, mean_ms: number("mean_ms")?, fps: number("fps")?, verdict })
}

/// A bench under way.
pub struct Running {
    child: Child,
    root: PathBuf,
    started: Instant,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Where the bench is, for the panel.
#[derive(Default)]
pub enum State {
    #[default]
    Idle,
    Running(Running),
    Done(Result<Report, String>),
}

impl State {
    pub fn running(&self) -> bool {
        matches!(self, State::Running(_))
    }

    /// How long the running bench has gone.
    pub fn elapsed(&self) -> Option<Duration> {
        match self {
            State::Running(run) => Some(run.started.elapsed()),
            _ => None,
        }
    }
}

/// A scratch folder of its own.
fn scratch() -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    std::env::temp_dir().join(format!("zombies-bench-{}-{nanos}", std::process::id()))
}

/// Writes `map`, with the assets it names from `assets_from`, as a Map File in `folder`.
fn write_map(map: &MapFile, assets_from: &Path, folder: &Path) -> Result<(), String> {
    load::store(folder, map).map_err(|error| error.to_string())?;
    for asset in &map.assets {
        let from = assets_from.join(ASSETS_DIR).join(asset.file_name());
        let to = folder.join(ASSETS_DIR).join(asset.file_name());
        fs::copy(&from, &to).map_err(|error| format!("couldn't copy {}: {error}", from.display()))?;
    }
    Ok(())
}

/// Starts the bench on `map`, whose assets are in `dir`. Says why not if the Map can't be played.
pub fn start(map: &MapFile, dir: &Path) -> Result<Running, String> {
    let (report, built) = validate::inspect(map, MapSource::Player, dir);
    let errors: Vec<String> = report.errors().map(ToString::to_string).collect();
    if built.is_none() || !errors.is_empty() {
        return Err(format!("the Map can't be played yet: {}", errors.join("; ")));
    }
    let root = scratch();
    let folder = root.join("map");
    let home = root.join("home");
    fs::create_dir_all(&home).map_err(|error| error.to_string())?;
    let launch = write_map(map, dir, &folder).and_then(|()| {
        let log = fs::File::create(root.join("log.txt")).map_err(|error| error.to_string())?;
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        Command::new(exe)
            .env("ZOMBIES_BENCH_FILE", &folder)
            .env("ZOMBIES_BENCH_OUT", root.join("out.txt"))
            .env("HOME", &home)
            .env("APPDATA", &home)
            .env_remove("ZOMBIES_BENCH")
            .env_remove("ZOMBIES_EDITOR")
            .env_remove("ZOMBIES_EDITOR_DRIVE")
            .env_remove("ZOMBIES_TOUR")
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone().map_err(|error| error.to_string())?))
            .stderr(Stdio::from(log))
            .spawn()
            .map_err(|error| format!("couldn't start the game to bench: {error}"))
    });
    match launch {
        Ok(child) => Ok(Running { child, root, started: Instant::now() }),
        Err(why) => {
            let _ = fs::remove_dir_all(&root);
            Err(why)
        }
    }
}

/// The end of the child's own log, for when it stopped without a report.
fn log_tail(root: &Path) -> String {
    let log = fs::read_to_string(root.join("log.txt")).unwrap_or_default();
    let lines: Vec<&str> = log.lines().filter(|line| !line.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(3)..].join(" / ")
}

/// Moves the bench on: done once the game it started has quit or reported.
pub fn poll(state: &mut State) {
    let State::Running(run) = state else { return };
    let exited = match run.child.try_wait() {
        Ok(status) => status.is_some(),
        Err(_) => true,
    };
    if !exited && run.started.elapsed() < LONGEST {
        return;
    }
    let out = fs::read_to_string(run.root.join("out.txt")).unwrap_or_default();
    let result = parse(&out).ok_or_else(|| {
        if exited { format!("the bench stopped without a report: {}", log_tail(&run.root)) } else { "the bench took too long and was stopped".to_string() }
    });
    *state = State::Done(result);
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = "bench map=Greybox round=30 frames=3600 mean_ms=9.80 fps=102.0 p50_ms=9.50 p95_ms=12.00 p99_ms=14.25 max_ms=30.10 over_16.7ms=0.4% zombies_mean=22.0 zombies_max=24 filled_s=12.0 verdict=ok";

    #[test]
    fn the_benchs_report_line_is_read() {
        let report = parse(&format!("warming up\n{LINE}\n")).unwrap();
        assert_eq!((report.p99_ms, report.mean_ms, report.fps), (14.25, 9.8, 102.0));
        assert!(report.trusted() && report.within_budget());
        assert!(report.summary().contains("p99 14.25 ms, within the 16.6 ms budget"), "{}", report.summary());
    }

    #[test]
    fn a_slow_or_disturbed_run_says_so() {
        let slow = LINE.replace("p99_ms=14.25", "p99_ms=21.50").replace("verdict=ok", "verdict=UNTRUSTED(window unfocused for 90 of 3600 frames; thermal CPU speed limit 80%)");
        let report = parse(&slow).unwrap();
        assert!(!report.within_budget() && !report.trusted());
        assert!(report.verdict.ends_with("80%)"), "the reasons with spaces in them are kept: {}", report.verdict);
        assert!(report.summary().contains("over the 16.6 ms budget") && report.summary().contains("run it again"));
    }

    #[test]
    fn what_is_not_a_report_is_not_read() {
        assert!(parse("").is_none() && parse("bench WARNING at start: cargo is busy").is_none());
        assert!(parse("bench map=X verdict=ok").is_none());
    }

    #[test]
    fn a_map_that_cant_be_played_is_not_benched() {
        let empty = MapFile::new(uuid::Uuid::from_u128(7), "Ana", "Empty");
        let why = start(&empty, Path::new("nowhere")).err().expect("an empty Map can't be played");
        assert!(why.contains("can't be played"), "{why}");
    }

    #[test]
    fn the_map_is_written_with_its_assets_for_the_bench_to_load() {
        use crate::storage::map_file::model::AssetKind;
        use crate::storage::save::tests::TempDir;
        let temp = TempDir::new("benching");
        let from = temp.0.join("from");
        let mut map = crate::editor::doc::tests::greybox().map().clone();
        let asset = load::store_asset(&from, AssetKind::Texture, "png", b"png").unwrap();
        map.thumbnail = Some(asset.hash.clone());
        map.assets.push(asset);
        let folder = temp.0.join("to");
        write_map(&map, &from, &folder).unwrap();
        assert_eq!(load::load_dir(&folder, MapSource::Player).unwrap().map, map);
    }
}
