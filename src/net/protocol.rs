//! What a Host and its Players say to each other.
//!
//! Two kinds of message. Those that must arrive, and in order, go as `ToHost` and
//! `ToPlayer`: joining, who sits where. Those that are out of date a moment later
//! go as datagrams, and a lost one is simply made up for by the next. Which type a
//! message is read as follows from the way it came and which end reads it, not from
//! anything written on it.

use rand::RngExt;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::hits::{Burst, Hit, Launched, Throw};
use super::world::{Request, WorldEvent};
use crate::maps::map::MapId;
use crate::run::dev::DevMode;
use crate::run::mode::Mode;
use crate::storage::records::MapKey;
use crate::tuning::{PLAYER_NAME_MAX_CHARS, ROOM_SEATS};

/// Who a message is from or for, as the Host numbers them. The Host is `HOST`.
pub type Peer = u32;
pub const HOST: Peer = 0;

/// Which of a Run's places a Player holds, counted from the Host's, which is 0.
pub type Seat = u8;

/// What version of the wire format this game speaks. The Host refuses a Player on
/// another, and it is raised whenever the format changes (along with the ALPN).
pub const PROTOCOL: u32 = 27;

/// The build this game is, set when it is compiled: CI puts the release (the git tag without
/// its `v`, so `v0.3.0` is `0.3.0`) in `ZOMBIES_BUILD`, and a build without it is `dev`. The
/// Host refuses a Player on another build, and `dev` is only ever the same as `dev`.
pub const BUILD: &str = match option_env!("ZOMBIES_BUILD") {
    Some(build) if !build.is_empty() => build,
    _ => "dev",
};
/// The most a datagram may be, in bytes: what the real link is tried with, and under
/// what it carries. One bigger is not sent at all.
pub const DATAGRAM: usize = 1000;

#[derive(thiserror::Error, Debug)]
pub enum WireError {
    #[error("a message that could not be read: {0}")]
    Unreadable(#[from] postcard::Error),
}

pub fn encode<T: Serialize>(message: &T) -> Vec<u8> {
    // Nothing sent has a map with keys that can't be written or a length not known.
    postcard::to_stdvec(message).expect("a message that can be written")
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, WireError> {
    Ok(postcard::from_bytes(bytes)?)
}

/// Why a Host won't have a Player.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The two games don't speak the same `PROTOCOL`.
    Version,
    /// The Host is on another build (what it says it is), though a Player on it would speak the
    /// same wire.
    Build(String),
    /// The Player's copy of the Host's Shipped Map, named here, isn't the Host's version of it.
    /// Found by the Player's own game.
    Map(String),
    /// The Player has no copy of the very version of the Custom Map the Host picked, credited
    /// here. Found by the Player's own game.
    NoMap(String),
    /// The Host's copy of the Custom Map, credited here, didn't arrive whole: it was cut short, was
    /// too big, didn't hash to what the Room said, or couldn't be played.
    BadMap(String),
    /// Every Seat in the Room is taken.
    Full,
    /// The Room has a password and it wasn't the one given.
    WrongPassword,
    /// The Run has started, and the Room takes no one new.
    Started,
    /// The Host holds no Seat for the token given, or for a Player who didn't give one.
    NoSeat,
}

impl Refusal {
    /// What to tell the Player who was refused.
    pub fn reason(&self) -> String {
        match self {
            Refusal::Version => "Host is on a different version".into(),
            Refusal::Build(host) => format!("Host is on {host}, you are on {BUILD}, run update"),
            Refusal::Map(name) => format!("Your {name} differs from the Host's, run update"),
            Refusal::NoMap(map) => format!("You don't have the Host's copy of {map}, and there is nowhere here to keep it"),
            Refusal::BadMap(map) => format!("The Host's copy of {map} didn't arrive intact"),
            Refusal::Full => "Room is full".into(),
            Refusal::WrongPassword => "Wrong password".into(),
            Refusal::Started => "Run already started".into(),
            Refusal::NoSeat => "No Seat held for you".into(),
        }
    }
}

/// What a Player brings from their own Armory: the Boons and Pacts they have Unlocked, and
/// their Upgrade Tracks' Ranks and toggles. The Host draws that Player's Offers from it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Unlocks {
    /// Stable IDs of the Boons and Pacts bought in the Armory.
    pub unlocked: Vec<String>,
    pub tracks: Vec<TrackState>,
    /// The stable ID of the Kit they start the Run with; empty is Standard.
    pub kit: String,
}

/// One Upgrade Track's Ranks and whether it is switched on.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TrackState {
    /// The Track's stable ID.
    pub id: String,
    pub ranks: u32,
    pub on: bool,
}

