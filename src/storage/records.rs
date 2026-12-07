//! Run Records, the Records boards and Lifetime Stats, kept in `records.ron`.
//!
//! A Run Record is written when a Run ends for this machine's Player: Game Over, quit (to the Main
//! Menu, Leave Run, or closing the window), or the Host leaving for good. It's written once per Run
//! (see [`RunRecorded`]), so a drop and Rejoin saves only the real end. A crash loses it: there are
//! no mid-Run saves.
//!
//! A Record is for a Map by its [`MapKey`], its Map id and creator (ADR 0011), so a Fork has Records
//! of its own. The hash the Run was played on is noted on the Record, not part of the key.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::{Uuid, uuid};

use crate::maps::map::MapId;
use crate::run::mode::Mode;
use crate::net::play::Scoreboard;
use crate::players::player::{LocalPlayer, Player, PlayerName, Seat, SpawnPlayers};
use crate::state::RunType;
use crate::economy::points::Points;
use crate::run::round::Round;
use crate::storage::map_file::load::MapSource;
use crate::storage::map_file::model::LineageEntry;
use crate::storage::map_file::{MapFile, MapHash, load};
use crate::storage::save::{self, SaveFile};
use crate::storage::settings::{SaveDir, Settings, SpecialType, SpecialZombies};
use crate::state::GameState;
use crate::run::stats::RunStats;
use crate::tuning::*;

mod v1;

/// The creator every Shipped Map has. It's longer than any Player's Name can be, so a Player's Map,
/// or their Fork of a Shipped one, never shares a Shipped Map's key.
pub const SHIPPED_CREATOR: &str = "The Zombies team";

/// Each Shipped Map's name and its Map id. These never change: Records saved before Map Files were
/// moved to them, and each Shipped Map File carries its own.
pub const SHIPPED_MAPS: [(&str, Uuid); 9] = [
    ("Greybox", uuid!("c34a0e6d-d934-452a-a5b5-38cf3ab5f8e9")),
    ("Quarry", uuid!("a2ac0731-4d2b-4793-b511-ec95f1b5d694")),
    ("Village", uuid!("7b05c906-d5cd-4570-a4b0-b393e82c5697")),
    ("Dam", uuid!("f76ddb27-3328-4ed5-b015-edb67062ca43")),
    ("Cove", uuid!("88d0c21b-5e12-4af8-aa7d-72f45b6ee4e7")),
    ("Polder", uuid!("b49e6df2-649f-4510-a6fd-71d78343f37b")),
    ("Sanatorium", uuid!("f85e4c73-6bb0-47b1-a9b8-fe84bfcdc02a")),
    ("Archive", uuid!("92594752-41d8-47f1-be6f-b5ccb2b82cb3")),
    ("Refinery", uuid!("23b9534c-fd62-48ae-85d7-5eef72bbddca")),
];

/// The key of the Shipped Map called `name`, if there is one.
pub fn shipped_key(name: &str) -> Option<MapKey> {
    SHIPPED_MAPS
        .iter()
        .find(|(shipped, _)| *shipped == name)
        .map(|&(_, id)| MapKey { id, creator: SHIPPED_CREATOR.to_string() })
}

/// Which Map a Record is for: its Map id and creator (ADR 0011). A Fork has its own.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MapKey {
    pub id: Uuid,
    pub creator: String,
}

impl MapKey {
    /// A Map File's key.
    pub fn of(map: &MapFile) -> Self {
        Self { id: map.id, creator: map.creator.clone() }
    }

    /// The key of one of the Maps built into the game.
    pub fn shipped(map: MapId) -> Self {
        shipped_key(map.name()).expect("every built-in Map is in SHIPPED_MAPS")
    }

    /// Whether this is a Shipped Map's board. It says nothing of which version of the Map a Run was
    /// on: whether a Run earns is [`RunMap::shipped`].
    pub fn is_shipped(&self) -> bool {
        self.creator == SHIPPED_CREATOR && SHIPPED_MAPS.iter().any(|&(_, id)| id == self.id)
    }
}

/// The Map the current (or just-ended) Run is on, set on entering Playing. Each machine builds its
/// own, in Co-op too, from the Map it is playing.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct RunMap {
    pub key: MapKey,
    pub name: String,
    /// The hash of the Map File being played. `None` for a Map built into the game.
    pub hash: Option<MapHash>,
    /// Whether it's one of the Shipped Maps as this machine has them. A layer may keep rewards to
    /// those.
    pub shipped: bool,
}

impl RunMap {
    /// A Run on `map`: against its file's key and hash if it is a Map File, or its built-in key.
    pub fn of(map: MapId) -> Self {
        match map.layout().file {
            // Only a file that came with the game is a version of a Shipped Map.
            Some(file) => Self::from_file(&file.map, file.hash, if file.source == MapSource::Shipped { std::slice::from_ref(&file.hash) } else { &[] }),
            None => Self { key: MapKey::shipped(map), name: map.name().to_string(), hash: None, shipped: true },
        }
    }

    /// A Run on a Map File with this `hash`. It's shipped only if that is the hash of one of the
    /// `shipped` Maps this build loaded: the id alone doesn't say, as a Fork or an edit keeps it.
    pub fn from_file(map: &MapFile, hash: MapHash, shipped: &[MapHash]) -> Self {
        Self { key: MapKey::of(map), name: map.name.clone(), hash: Some(hash), shipped: shipped.contains(&hash) }
    }
}

impl Default for RunMap {
    fn default() -> Self {
        Self::of(Default::default())
    }
}

/// What this machine's Map Files say of one Map.
#[derive(Debug, Clone, PartialEq)]
pub struct KnownMap {
    pub name: String,
    pub lineage: Vec<LineageEntry>,
    /// The hash of the Map as it is now.
    pub hash: MapHash,
}

/// The Maps whose files are on this machine, for the Records page.
#[derive(Resource, Debug, Default)]
pub struct KnownMaps(HashMap<MapKey, KnownMap>);

impl KnownMaps {
    /// Reads every Map File here. Where one Map is in more than one place, the Shipped one in
    /// `assets` wins, then the Player's own, then the latest received into the cache.
    pub fn load(save_dir: Option<&Path>, assets: &Path) -> Self {
        let mut known = Self::default();
        if let Some(dir) = save_dir {
            let mut cached = load::load_all(&dir.join("cache"), load::MapSource::Cache);
            cached.sort_by_key(|(dir, _)| std::fs::metadata(dir.join(load::MAP_RON)).and_then(|meta| meta.modified()).ok());
            known.add(cached);
            known.add(load::load_player_maps(dir));
        }
        known.add(load::load_shipped(assets));
        known
    }

    fn add(&mut self, maps: Vec<(std::path::PathBuf, Result<load::LoadedMap, load::MapFileError>)>) {
        for (dir, loaded) in maps {
            match loaded {
                Ok(loaded) => {
                    let known = KnownMap { name: loaded.map.name.clone(), lineage: loaded.map.lineage.clone(), hash: loaded.hash };
                    self.0.insert(MapKey::of(&loaded.map), known);
                }
                Err(err) => warn!("Couldn't load the Map in {}: {err}", dir.display()),
            }
        }
    }

    pub fn get(&self, key: &MapKey) -> Option<&KnownMap> {
        self.0.get(key)
    }
}

/// A Custom Map's heading on the Records page. A Map made by a Player with no Name shows its own.
pub fn map_heading(name: &str, creator: &str) -> String {
    if creator.is_empty() {
        name.to_string()
    } else {
        format!("{name} by {creator}")
    }
}

/// The most ancestors a Lineage line names; the rest are counted.
pub const MOST_ANCESTORS: usize = 3;

/// The ancestors a Lineage line names, parent first, and how many more there are.
pub fn ancestors(lineage: &[LineageEntry]) -> (impl Iterator<Item = &LineageEntry>, usize) {
    (lineage.iter().rev().take(MOST_ANCESTORS), lineage.len().saturating_sub(MOST_ANCESTORS))
}

