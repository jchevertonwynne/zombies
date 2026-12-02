//! `records.ron` as version 1 wrote it, when a Map was one of the nine built into the game and was
//! saved by name. Frozen: it describes files already on disk, so it doesn't follow later changes.

use serde::Deserialize;

use super::{
    BestRound, LifetimeStats, MapKey, RecordExtra, Records, RecordsFile, RunRecord, Teammate, shipped_key, solo_players,
};
use crate::run::mode::Mode;
use crate::storage::save::SaveFile;

/// The Maps version 1 knew, by the names it saved.
#[derive(Deserialize, Debug, Clone, Copy)]
enum LegacyMapId {
    Greybox,
    Quarry,
    Village,
    Dam,
    Cove,
    Polder,
    Sanatorium,
    Archive,
    Refinery,
}

impl LegacyMapId {
    fn name(self) -> &'static str {
        match self {
            Self::Greybox => "Greybox",
            Self::Quarry => "Quarry",
            Self::Village => "Village",
            Self::Dam => "Dam",
            Self::Cove => "Cove",
            Self::Polder => "Polder",
            Self::Sanatorium => "Sanatorium",
            Self::Archive => "Archive",
            Self::Refinery => "Refinery",
        }
    }

    fn key(self) -> MapKey {
        shipped_key(self.name()).expect("every version 1 Map is in SHIPPED_MAPS")
    }
}

#[derive(Deserialize)]
struct File {
    version: u32,
    records: Boards,
    lifetime: Lifetime,
}

#[derive(Deserialize)]
struct Boards {
    runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Run {
    map: LegacyMapId,
    mode: Mode,
    date: u64,
    round: u32,
    kills: u32,
    headshots: u32,
    downs: u32,
    points_earned: u64,
    survived_secs: f64,
    #[serde(default = "solo_players")]
    players: u8,
    #[serde(default)]
    revives: u32,
    #[serde(default)]
    teammates: Vec<Teammate>,
    #[serde(default)]
    won: bool,
    #[serde(default)]
    heat: Option<u32>,
    #[serde(default)]
    conditions: Vec<RecordExtra>,
    #[serde(default)]
    kit: Option<String>,
    #[serde(default)]
    elites_killed: u32,
    #[serde(default)]
    extras: Vec<RecordExtra>,
}

#[derive(Deserialize)]
struct Lifetime {
    runs: u32,
    kills: u64,
    headshots: u64,
    downs: u64,
    points_earned: u64,
    time_played_secs: f64,
    best_rounds: Vec<Best>,
    #[serde(default)]
    revives: u64,
    #[serde(default)]
    wins: u32,
    #[serde(default)]
    highest_heat_won: u32,
    #[serde(default)]
    elites_killed: u64,
}

#[derive(Deserialize)]
struct Best {
    map: LegacyMapId,
    mode: Mode,
    #[serde(default = "solo_players")]
    players: u8,
    round: u32,
}

/// A version 1 file's text as this build's file, or `None` if it isn't one.
pub(super) fn migrate(text: &str) -> Option<RecordsFile> {
    let old: File = ron::from_str(text).ok().filter(|old: &File| old.version == 1)?;
    let runs = old.records.runs.into_iter().map(record).collect();
    let lifetime = old.lifetime;
    Some(RecordsFile {
        version: RecordsFile::VERSION,
        records: Records { runs },
        lifetime: LifetimeStats {
            runs: lifetime.runs,
            kills: lifetime.kills,
            headshots: lifetime.headshots,
            downs: lifetime.downs,
            points_earned: lifetime.points_earned,
            time_played_secs: lifetime.time_played_secs,
            best_rounds: lifetime
                .best_rounds
                .into_iter()
                .map(|best| BestRound { map: best.map.key(), mode: best.mode, players: best.players, round: best.round })
                .collect(),
            revives: lifetime.revives,
            wins: lifetime.wins,
            highest_heat_won: lifetime.highest_heat_won,
            elites_killed: lifetime.elites_killed,
        },
    })
}

fn record(old: Run) -> RunRecord {
    RunRecord {
        map: old.map.key(),
        map_name: old.map.name().to_string(),
        hash: None,
        mode: old.mode,
        date: old.date,
        round: old.round,
        kills: old.kills,
        headshots: old.headshots,
        downs: old.downs,
        points_earned: old.points_earned,
        survived_secs: old.survived_secs,
        players: old.players,
        revives: old.revives,
        teammates: old.teammates,
        won: old.won,
        heat: old.heat,
        conditions: old.conditions,
        kit: old.kit,
        elites_killed: old.elites_killed,
        extras: old.extras,
    }
}