/// The Room as every Player sees it, sent to all of them whenever it changes.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RoomView {
    /// What others type to find the Room. Empty until the lobby has given one.
    pub code: String,
    pub mode: Mode,
    pub map: RoomMap,
    /// The Host's Degrees, one per Condition in `Condition::ALL` order. Every machine's Run
    /// takes these, not its own save's.
    pub heat: [u8; 8],
    /// Who may use Cheats in the Run.
    pub dev: DevMode,
    /// Whether the Room has a password.
    pub locked: bool,
    /// Who sits in each Seat, the Host's first.
    pub seats: [Option<SeatView>; ROOM_SEATS],
}

/// The Map a Room is on, named so that another machine can find its own copy of it: by its key
/// (Map id and creator) and the hash of the version. A Host's `MapId` for a Custom Map means
/// nothing on another machine.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RoomMap {
    pub key: MapKey,
    pub name: String,
    /// The Host's `map_hash` of it: a Player whose own differs would number its Zones, windows
    /// and path nodes otherwise.
    pub hash: Option<[u8; 32]>,
}

impl RoomMap {
    /// The Host's `map`.
    pub fn of(map: MapId) -> Self {
        let key = match map.layout().file {
            Some(file) => MapKey::of(&file.map),
            None => MapKey::shipped(map),
        };
        Self { key, name: map.name().to_string(), hash: map_hash(map) }
    }
}

/// The hash of the Map File `map` is played from on this machine; `None` for a Map built into the
/// game, which the build says already.
pub fn map_hash(map: MapId) -> Option<[u8; 32]> {
    map.layout().file.map(|file| *file.hash.as_bytes())
}

impl RoomView {
    /// The Host's Heat: every Degree is worth 1. This is what the lobby lists.
    pub fn heat_total(&self) -> u8 {
        self.heat.iter().sum()
    }
}

/// One Seat's row in the Room.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SeatView {
    pub name: String,
    pub ready: bool,
    /// How far through getting the Host's Custom Map this Player is, in percent, while they lack it.
    pub fetching: Option<u8>,
}

/// The most bytes of a file one `Piece` carries: well under what the link takes in one message.
pub const PIECE: usize = 32 * 1024;

/// Which of a Map's files a `Piece` is of.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// `map.ron` itself.
    Ron,
    /// An asset, by its content hash (`AssetRef::hash`).
    Asset([u8; 32]),
}

/// A part of one file of the Map `map`, sent over the reliable stream: `bytes` are at offset `at`
/// of `total`. Whoever receives it trusts none of it: the sizes are capped, the offsets must be
/// in order, and the whole is hashed before it is used.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub map: [u8; 32],
    pub file: Wanted,
    pub total: u32,
    pub at: u32,
    pub bytes: Vec<u8>,
}