/// What a Lineage line says of the ancestors it only counts.
pub fn more_line(more: usize) -> String {
    format!("…and {more} more")
}

/// The line crediting the Maps a Fork came from, its parent first, and past [`MOST_ANCESTORS`]
/// how many more. `None` for a Map that isn't a Fork.
pub fn lineage_line(lineage: &[LineageEntry]) -> Option<String> {
    let (named, more) = ancestors(lineage);
    let mut from: Vec<_> = named.map(|entry| format!("from {}", map_heading(&entry.name, &entry.creator))).collect();
    if more > 0 {
        from.push(more_line(more));
    }
    (!from.is_empty()).then(|| from.join(", "))
}

/// A Map with its creator and Lineage on one line: "Fort by Ana, from Keep by Bo".
pub fn credit_line(name: &str, creator: &str, lineage: &[LineageEntry]) -> String {
    let heading = map_heading(name, creator);
    match lineage_line(lineage) {
        Some(from) => format!("{heading}, {from}"),
        None => heading,
    }
}

/// Whether a Run Record was played on another version of its Map than the one that is `current`.
/// Not if either hash is unknown.
pub fn earlier_version(record: &RunRecord, current: Option<MapHash>) -> bool {
    matches!((record.hash, current), (Some(played), Some(current)) if played != current)
}

/// The saved summary of one finished Run.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RunRecord {
    pub map: MapKey,
    /// The Map's name when this Run was played, so a Map that's gone can still be listed.
    pub map_name: String,
    /// The hash of the Map File this Run was played on. `None` for Records from before Map Files.
    #[serde(default)]
    pub hash: Option<MapHash>,
    pub mode: Mode,
    /// When the Run ended, in whole seconds since the Unix epoch (UTC).
    pub date: u64,
    /// The Round reached.
    pub round: u32,
    /// Every kill, Paid or Unpaid.
    pub kills: u32,
    pub headshots: u32,
    pub downs: u32,
    pub points_earned: u64,
    /// Game-time survived in seconds, with the world's frozen time left out.
    pub survived_secs: f64,
    /// How many Players the Run started with: Records are kept per count. Old saves are 1.
    #[serde(default = "solo_players")]
    pub players: u8,
    /// Teammates this Player got up. Always 0 in solo.
    #[serde(default)]
    pub revives: u32,
    /// The other Players, from the Host's scoreboard. Empty in solo.
    #[serde(default)]
    pub teammates: Vec<Teammate>,
    /// Whether the Run reached its Gauntlet Win while this Player was in it. Nothing sets it until
    /// the Win exists.
    #[serde(default)]
    pub won: bool,
    /// The Host's Heat. `None` for Classic and for a Gauntlet Run at Heat 0.
    #[serde(default)]
    pub heat: Option<u32>,
    /// The Heat Conditions set, each with its Degree. Empty at Heat 0 and in old Records.
    #[serde(default)]
    pub conditions: Vec<RecordExtra>,
    /// The stable ID of the Kit the Run started with. `None` reads as the Standard Kit (every Classic
    /// Run and every Record from before Kits).
    #[serde(default)]
    pub kit: Option<String>,
    /// Elites this Player killed in the Run.
    #[serde(default)]
    pub elites_killed: u32,
    /// Lines a Mode layered on Classic adds to its Run Records, in the order it added them (see
    /// [`RecordExtras`]), then one for each Special Zombie type switched off during the Run (see
    /// [`off_extras`]). A faithful Classic Run leaves this empty.
    #[serde(default)]
    pub extras: Vec<RecordExtra>,
}

fn solo_players() -> u8 {
    1
}

/// A teammate on a Run Record: what the Host counted for them.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Teammate {
    pub name: String,
    pub seat: u8,
    pub kills: u32,
    /// 0 in Records saved before it was kept.
    #[serde(default)]
    pub headshots: u32,
    pub downs: u32,
    pub revives: u32,
    pub points_earned: u64,
}

/// How many Players the current Run started with, fixed when it begins.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunPlayers(pub u8);

impl Default for RunPlayers {
    fn default() -> Self {
        Self(1)
    }
}

/// Whether the current Run's Record is already saved, so each Run saves one.
#[derive(Resource, Default)]
pub struct RunRecorded(pub bool);

/// Whether the current Run is Tainted: a Cheat was used in it. One-way within a Run (only
/// `TaintRun` sets it, and nothing clears it but entering Playing). A Tainted Run writes no Run
/// Record, Records, Lifetime Stats, Commendation, Scrip or first-Win flag. Classic never sets it
/// itself; a layer asks with `TaintRun`, and in Co-op the Host's word reaches every machine.
#[derive(Resource, Default, Debug, PartialEq, Eq)]
pub struct RunTainted(pub bool);

/// Taints the current Run. Sent on the Host (or solo); a client hears the Host's taint instead.
#[derive(Message)]
pub struct TaintRun;

/// Saves this Player's Record now, if the Run's isn't saved yet. For a Run that ends for them
/// without leaving `Playing`: the Rejoin screen's "leave" writes it.
#[derive(Message)]
pub struct SaveRecord;

/// One extra line on a Run Record: a stable ID and a count.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RecordExtra {
    pub id: String,
    pub count: u32,
}

/// Whether the current Run has reached a Win. Classic never sets it; a Mode with a Win sets it
/// once reached, and it's copied onto the Run Record as it ends.
#[derive(Resource, Default)]
pub struct RunWon(pub bool);

/// The stable ID of the Kit the current Run started with, if a Mode layered on Classic has Kits.
/// Classic never sets it.
#[derive(Resource, Default)]
pub struct RunKit(pub Option<String>);

/// The Heat the current Run is at, and its Conditions with their Degrees. Classic never sets it.
#[derive(Resource, Default)]
pub struct RunHeatRecord {
    pub heat: Option<u32>,
    pub conditions: Vec<RecordExtra>,
}

/// Elites the current Run has killed. Classic never sets it.
#[derive(Resource, Default)]
pub struct RunElitesKilled(pub u32);

/// The current Run's extra Record lines. Classic never writes here; a Mode layered on top keeps it
/// up to date during the Run, and it's copied onto the Run Record as-is when the Run ends.
#[derive(Resource, Default)]
pub struct RecordExtras(pub Vec<RecordExtra>);

/// The Special Zombie switches of the Run so far: a type switched off at any point counts as off.
#[derive(Resource, Default)]
pub struct RunSpecialZombies(pub SpecialZombies);

/// The Record extras a Run played with Special Zombie types switched off gets: one per type off,
/// in Settings order, so a Record without Hellhounds is visibly different.
pub fn off_extras(run: &SpecialZombies) -> Vec<RecordExtra> {
    run.off()
        .map(|kind| RecordExtra {
            id: kind.off_record_id().to_string(),
            count: 1,
        })
        .collect()
}

/// The Special Zombie types a Run Record was played with switched off.
pub fn off_types(record: &RunRecord) -> Vec<SpecialType> {
    record
        .extras
        .iter()
        .filter_map(|extra| SpecialType::from_off_record_id(&extra.id))
        .collect()
}

/// How a Record extra reads on screen: "Hellhounds Off" for a switched-off type, otherwise its ID
/// and count.
pub fn extra_line(extra: &RecordExtra) -> String {
    match SpecialType::from_off_record_id(&extra.id) {
        Some(kind) => format!("{} Off", kind.label()),
        None => format!("{} x{}", extra.id, extra.count),
    }
}

/// Whether `a` ranks above (`Less`) or below (`Greater`) `b`: a Won Run first, then the higher
/// Heat, then the higher Round, then the shorter time. Classic Runs are never Won and have no
/// Heat, so they rank by Round and time alone.
pub fn rank_order(a: &RunRecord, b: &RunRecord) -> Ordering {
    b.won
        .cmp(&a.won)
        .then(b.heat.unwrap_or(0).cmp(&a.heat.unwrap_or(0)))
        .then(b.round.cmp(&a.round))
        .then(a.survived_secs.total_cmp(&b.survived_secs))
}

/// Whether two Run Records are on the same board.
fn same_board(a: &RunRecord, b: &RunRecord) -> bool {
    a.map == b.map && a.mode == b.mode && a.players == b.players
}

/// The best [`RECORDS_KEPT`] Run Records for each (Map, Mode, Player count).
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Records {
    /// Best first. Within one (Map, Mode), equal Runs keep the order they were added in.
    runs: Vec<RunRecord>,
}

impl Records {
    /// One (Map, Mode, Player count)'s Records, best first.
    pub fn board<'a>(&'a self, map: &MapKey, mode: Mode, players: u8) -> impl Iterator<Item = &'a RunRecord> + use<'a> {
        let map = map.clone();
        self.runs
            .iter()
            .filter(move |run| run.map == map && run.mode == mode && run.players == players)
    }

    /// The Custom Maps with Records on a (Mode, Player count), the most recently played first.
    pub fn custom_boards(&self, mode: Mode, players: u8) -> Vec<&MapKey> {
        let mut latest: HashMap<&MapKey, u64> = HashMap::new();
        for run in self.runs.iter().filter(|run| run.mode == mode && run.players == players && !run.map.is_shipped()) {
            let date = latest.entry(&run.map).or_default();
            *date = run.date.max(*date);
        }
        let mut boards: Vec<_> = latest.into_iter().collect();
        boards.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| (a.0.id, &a.0.creator).cmp(&(b.0.id, &b.0.creator))));
        boards.into_iter().map(|(key, _)| key).collect()
    }

    /// A Map's name as its newest Record has it.
    pub fn name_of(&self, map: &MapKey) -> Option<&str> {
        self.runs.iter().filter(|run| run.map == *map).max_by_key(|run| run.date).map(|run| run.map_name.as_str())
    }

    /// Whether showing these Records has anything to learn from the Map Files: a Custom Map's
    /// board, or a Record that notes a hash.
    pub fn needs_map_files(&self) -> bool {
        self.runs.iter().any(|run| run.hash.is_some() || !run.map.is_shipped())
    }

    /// Adds a Run Record. Returns its rank (0 = best) if it made its board, which may push that
    /// board's last Record off. A Run that ties an older one ranks below it.
    pub fn add(&mut self, record: RunRecord) -> Option<usize> {
        let at = self
            .runs
            .partition_point(|run| rank_order(run, &record) != Ordering::Greater);
        let rank = self.runs[..at]
            .iter()
            .filter(|run| same_board(run, &record))
            .count();
        if rank >= RECORDS_KEPT {
            return None;
        }
        let (map, mode, players) = (record.map.clone(), record.mode, record.players);
        self.runs.insert(at, record);
        self.keep_best(&map, mode, players);
        Some(rank)
    }

    /// Sorts the Records and trims every board, so a hand-edited file still holds a valid list.
    fn tidy(&mut self) {
        self.runs.sort_by(rank_order);
        let mut seen = Vec::new();
        for run in &self.runs {
            let board = (run.map.clone(), run.mode, run.players);
            if !seen.contains(&board) {
                seen.push(board);
            }
        }
        for (map, mode, players) in seen {
            self.keep_best(&map, mode, players);
        }
    }

    /// Drops whatever ranks below a board's last kept Record.
    fn keep_best(&mut self, map: &MapKey, mode: Mode, players: u8) {
        let mut kept = 0;
        self.runs.retain(|run| {
            if run.map != *map || run.mode != mode || run.players != players {
                return true;
            }
            kept += 1;
            kept <= RECORDS_KEPT
        });
    }
}

/// The highest Round reached on one (Map, Mode, Player count).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct BestRound {
    pub map: MapKey,
    pub mode: Mode,
    #[serde(default = "solo_players")]
    pub players: u8,
    pub round: u32,
}

/// Running totals across every Run.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct LifetimeStats {
    pub runs: u32,
    pub kills: u64,
    pub headshots: u64,
    pub downs: u64,
    pub points_earned: u64,
    pub time_played_secs: f64,
    pub best_rounds: Vec<BestRound>,
    /// Teammates this Player has got up, over every Co-op Run.
    #[serde(default)]
    pub revives: u64,
    /// Runs that reached their Gauntlet Win with this Player in them.
    #[serde(default)]
    pub wins: u32,
    /// The highest Heat a Win was had at.
    #[serde(default)]
    pub highest_heat_won: u32,
    /// Elites killed over every Run.
    #[serde(default)]
    pub elites_killed: u64,
}

impl LifetimeStats {
    /// Adds a finished Run to the totals.
    pub fn add(&mut self, record: &RunRecord) {
        self.runs = self.runs.saturating_add(1);
        self.kills = self.kills.saturating_add(record.kills.into());
        self.headshots = self.headshots.saturating_add(record.headshots.into());
        self.downs = self.downs.saturating_add(record.downs.into());
        self.points_earned = self.points_earned.saturating_add(record.points_earned);
        self.time_played_secs += record.survived_secs;
        self.revives = self.revives.saturating_add(record.revives.into());
        self.elites_killed = self.elites_killed.saturating_add(record.elites_killed.into());
        if record.won {
            self.wins = self.wins.saturating_add(1);
            self.highest_heat_won = self.highest_heat_won.max(record.heat.unwrap_or(0));
        }
        match self.best_rounds.iter_mut().find(|best| {
            best.map == record.map && best.mode == record.mode && best.players == record.players
        }) {
            Some(best) => best.round = best.round.max(record.round),
            None => self.best_rounds.push(BestRound {
                map: record.map.clone(),
                mode: record.mode,
                players: record.players,
                round: record.round,
            }),
        }
    }

    /// The highest Round reached on a (Map, Mode, Player count), if it's been played.
    pub fn best_round(&self, map: &MapKey, mode: Mode, players: u8) -> Option<u32> {
        self.best_rounds
            .iter()
            .find(|best| best.map == *map && best.mode == mode && best.players == players)
            .map(|best| best.round)
    }
}

/// `records.ron`: the Records boards and Lifetime Stats.
#[derive(Resource, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RecordsFile {
    pub version: u32,
    pub records: Records,
    pub lifetime: LifetimeStats,
}

impl Default for RecordsFile {
    fn default() -> Self {
        Self {
            version: Self::VERSION,
            records: Records::default(),
            lifetime: LifetimeStats::default(),
        }
    }
}

impl SaveFile for RecordsFile {
    const FILE_NAME: &'static str = "records.ron";
    const VERSION: u32 = 2;

    fn version(&self) -> u32 {
        self.version
    }

    /// Version 1 kept Records by the name of a built-in Map: each moves to that Shipped Map's key.
    fn migrate(text: &str) -> Option<Self> {
        v1::migrate(text)
    }
}

impl RecordsFile {
    /// Files a finished Run: Lifetime Stats always, the Records if it ranks. Returns its rank.
    pub fn add(&mut self, record: RunRecord) -> Option<usize> {
        self.lifetime.add(&record);
        self.records.add(record)
    }
}

/// The Run that just ended and its rank on the Records, for the Game Over screen.
#[derive(Resource)]
pub struct LastRun {
    pub record: RunRecord,
    pub rank: Option<usize>,
}

/// The Game Over screen's line about a Run's rank.
pub fn rank_line(rank: Option<usize>) -> String {
    match rank {
        Some(0) => "New best!".to_string(),
        Some(rank) => format!("#{} on the Records", rank + 1),
        None => format!("Outside the top {RECORDS_KEPT}"),
    }
}