/// One Player's end-of-Run line: what the Host counted for them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Score {
    pub name: String,
    pub seat: Seat,
    pub kills: u32,
    pub headshots: u32,
    pub downs: u32,
    pub revives: u32,
    /// The Points they earned over the Run, not the balance they hold.
    pub points_earned: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum ToHost {
    /// The first thing a Player says.
    Hello {
        version: u32,
        /// The build the Player is on (`BUILD`).
        build: String,
        /// What the Host gave them when they were here before, if they were: by it
        /// they are known for who they were, and take their own Seat again.
        back: Option<u64>,
        /// Their Name, which the Host cuts to `PLAYER_NAME_MAX_CHARS`.
        name: String,
        /// The Room's password, or nothing if it has none.
        password: String,
        unlocks: Unlocks,
        /// The hash of the Custom Map the Player already holds and will play, if they know one: a
        /// Player coming back to a Run has it, and is never sent it again.
        map: Option<[u8; 32]>,
    },
    /// The Player lacks the Room's Custom Map `map` and asks for its `map.ron`.
    WantMap { map: [u8; 32] },
    /// Having `map.ron` of `map`, the Player asks for the assets (by hash) they lack.
    WantAssets { map: [u8; 32], assets: Vec<[u8; 32]> },
    /// How far the Player is through getting `map`, in percent.
    Progress { map: [u8; 32], percent: u8 },
    /// The Player holds the whole of `map`, checked.
    HaveMap { map: [u8; 32] },
    /// Ready or not. Taken back whenever the Room changes.
    Ready(bool),
    /// Their Armory has changed. Taken as no longer Ready.
    Unlocks(Unlocks),
    /// They have left the Run for good, and give up their Seat.
    LeftRun,
    /// Their bullet or Knife landed on a Zombie.
    Hit(Hit),
    /// They threw, planted or fired something the Host is to simulate.
    Launch(Throw),
    /// They used something in the world, or switched Weapon.
    Request(Request),
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum ToPlayer {
    Welcome {
        /// What to say on coming back, should the way here break (`ToHost::Hello`).
        /// Never 0.
        token: u64,
        /// The Seat the Player has for the whole Run.
        seat: Seat,
    },
    Refused(Refusal),
    /// A part of a file of the Room's Custom Map, which the Player asked for.
    Piece(Piece),
    /// The Room as it now is.
    Room(RoomView),
    /// The Host has sent this Player away.
    Kicked,
    /// The Host has left, and the Room with them.
    Closed,
    /// The Host has started the Run, with the Room as it stood.
    Start(RoomView),
    /// The Run is over: every Player is down, or the Host ended it. `won` is whether it reached its
    /// Win, which every Player keeps.
    RunOver { won: bool },
    /// How each Player did, said just before `RunOver`.
    Scoreboard(Vec<Score>),
    /// The Host is back in the Room, and the party with it.
    BackToRoom,
    /// Something was thrown, planted or fired by someone in the Run.
    Launched(Launched),
    /// Something went off.
    Burst(Burst),
    /// What the Host drew this frame that a client cannot make for itself: flashes, rings, arcs.
    Fx(Vec<super::fx::FxWire>),
    /// Something changed in the world, or in what a Player holds.
    Event(WorldEvent),
}

/// A Name as the Room has it: no control characters, at most `PLAYER_NAME_MAX_CHARS`
/// characters, and never empty.
pub fn clean_name(name: &str) -> String {
    let name: String = name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(PLAYER_NAME_MAX_CHARS)
        .collect();
    let name = name.trim().to_string();
    if name.is_empty() {
        "Player".to_string()
    } else {
        name
    }
}

/// Something nobody else could guess, for a Player to be known again by. Never 0.
pub fn token() -> u64 {
    rand::rng().random_range(1..=u64::MAX)
}

/// What the Host answers a `Hello` with: a `Welcome` into `seat` with a new token, or
/// a refusal if the Player is on another build or version.
pub fn answer(hello: &ToHost, seat: Seat) -> ToPlayer {
    let ToHost::Hello { version, build, .. } = hello else {
        return ToPlayer::Refused(Refusal::Version);
    };
    if build != BUILD {
        return ToPlayer::Refused(Refusal::Build(BUILD.into()));
    }
    if *version != PROTOCOL {
        return ToPlayer::Refused(Refusal::Version);
    }
    ToPlayer::Welcome {
        token: token(),
        seat,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_the_wire() {
        let hello = ToHost::Hello {
            version: PROTOCOL,
            build: BUILD.into(),
            back: Some(7),
            name: "Ada".into(),
            password: String::new(),
            unlocks: Unlocks::default(),
            map: None,
        };
        assert_eq!(decode::<ToHost>(&encode(&hello)).unwrap(), hello);
        let welcome = ToPlayer::Welcome { token: 9, seat: 2 };
        assert_eq!(decode::<ToPlayer>(&encode(&welcome)).unwrap(), welcome);
        assert!(decode::<ToPlayer>(&[0xff, 0xff, 0xff]).is_err());
    }

    #[test]
    fn a_name_is_cut_to_twelve_characters_and_never_empty() {
        assert_eq!(clean_name("  Ada  "), "Ada");
        assert_eq!(clean_name("abcdefghijklmnop"), "abcdefghijkl");
        assert_eq!(clean_name("é".repeat(20).as_str()).chars().count(), 12);
        assert_eq!(clean_name("a\nb"), "ab");
        assert_eq!(clean_name("   "), "Player");
    }

    #[test]
    fn each_refusal_has_its_reason() {
        assert_eq!(Refusal::Full.reason(), "Room is full");
        assert!(Refusal::Build("0.3.0".into()).reason().starts_with("Host is on 0.3.0, you are on "));
        assert!(Refusal::Build("0.3.0".into()).reason().ends_with(", run update"));
        assert_eq!(Refusal::WrongPassword.reason(), "Wrong password");
        assert_eq!(Refusal::Started.reason(), "Run already started");
    }

    fn hello_on(build: &str) -> ToHost {
        ToHost::Hello {
            version: PROTOCOL,
            build: build.into(),
            back: None,
            name: "Ada".into(),
            password: String::new(),
            unlocks: Unlocks::default(),
            map: None,
        }
    }

    #[test]
    fn a_player_on_the_hosts_build_is_welcomed() {
        assert!(matches!(answer(&hello_on(BUILD), 1), ToPlayer::Welcome { seat: 1, .. }));
    }

    #[test]
    fn a_player_on_another_build_is_refused_with_the_hosts() {
        assert_eq!(
            answer(&hello_on("9.9.9-other"), 1),
            ToPlayer::Refused(Refusal::Build(BUILD.into()))
        );
    }

    #[test]
    fn dev_matches_only_dev() {
        assert_ne!(BUILD, "9.9.9-other");
        assert!(matches!(answer(&hello_on("dev"), 1), ToPlayer::Refused(_)) == (BUILD != "dev"));
        assert!(matches!(answer(&hello_on("0.3.0"), 1), ToPlayer::Refused(Refusal::Build(_))) == (BUILD != "0.3.0"));
        assert_eq!(
            Refusal::Build("0.3.0".into()).reason().replace(BUILD, "X"),
            "Host is on 0.3.0, you are on X, run update"
        );
    }

    #[test]
    fn a_token_is_never_nothing() {
        assert!((0..1000).all(|_| token() != 0));
    }
}