/// Seconds as `m:ss`, or `h:mm:ss` from an hour up. Partial seconds are dropped.
pub fn format_time(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// Seconds since the Unix epoch as a `YYYY-MM-DD` date (UTC).
pub fn format_date(unix_secs: u64) -> String {
    // Howard Hinnant's days-to-civil, for days since 1970-01-01.
    let days = (unix_secs / 86_400) as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

pub struct RecordsPlugin;

impl Plugin for RecordsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RecordExtras>()
            .init_resource::<RunWon>()
            .init_resource::<RunKit>()
            .init_resource::<RunElitesKilled>()
            .init_resource::<RunHeatRecord>()
            .init_resource::<RunSpecialZombies>()
            .init_resource::<RunPlayers>()
            .init_resource::<RunRecorded>()
            .init_resource::<RunTainted>()
            .init_resource::<RunMap>()
            .add_systems(OnEnter(GameState::Playing), set_run_map)
            .add_message::<TaintRun>()
            .add_message::<SaveRecord>()
            .add_systems(OnEnter(GameState::Playing), |mut tainted: ResMut<RunTainted>| tainted.0 = false)
            .add_systems(Update, take_taint.run_if(on_message::<TaintRun>))
            // After the Players are spawned, so the count is the Players the Run starts with.
            .add_systems(
                OnEnter(GameState::Playing),
                (|mut recorded: ResMut<RunRecorded>,
                  mut run: ResMut<RunPlayers>,
                  players: Query<(), With<Player>>| {
                    recorded.0 = false;
                    run.0 = players.iter().count().clamp(1, 4) as u8;
                })
                .after(SpawnPlayers),
            )
            .add_systems(Startup, load_records)
            .add_systems(
                OnEnter(GameState::Playing),
                |mut extras: ResMut<RecordExtras>,
                 mut run: ResMut<RunSpecialZombies>,
                 mut won: ResMut<RunWon>,
                 mut kit: ResMut<RunKit>,
                 mut elites: ResMut<RunElitesKilled>,
                 mut heat: ResMut<RunHeatRecord>,
                 settings: Res<Settings>| {
                    extras.0.clear();
                    *heat = RunHeatRecord::default();
                    won.0 = false;
                    kit.0 = None;
                    elites.0 = 0;
                    run.0 = settings.special_zombies;
                },
            )
            .add_systems(
                Update,
                track_switches
                    .run_if(in_state(GameState::Playing))
                    .run_if(resource_changed::<Settings>),
            )
            .add_systems(OnEnter(GameState::GameOver), record_run)
            .add_systems(
                OnTransition {
                    exited: GameState::Playing,
                    entered: GameState::MainMenu,
                },
                record_run,
            )
            // Closing the window mid-Run is quitting too.
            .add_systems(
                Last,
                record_run
                    .run_if(on_message::<AppExit>)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                Update,
                record_run
                    .run_if(on_message::<SaveRecord>)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(Update, save_records.run_if(resource_changed::<RecordsFile>));
    }
}

fn load_records(mut commands: Commands, dir: Res<SaveDir>) {
    let mut file = match &dir.0 {
        Some(dir) => save::load::<RecordsFile>(dir),
        None => RecordsFile::default(),
    };
    file.records.tidy();
    commands.insert_resource(file);
}

/// Notes the Map the Run starting is on.
fn set_run_map(map: Res<MapId>, mut run: ResMut<RunMap>) {
    *run = RunMap::of(*map);
}

/// A `TaintRun` marks the Run, for good.
fn take_taint(mut asked: MessageReader<TaintRun>, mut tainted: ResMut<RunTainted>) {
    if asked.read().count() > 0 && !tainted.0 {
        tainted.0 = true;
    }
}

/// A switch turned off mid-Run (from Pause) marks the Run as played without that type.
fn track_switches(settings: Res<Settings>, mut run: ResMut<RunSpecialZombies>) {
    run.0 = run.0.and(settings.special_zombies);
}

/// Writes the ending Run's Record.
pub fn record_run(
    mut commands: Commands,
    map: Res<RunMap>,
    mode: Res<Mode>,
    round: Option<Res<Round>>,
    player: Single<(&RunStats, &Points, Option<&Seat>), With<LocalPlayer>>,
    (players, mut recorded, scoreboard, run_type): (
        Res<RunPlayers>,
        ResMut<RunRecorded>,
        Res<Scoreboard>,
        Res<RunType>,
    ),
    others: Query<(&Seat, &PlayerName, &RunStats, &Points), (With<Player>, Without<LocalPlayer>)>,
    (extras, won, kit, elites, heat): (Res<RecordExtras>, Res<RunWon>, Res<RunKit>, Res<RunElitesKilled>, Res<RunHeatRecord>),
    switches: Res<RunSpecialZombies>,
    mut file: ResMut<RecordsFile>,
    dir: Res<SaveDir>,
    tainted: Res<RunTainted>,
) {
    if std::mem::replace(&mut recorded.0, true) {
        return;
    }
    let (stats, points, seat) = *player;
    let teammates = if run_type.is_coop() {
        teammates(&scoreboard, seat, &others)
    } else {
        Vec::new()
    };
    let date = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let record = RunRecord {
        map: map.key.clone(),
        map_name: map.name.clone(),
        hash: map.hash,
        mode: *mode,
        date,
        // A client has no Round of its own to read.
        round: round.map_or(0, |round| round.number),
        kills: stats.kills,
        headshots: stats.headshots,
        downs: stats.downs,
        points_earned: points.earned,
        survived_secs: stats.survived_secs,
        players: players.0,
        revives: stats.revives,
        teammates,
        won: won.0,
        heat: heat.heat,
        conditions: heat.conditions.clone(),
        kit: kit.0.clone(),
        elites_killed: elites.0,
        extras: extras.0.iter().cloned().chain(off_extras(&switches.0)).collect(),
    };
    // A Tainted Run is shown on Game Over but writes nothing.
    let rank = if tainted.0 {
        None
    } else {
        let rank = file.add(record.clone());
        // Stored straight away as well as on change, so it lands even if the app is exiting.
        store(&file, &dir);
        rank
    };
    commands.insert_resource(LastRun { record, rank });
}

/// The other Players: the Host's end-of-Run scoreboard if it has come, otherwise (a Run that ends
/// early on the Host) the Players as they stand.
fn teammates(
    scoreboard: &Scoreboard,
    own: Option<&Seat>,
    live: &Query<(&Seat, &PlayerName, &RunStats, &Points), (With<Player>, Without<LocalPlayer>)>,
) -> Vec<Teammate> {
    if !scoreboard.0.is_empty() {
        return teammates_from(&scoreboard.0, own.copied());
    }
    let mut rows: Vec<Teammate> = live
        .iter()
        .map(|(seat, name, stats, points)| Teammate {
            name: name.0.clone(),
            seat: seat.0,
            kills: stats.kills,
            headshots: stats.headshots,
            downs: stats.downs,
            revives: stats.revives,
            points_earned: points.earned,
        })
        .collect();
    rows.sort_by_key(|row| row.seat);
    rows
}

/// The scoreboard's rows without this Player's own.
pub fn teammates_from(rows: &[crate::net::protocol::Score], own: Option<Seat>) -> Vec<Teammate> {
    rows.iter()
        .filter(|row| Some(row.seat) != own.map(|seat| seat.0))
        .map(|row| Teammate {
            name: row.name.clone(),
            seat: row.seat,
            kills: row.kills,
            headshots: row.headshots,
            downs: row.downs,
            revives: row.revives,
            points_earned: row.points_earned,
        })
        .collect()
}

fn save_records(file: Res<RecordsFile>, dir: Res<SaveDir>) {
    // Freshly loaded Records are already on disk (or defaults); only changes get written.
    if !file.is_added() {
        store(&file, &dir);
    }
}

fn store(file: &RecordsFile, dir: &SaveDir) {
    if let Some(dir) = &dir.0
        && let Err(err) = save::store(dir, file)
    {
        warn!("Couldn't save Records: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps::map::MapId;
    use crate::storage::map_file::load;
    use crate::storage::save::tests::TempDir;

    fn greybox() -> MapKey {
        MapKey::shipped(MapId::Greybox)
    }

    fn run(round: u32, survived_secs: f64) -> RunRecord {
        RunRecord {
            map: greybox(),
            map_name: "Greybox".into(),
            hash: None,
            mode: Mode::Classic,
            date: 0,
            round,
            kills: 0,
            headshots: 0,
            downs: 1,
            points_earned: 0,
            survived_secs,
            players: 1,
            revives: 0,
            teammates: Vec::new(),
            won: false,
            heat: None,
            conditions: Vec::new(),
            kit: None,
            elites_killed: 0,
            extras: Vec::new(),
        }
    }

    fn rounds(records: &Records, mode: Mode) -> Vec<(u32, f64)> {
        records
            .board(&greybox(), mode, 1)
            .map(|run| (run.round, run.survived_secs))
            .collect()
    }

    #[test]
    fn records_rank_by_round_reached() {
        let mut records = Records::default();
        records.add(run(5, 100.0));
        records.add(run(12, 900.0));
        records.add(run(8, 400.0));
        assert_eq!(
            rounds(&records, Mode::Classic),
            vec![(12, 900.0), (8, 400.0), (5, 100.0)]
        );
    }

    /// A Won Run ranks above any Run that wasn't, whatever Round either reached, then Heat
    /// ranks the Won ones, then the Round.
    /// An old Record has no Conditions, and a Heat Run's survive a save and load.
    #[test]
    fn a_records_heat_conditions_round_trip_and_old_records_read_as_none() {
        let record = RunRecord {
            heat: Some(5),
            conditions: vec![RecordExtra { id: "inflation".into(), count: 3 }, RecordExtra { id: "restless".into(), count: 2 }],
            ..run(10, 1.0)
        };
        let text = ron::to_string(&record).unwrap();
        assert_eq!(ron::from_str::<RunRecord>(&text).unwrap(), record);
        let old = text.replace("conditions:[(id:\"inflation\",count:3),(id:\"restless\",count:2)],", "");
        assert_ne!(old, text, "the field was stripped");
        let old: RunRecord = ron::from_str(&old).unwrap();
        assert!(old.conditions.is_empty());
    }

    #[test]
    fn won_runs_rank_first_then_by_heat_then_round() {
        let gauntlet = |round, won, heat| RunRecord { mode: Mode::Gauntlet, won, heat, ..run(round, 100.0) };
        let mut records = Records::default();
        records.add(gauntlet(45, false, None));
        records.add(gauntlet(30, true, None));
        records.add(gauntlet(31, true, Some(2)));
        records.add(gauntlet(38, true, None));
        let order: Vec<_> = records.board(&greybox(), Mode::Gauntlet, 1).map(|run| (run.round, run.won)).collect();
        assert_eq!(order, [(31, true), (38, true), (30, true), (45, false)]);
    }

    #[test]
    fn equal_rounds_go_to_the_shorter_time() {
        let mut records = Records::default();
        records.add(run(10, 600.0));
        assert_eq!(records.add(run(10, 550.0)), Some(0));
        assert_eq!(records.add(run(10, 700.0)), Some(2));
        assert_eq!(
            rounds(&records, Mode::Classic),
            vec![(10, 550.0), (10, 600.0), (10, 700.0)]
        );
    }

    #[test]
    fn an_exact_tie_ranks_below_the_older_run() {
        let mut records = Records::default();
        records.add(run(7, 300.0));
        assert_eq!(records.add(run(7, 300.0)), Some(1));
    }

    #[test]
    fn add_returns_the_rank_and_zero_is_the_best() {
        let mut records = Records::default();
        assert_eq!(records.add(run(3, 60.0)), Some(0));
        assert_eq!(records.add(run(2, 60.0)), Some(1));
        assert_eq!(records.add(run(4, 60.0)), Some(0));
    }

    #[test]
    fn only_the_top_ten_are_kept() {
        let mut records = Records::default();
        for round in 1..=10 {
            records.add(run(round, 0.0));
        }
        // Worse than all ten: not kept.
        assert_eq!(records.add(run(1, 5.0)), None);
        // Better than the last: kept, and Round 1 drops off.
        assert_eq!(records.add(run(6, 0.0)), Some(5));
        let board = rounds(&records, Mode::Classic);
        assert_eq!(board.len(), 10);
        assert_eq!(board.last(), Some(&(2, 0.0)));
    }

    #[test]
    fn each_map_and_mode_has_its_own_board() {
        let mut records = Records::default();
        for round in 1..=10 {
            records.add(run(round, 0.0));
        }
        let gauntlet = RunRecord {
            mode: Mode::Gauntlet,
            ..run(1, 0.0)
        };
        assert_eq!(records.add(gauntlet), Some(0));
        assert_eq!(rounds(&records, Mode::Gauntlet), vec![(1, 0.0)]);
        assert_eq!(rounds(&records, Mode::Classic).len(), 10);
    }

    #[test]
    fn a_hand_edited_list_is_sorted_and_trimmed() {
        let mut records = Records {
            runs: (1..=12).map(|round| run(round, 0.0)).collect(),
        };
        records.tidy();
        let board = rounds(&records, Mode::Classic);
        assert_eq!(board.len(), 10);
        assert_eq!(board[0], (12, 0.0));
        assert_eq!(board[9], (3, 0.0));
    }

    #[test]
    fn lifetime_stats_add_up_every_run() {
        let mut lifetime = LifetimeStats::default();
        lifetime.add(&RunRecord {
            kills: 40,
            headshots: 12,
            downs: 1,
            points_earned: 5_000,
            ..run(6, 300.5)
        });
        lifetime.add(&RunRecord {
            kills: 100,
            headshots: 30,
            downs: 2,
            points_earned: 15_000,
            ..run(11, 900.25)
        });
        assert_eq!(lifetime.runs, 2);
        assert_eq!(lifetime.kills, 140);
        assert_eq!(lifetime.headshots, 42);
        assert_eq!(lifetime.downs, 3);
        assert_eq!(lifetime.points_earned, 20_000);
        assert_eq!(lifetime.time_played_secs, 1200.75);
    }

    #[test]
    fn lifetime_keeps_the_highest_round_per_map_and_mode() {
        let mut lifetime = LifetimeStats::default();
        lifetime.add(&run(9, 0.0));
        lifetime.add(&run(4, 0.0));
        lifetime.add(&RunRecord {
            mode: Mode::Gauntlet,
            ..run(2, 0.0)
        });
        assert_eq!(lifetime.best_round(&greybox(), Mode::Classic, 1), Some(9));
        assert_eq!(lifetime.best_round(&greybox(), Mode::Gauntlet, 1), Some(2));
    }

    #[test]
    fn an_unplayed_map_and_mode_has_no_best_round() {
        assert_eq!(
            LifetimeStats::default().best_round(&greybox(), Mode::Classic, 1),
            None
        );
    }

    #[test]
    fn lifetime_totals_saturate_instead_of_wrapping() {
        let mut lifetime = LifetimeStats {
            runs: u32::MAX,
            points_earned: u64::MAX,
            ..default()
        };
        lifetime.add(&RunRecord {
            points_earned: 10,
            ..run(1, 0.0)
        });
        assert_eq!(lifetime.runs, u32::MAX);
        assert_eq!(lifetime.points_earned, u64::MAX);
    }

    #[test]
    fn every_run_counts_toward_lifetime_even_off_the_records() {
        let mut file = RecordsFile::default();
        for round in 1..=11 {
            file.add(run(round, 0.0));
        }
        assert_eq!(file.add(run(1, 0.0)), None);
        assert_eq!(file.lifetime.runs, 12);
    }

    #[test]
    fn records_round_trip_through_the_file() {
        let dir = TempDir::new("records-round-trip");
        let mut file = RecordsFile::default();
        file.add(RunRecord {
            kills: 33,
            date: 1_761_350_400,
            extras: vec![RecordExtra {
                id: "example".to_string(),
                count: 3,
            }],
            ..run(7, 432.5)
        });
        save::store(&dir.0, &file).unwrap();
        assert_eq!(save::load::<RecordsFile>(&dir.0), file);
    }

    #[test]
    fn a_record_without_extras_still_loads() {
        let text = "(version: 1, records: (runs: [(map: Greybox, mode: Classic, date: 0, round: 3, \
                    kills: 9, headshots: 2, downs: 1, points_earned: 900, survived_secs: 61.0)]), \
                    lifetime: (runs: 0, kills: 0, headshots: 0, downs: 0, points_earned: 0, \
                    time_played_secs: 0.0, best_rounds: []))";
        let file = save::parse::<RecordsFile>(text).unwrap();
        assert_eq!(file.records.board(&greybox(), Mode::Classic, 1).count(), 1);
    }

    #[test]
    fn an_old_save_loads_as_one_player_records() {
        let text = "(version: 1, records: (runs: [(map: Greybox, mode: Classic, date: 0, round: 3, \
                    kills: 9, headshots: 2, downs: 1, points_earned: 900, survived_secs: 61.0)]), \
                    lifetime: (runs: 1, kills: 9, headshots: 2, downs: 1, points_earned: 900, \
                    time_played_secs: 61.0, best_rounds: [(map: Greybox, mode: Classic, round: 3)]))";
        let file = save::parse::<RecordsFile>(text).unwrap();
        let run = file.records.board(&greybox(), Mode::Classic, 1).next().unwrap();
        assert_eq!((run.players, run.revives, run.won), (1, 0, false));
        assert!(run.teammates.is_empty());
        assert_eq!(file.records.board(&greybox(), Mode::Classic, 2).count(), 0);
        assert_eq!(file.lifetime.best_round(&greybox(), Mode::Classic, 1), Some(3));
        assert_eq!(file.lifetime.revives, 0);
    }

    #[test]
    fn an_old_record_reads_as_the_standard_kit_with_no_elites_and_new_ones_add_elites_to_lifetime() {
        let text = "(version: 1, records: (runs: [(map: Greybox, mode: Gauntlet, date: 0, round: 3, \
                    kills: 9, headshots: 2, downs: 1, points_earned: 900, survived_secs: 61.0)]), \
                    lifetime: (runs: 1, kills: 9, headshots: 2, downs: 1, points_earned: 900, \
                    time_played_secs: 61.0, best_rounds: []))";
        let file = save::parse::<RecordsFile>(text).unwrap();
        let old = file.records.board(&greybox(), Mode::Gauntlet, 1).next().unwrap();
        assert_eq!((old.kit.as_deref(), old.elites_killed), (None, 0), "no Kit reads as Standard");
        assert_eq!(file.lifetime.elites_killed, 0);

        let mut lifetime = LifetimeStats::default();
        lifetime.add(&RunRecord { kit: Some("spark".into()), elites_killed: 7, ..run(9, 0.0) });
        lifetime.add(&RunRecord { elites_killed: 5, ..run(9, 0.0) });
        assert_eq!(lifetime.elites_killed, 12);
    }

    #[test]
    fn records_split_by_player_count() {
        let mut records = Records::default();
        for round in 1..=10 {
            records.add(run(round, 0.0));
        }
        let duo = RunRecord { players: 2, ..run(1, 0.0) };
        assert_eq!(records.add(duo), Some(0), "a 2-Player Run isn't ranked against solo ones");
        assert_eq!(records.board(&greybox(), Mode::Classic, 1).count(), 10);
        assert_eq!(records.board(&greybox(), Mode::Classic, 2).count(), 1);
        assert_eq!(records.board(&greybox(), Mode::Classic, 3).count(), 0);
    }

    #[test]
    fn lifetime_best_rounds_split_by_player_count_and_revives_add_up() {
        let mut lifetime = LifetimeStats::default();
        lifetime.add(&run(9, 0.0));
        lifetime.add(&RunRecord { players: 3, revives: 4, ..run(20, 0.0) });
        lifetime.add(&RunRecord { players: 3, revives: 2, won: true, heat: Some(3), ..run(25, 0.0) });
        assert_eq!(lifetime.best_round(&greybox(), Mode::Classic, 1), Some(9));
        assert_eq!(lifetime.best_round(&greybox(), Mode::Classic, 3), Some(25));
        assert_eq!(lifetime.best_round(&greybox(), Mode::Classic, 2), None);
        assert_eq!((lifetime.revives, lifetime.wins, lifetime.highest_heat_won), (6, 1, 3));
    }

    #[test]
    fn teammates_leave_out_the_players_own_row() {
        use crate::net::protocol::Score;
        let row = |name: &str, seat: u8| Score {
            name: name.into(),
            seat,
            kills: 5,
            headshots: 3,
            downs: 1,
            revives: 2,
            points_earned: 700,
        };
        let board = [row("Host", 0), row("Ann", 1), row("Bo", 2)];
        let mine = teammates_from(&board, Some(Seat(1)));
        assert_eq!(mine.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Host", "Bo"]);
        assert_eq!(mine[0].revives, 2);
        assert_eq!(mine[0].headshots, 3);
    }

    #[test]
    fn a_run_saves_one_record_however_many_times_it_ends() {
        let mut app = App::new();
        app.insert_resource(RecordsFile::default())
            .insert_resource(SaveDir(None))
            .insert_resource(RunMap::of(MapId::Greybox))
            .insert_resource(Mode::Classic)
            .init_resource::<RecordExtras>()
            .init_resource::<RunWon>()
            .init_resource::<RunKit>()
            .init_resource::<RunElitesKilled>()
            .init_resource::<RunHeatRecord>()
            .init_resource::<RunSpecialZombies>()
            .init_resource::<RunPlayers>()
            .init_resource::<RunRecorded>()
            .init_resource::<RunTainted>()
            .init_resource::<Scoreboard>()
            .init_resource::<RunType>()
            .add_systems(Update, record_run);
        app.world_mut().spawn((LocalPlayer, Player, RunStats::default(), Points::default()));
        app.update();
        app.update();
        assert_eq!(app.world().resource::<RecordsFile>().lifetime.runs, 1);
    }

    #[test]
    fn a_tainted_run_writes_no_record_but_still_shows_its_round() {
        let mut app = App::new();
        app.insert_resource(RecordsFile::default())
            .insert_resource(SaveDir(None))
            .insert_resource(RunMap::of(MapId::Greybox))
            .insert_resource(Mode::Classic)
            .init_resource::<RecordExtras>()
            .init_resource::<RunWon>()
            .init_resource::<RunKit>()
            .init_resource::<RunElitesKilled>()
            .init_resource::<RunHeatRecord>()
            .init_resource::<RunSpecialZombies>()
            .init_resource::<RunPlayers>()
            .init_resource::<RunRecorded>()
            .init_resource::<Scoreboard>()
            .init_resource::<RunType>()
            .init_resource::<RunTainted>()
            .add_message::<TaintRun>()
            .insert_resource(Round::in_progress(7))
            .add_systems(Update, (take_taint, record_run).chain());
        app.world_mut().spawn((LocalPlayer, Player, RunStats::default(), Points::default()));
        app.world_mut().write_message(TaintRun);
        app.update();
        assert!(app.world().resource::<RunTainted>().0);
        let file = app.world().resource::<RecordsFile>();
        assert_eq!(file.lifetime.runs, 0);
        assert!(file.records.runs.is_empty());
        let last = app.world().resource::<LastRun>();
        assert_eq!(last.record.round, 7);
        assert_eq!(last.rank, None);
    }

    #[test]
    fn a_run_with_types_off_lists_them_after_the_modes_extras() {
        let switches = SpecialZombies {
            hellhounds: false,
            napalm: false,
            ..default()
        };
        assert_eq!(off_extras(&SpecialZombies::default()), [], "a faithful Run lists none");
        let mut extras = vec![RecordExtra {
            id: "boon".to_string(),
            count: 2,
        }];
        extras.extend(off_extras(&switches));
        let record = RunRecord { extras, ..run(12, 0.0) };
        assert_eq!(off_types(&record), [SpecialType::Hellhounds, SpecialType::Napalm]);
        let lines: Vec<String> = record.extras.iter().map(extra_line).collect();
        assert_eq!(lines, ["boon x2", "Hellhounds Off", "Napalm Off"]);
        assert!(off_types(&run(12, 0.0)).is_empty());
    }

    #[test]
    fn the_rank_line_calls_out_a_new_best() {
        assert_eq!(rank_line(Some(0)), "New best!");
        assert_eq!(rank_line(Some(2)), "#3 on the Records");
        assert_eq!(rank_line(None), "Outside the top 10");
    }

    #[test]
    fn times_show_minutes_and_seconds_then_hours() {
        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(65.9), "1:05");
        assert_eq!(format_time(3_599.0), "59:59");
        assert_eq!(format_time(3_725.0), "1:02:05");
    }

    #[test]
    fn dates_are_utc_calendar_days() {
        assert_eq!(format_date(0), "1970-01-01");
        assert_eq!(format_date(951_782_400), "2000-02-29");
        assert_eq!(format_date(1_761_350_400 + 86_399), "2025-10-25");
    }

    /// The frozen v1 `records.ron`. It stays as it is: a later format must still read it.
    const V1_SAMPLE: &str = include_str!("../../tests/saves/records_v1.ron");

    #[test]
    fn a_v1_save_migrates_to_shipped_keys() {
        let dir = TempDir::new("records-v1");
        std::fs::write(dir.0.join("records.ron"), V1_SAMPLE).unwrap();
        let file = save::load::<RecordsFile>(&dir.0);
        assert!(!dir.0.join("records.ron.bak").exists(), "an old save isn't a corrupt one");
        assert_eq!(file.version, 2);
        assert_eq!(file.records.runs.len(), 3);

        let refinery = MapKey::shipped(MapId::Refinery);
        assert_eq!(refinery.id.to_string(), "23b9534c-fd62-48ae-85d7-5eef72bbddca");
        assert_eq!(refinery.creator, "The Zombies team");
        let won = file.records.board(&refinery, Mode::Gauntlet, 1).next().unwrap();
        assert_eq!((won.map_name.as_str(), won.hash), ("Refinery", None));
        assert_eq!((won.date, won.round, won.kills, won.headshots, won.downs), (1_790_000_000, 31, 640, 210, 2));
        assert_eq!((won.points_earned, won.survived_secs, won.won, won.heat), (91_000, 2710.5, true, Some(2)));
        assert_eq!((won.kit.as_deref(), won.elites_killed), (Some("spark"), 14));
        assert_eq!(won.conditions, [RecordExtra { id: "inflation".into(), count: 2 }]);
        assert_eq!(won.extras, [RecordExtra { id: "hollow_points".into(), count: 2 }]);

        let classic = file.records.board(&greybox(), Mode::Classic, 1).next().unwrap();
        assert_eq!((classic.map_name.as_str(), classic.hash, classic.round), ("Greybox", None, 17));

        let cove = MapKey::shipped(MapId::Cove);
        let coop = file.records.board(&cove, Mode::Classic, 3).next().unwrap();
        assert_eq!((coop.map_name.as_str(), coop.players, coop.revives), ("Cove", 3, 4));
        let mates: Vec<_> = coop.teammates.iter().map(|mate| (mate.name.as_str(), mate.seat, mate.kills)).collect();
        assert_eq!(mates, [("Ann", 1, 120), ("Bo", 2, 98)]);

        let lifetime = &file.lifetime;
        assert_eq!((lifetime.runs, lifetime.kills, lifetime.headshots, lifetime.downs), (9, 2100, 600, 14));
        assert_eq!((lifetime.points_earned, lifetime.time_played_secs), (260_000, 9100.75));
        assert_eq!((lifetime.revives, lifetime.wins, lifetime.highest_heat_won, lifetime.elites_killed), (6, 1, 2, 20));
        assert_eq!(lifetime.best_round(&refinery, Mode::Gauntlet, 1), Some(31));
        assert_eq!(lifetime.best_round(&greybox(), Mode::Classic, 1), Some(19));
        assert_eq!(lifetime.best_round(&cove, Mode::Classic, 3), Some(12));

        // Stored as v2, it loads back the same.
        save::store(&dir.0, &file).unwrap();
        assert_eq!(save::load::<RecordsFile>(&dir.0), file);
    }

    #[test]
    fn every_v1_map_name_migrates_to_its_own_shipped_key() {
        let mut seen = Vec::new();
        for map in MapId::ALL {
            let name = map.name();
            let text = format!(
                "(version: 1, records: (runs: [(map: {name}, mode: Classic, date: 0, round: 3, kills: 9, headshots: 2, \
                 downs: 1, points_earned: 900, survived_secs: 61.0)]), lifetime: (runs: 1, kills: 9, headshots: 2, \
                 downs: 1, points_earned: 900, time_played_secs: 61.0, best_rounds: [(map: {name}, mode: Classic, round: 3)]))"
            );
            let file = save::parse::<RecordsFile>(&text).unwrap();
            let key = MapKey::shipped(map);
            assert_eq!(file.records.board(&key, Mode::Classic, 1).count(), 1, "{name}");
            assert_eq!(file.lifetime.best_round(&key, Mode::Classic, 1), Some(3), "{name}");
            assert!(!seen.contains(&key.id), "{name} shares its id");
            seen.push(key.id);
        }
        assert_eq!(seen.len(), SHIPPED_MAPS.len());
        assert!(SHIPPED_CREATOR.chars().count() > PLAYER_NAME_MAX_CHARS, "no Player's Name can be the Shipped creator");
    }

    #[test]
    fn an_unknown_version_is_not_migrated() {
        let text = V1_SAMPLE.replace("version: 1,", "version: 3,");
        assert_eq!(save::parse::<RecordsFile>(&text), None);
    }

    /// Each Shipped Map File, as they are ported, carries the id its v1 Records were moved to.
    #[test]
    fn shipped_map_files_match_the_shipped_table() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for (dir, loaded) in load::load_shipped(&assets) {
            let loaded = loaded.unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
            let key = shipped_key(&loaded.map.name).unwrap_or_else(|| panic!("{} isn't in SHIPPED_MAPS", loaded.map.name));
            assert_eq!(MapKey::of(&loaded.map), key);
        }
    }

    fn custom(creator: &str, name: &str) -> MapFile {
        MapFile::new(uuid::Uuid::from_u128(7), creator, name)
    }

    fn hash(text: &str) -> MapHash {
        MapHash::of_bytes(text.as_bytes())
    }

    /// `file` after a solo Run to `round` on `map` has ended.
    fn after_a_run(file: RecordsFile, map: RunMap, round: u32) -> RecordsFile {
        let mut app = App::new();
        app.insert_resource(file)
            .insert_resource(SaveDir(None))
            .insert_resource(map)
            .insert_resource(Mode::Classic)
            .insert_resource(Round::in_progress(round))
            .init_resource::<RecordExtras>()
            .init_resource::<RunWon>()
            .init_resource::<RunKit>()
            .init_resource::<RunElitesKilled>()
            .init_resource::<RunHeatRecord>()
            .init_resource::<RunSpecialZombies>()
            .init_resource::<RunPlayers>()
            .init_resource::<RunRecorded>()
            .init_resource::<RunTainted>()
            .init_resource::<Scoreboard>()
            .init_resource::<RunType>()
            .add_systems(Update, record_run);
        app.world_mut().spawn((LocalPlayer, Player, RunStats::default(), Points::default()));
        app.update();
        app.world_mut().remove_resource::<RecordsFile>().unwrap()
    }

    #[test]
    fn a_fork_starts_with_no_records() {
        let parent = custom("Ana", "Keep");
        let fork = custom("Bo", "Keep");
        assert_eq!(parent.id, fork.id, "a Fork keeps the Map id");
        let file = after_a_run(RecordsFile::default(), RunMap::from_file(&parent, hash("keep"), &[]), 9);
        let file = after_a_run(file, RunMap::of(MapId::Greybox), 5);
        let mut shipped_fork = custom("Bo", "Greybox");
        shipped_fork.id = greybox().id;

        for fork in [MapKey::of(&fork), MapKey::of(&shipped_fork)] {
            assert_eq!(file.records.board(&fork, Mode::Classic, 1).count(), 0);
            assert_eq!(file.lifetime.best_round(&fork, Mode::Classic, 1), None);
        }
        assert_eq!(file.records.board(&MapKey::of(&parent), Mode::Classic, 1).count(), 1);
        assert_eq!(file.records.board(&greybox(), Mode::Classic, 1).count(), 1);
    }

    #[test]
    fn editing_your_own_map_keeps_its_records_and_notes_each_hash() {
        let first = RunMap::from_file(&custom("Ana", "Keep"), hash("first"), &[]);
        let edited = RunMap::from_file(&custom("Ana", "Fort"), hash("edited"), &[]);
        assert_eq!(first.key, edited.key);
        let file = after_a_run(RecordsFile::default(), first, 9);
        let file = after_a_run(file, edited.clone(), 12);
        let board: Vec<_> = file
            .records
            .board(&edited.key, Mode::Classic, 1)
            .map(|run| (run.round, run.map_name.as_str(), run.hash))
            .collect();
        assert_eq!(board, [(12, "Fort", Some(hash("edited"))), (9, "Keep", Some(hash("first")))]);
        assert_eq!(file.lifetime.best_round(&edited.key, Mode::Classic, 1), Some(12));

        let dir = TempDir::new("records-hashes");
        save::store(&dir.0, &file).unwrap();
        assert_eq!(save::load::<RecordsFile>(&dir.0), file);
    }

    #[test]
    fn a_map_is_shipped_only_when_its_hash_is_a_shipped_maps() {
        let map = custom("Ana", "Keep");
        let shipped = [hash("greybox"), hash("quarry")];
        assert!(RunMap::from_file(&map, hash("quarry"), &shipped).shipped);
        assert!(!RunMap::from_file(&map, hash("edited"), &shipped).shipped);
        let today = RunMap::of(MapId::Cove);
        assert!(today.shipped);
        // Every Shipped Map is a Map File now, so a Run on one is against its file's hash.
        let file = MapId::Cove.layout().file.expect("the Cove is a Map File");
        assert_eq!((today.key, today.name.as_str(), today.hash), (MapKey::shipped(MapId::Cove), "Cove", Some(file.hash)));
    }

    #[test]
    fn entering_playing_sets_the_runs_map() {
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .insert_resource(MapId::Dam)
            .init_resource::<RunMap>()
            .add_systems(OnEnter(GameState::Playing), set_run_map);
        app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Playing);
        app.update();
        assert_eq!(*app.world().resource::<RunMap>(), RunMap::of(MapId::Dam));
    }

    #[test]
    fn custom_boards_are_those_with_records_on_the_tab_newest_first() {
        let on = |creator: &str, date, players| RunRecord {
            map: MapKey::of(&custom(creator, "Fort")),
            date,
            players,
            ..run(3, 1.0)
        };
        let mut records = Records::default();
        records.add(run(5, 1.0));
        records.add(on("Ana", 10, 1));
        records.add(on("Bo", 20, 1));
        records.add(on("Cy", 30, 2));
        let creators: Vec<_> = records.custom_boards(Mode::Classic, 1).into_iter().map(|key| key.creator.as_str()).collect();
        assert_eq!(creators, ["Bo", "Ana"]);
        assert!(records.custom_boards(Mode::Gauntlet, 1).is_empty());
    }

    #[test]
    fn a_maps_name_is_the_one_on_its_newest_record() {
        let mut records = Records::default();
        // Ranked above the newer one.
        records.add(RunRecord { map_name: "Keep".into(), date: 10, ..run(12, 1.0) });
        records.add(RunRecord { map_name: "Fort".into(), date: 20, ..run(9, 1.0) });
        assert_eq!(records.name_of(&greybox()), Some("Fort"));
        assert_eq!(records.name_of(&MapKey::of(&custom("Ana", "Hut"))), None);
    }

    #[test]
    fn a_custom_boards_heading_credits_its_creator_and_lineage() {
        assert_eq!(map_heading("Fort", "Ana"), "Fort by Ana");
        assert_eq!(map_heading("Fort", ""), "Fort");
        let entry = |name: &str, creator: &str| LineageEntry { id: uuid::Uuid::from_u128(7), creator: creator.into(), name: name.into() };
        assert_eq!(lineage_line(&[]), None);
        // The Lineage is oldest first; the line reads from the parent back.
        assert_eq!(lineage_line(&[entry("Hut", "Cy"), entry("Keep", "Bo")]).as_deref(), Some("from Keep by Bo, from Hut by Cy"));
    }

    #[test]
    fn only_a_known_hash_that_differs_is_an_earlier_version() {
        let on = |hash| RunRecord { hash, ..run(1, 1.0) };
        assert!(earlier_version(&on(Some(hash("a"))), Some(hash("b"))));
        assert!(!earlier_version(&on(Some(hash("a"))), Some(hash("a"))));
        assert!(!earlier_version(&on(None), Some(hash("b"))), "a Record from before Map Files has no tag");
        assert!(!earlier_version(&on(Some(hash("a"))), None), "the Map File isn't here");
    }

    #[test]
    fn the_lineage_line_shortens_past_three() {
        let ancestors = |count: u32| -> Vec<LineageEntry> {
            (1..=count).map(|n| LineageEntry { id: uuid::Uuid::from_u128(1), creator: format!("P{n}"), name: format!("Map {n}") }).collect()
        };
        assert_eq!(lineage_line(&[]), None);
        assert_eq!(credit_line("Fort", "Ana", &[]), "Fort by Ana");
        assert_eq!(credit_line("Fort", "Ana", &ancestors(1)), "Fort by Ana, from Map 1 by P1");
        assert_eq!(lineage_line(&ancestors(3)).unwrap(), "from Map 3 by P3, from Map 2 by P2, from Map 1 by P1");
        assert_eq!(lineage_line(&ancestors(4)).unwrap(), "from Map 4 by P4, from Map 3 by P3, from Map 2 by P2, …and 1 more");
        assert_eq!(credit_line("Fort", "Ana", &ancestors(9)), "Fort by Ana, from Map 9 by P9, from Map 8 by P8, from Map 7 by P7, …and 6 more");
    }

    #[test]
    fn known_maps_come_from_the_cache_and_the_players_own_which_wins() {
        let dir = TempDir::new("records-known-maps");
        let mut own = custom("Ana", "Fort");
        own.lineage.push(LineageEntry { id: own.id, creator: "Bo".into(), name: "Keep".into() });
        let own_hash = load::store(&load::player_map_dir(&dir.0, own.id), &own).unwrap();
        // The same Map as once received, and another Map only ever received.
        let received = |map: &MapFile| {
            let scratch = dir.0.join("scratch");
            let hash = load::store(&scratch, map).unwrap();
            load::store(&load::cache_map_dir(&dir.0, hash), map).unwrap();
            hash
        };
        received(&custom("Ana", "Fort as received"));
        let other = MapFile::new(uuid::Uuid::from_u128(8), "Cy", "Hut");
        let other_hash = received(&other);

        let known = KnownMaps::load(Some(&dir.0), &dir.0.join("no-assets"));
        let fort = known.get(&MapKey::of(&own)).unwrap();
        assert_eq!((fort.name.as_str(), fort.hash, fort.lineage.len()), ("Fort", own_hash, 1));
        assert_eq!(known.get(&MapKey::of(&other)).unwrap().hash, other_hash);
        assert_eq!(known.get(&greybox()), None);
    }
}
