//! The Room: where a Host and its Players gather before a Run.
//!
//! `Room` is the Host's book of who sits where. `Hosting` and `Joining` are the two ends
//! of a `Link` that keep it: the Host takes Players in and tells everyone what the Room
//! looks like whenever it changes, and a joiner says Hello, then Ready and its Armory.

use super::link::{Event, Link};
use super::protocol::{
    BUILD, HOST, PROTOCOL, Peer, Piece, Refusal, RoomMap, RoomView, Seat, SeatView, ToHost, ToPlayer, Unlocks, answer,
    clean_name, decode, encode, map_hash,
};
use super::transfer::{Fetch, Sender};
use crate::maps::library;
use crate::maps::map::{MapId, custom};
use crate::storage::records::map_heading;
use bevy::log::warn;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use crate::maps::pause::Stepper;
use std::sync::atomic::{AtomicBool, Ordering};
use crate::run::dev::DevMode;
use crate::run::mode::Mode;
use crate::storage::map_file::MapHash;
use crate::storage::map_file::load::MAX_ASSETS;
use crate::tuning::*;

/// Someone in a Seat.
struct Member {
    peer: Peer,
    name: String,
    ready: bool,
    /// What they brought from their Armory.
    unlocks: Unlocks,
    /// What they come back by, should the way to the Host break during the Run. The Host's is 0.
    token: u64,
    /// The Custom Map they last said they hold whole, by hash.
    has: Option<[u8; 32]>,
    /// How far they say they are in getting the Room's Custom Map, in percent.
    percent: u8,
}

/// The Host's book of the Room: its settings and who sits in each Seat.
pub struct Room {
    code: String,
    mode: Mode,
    map: MapId,
    heat: [u8; 8],
    /// Who may use Cheats in the Run.
    dev: DevMode,
    /// Whether the lobby lists the Room, or it is found only by its code.
    listed: bool,
    /// Empty if the Room has none.
    password: String,
    /// The Run has begun, and no one new is taken.
    started: bool,
    seats: [Option<Member>; ROOM_SEATS],
}

impl Room {
    /// A Room with its Host in the first Seat. The Host is never "not Ready".
    pub fn new(name: &str, unlocks: Unlocks, mode: Mode) -> Self {
        let host = Member {
            peer: HOST,
            name: clean_name(name),
            ready: true,
            unlocks,
            token: 0,
            has: None,
            percent: 0,
        };
        let mut seats: [Option<Member>; ROOM_SEATS] = Default::default();
        seats[0] = Some(host);
        Room {
            code: String::new(),
            mode,
            map: Default::default(),
            heat: [0; 8],
            dev: DevMode::Off,
            listed: true,
            password: String::new(),
            started: false,
            seats,
        }
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn map(&self) -> MapId {
        self.map
    }

    /// The Host's Heat: every Degree is worth 1.
    pub fn heat(&self) -> u8 {
        self.heat.iter().sum()
    }

    /// The Host's Degrees, one per Condition.
    pub fn degrees(&self) -> [u8; 8] {
        self.heat
    }

    pub fn dev(&self) -> DevMode {
        self.dev
    }

    pub fn is_listed(&self) -> bool {
        self.listed
    }

    pub fn is_started(&self) -> bool {
        self.started
    }

    pub fn has_password(&self) -> bool {
        !self.password.is_empty()
    }

    pub fn host_name(&self) -> &str {
        self.seats[0].as_ref().map_or("", |host| &host.name)
    }

    /// How many Seats are taken.
    pub fn players(&self) -> usize {
        self.seats.iter().flatten().count()
    }

    /// What the Armory of whoever sits in `seat` holds.
    pub fn unlocks(&self, seat: Seat) -> Option<&Unlocks> {
        self.seats.get(seat as usize)?.as_ref().map(|m| &m.unlocks)
    }

    pub fn seat_of(&self, peer: Peer) -> Option<usize> {
        self.seats
            .iter()
            .position(|seat| seat.as_ref().is_some_and(|m| m.peer == peer))
    }

    /// The Room has told the Players it has a code.
    pub fn set_code(&mut self, code: &str) {
        self.code = code.to_string();
    }

    /// The Run has begun (or the party is back for the next).
    pub fn set_started(&mut self, started: bool) {
        self.started = started;
    }

    /// Whether the Host may Start: enough Players, every joiner Ready, and every Player with the
    /// whole of the Room's Map.
    pub fn can_start(&self) -> bool {
        self.players() >= ROOM_MIN_PLAYERS
            && !self.started
            && self.seats.iter().flatten().all(|member| member.ready)
            && self.seats.iter().flatten().all(|member| self.has_the_map(member))
    }

    /// The hash of the Room's Map if it is a Custom one, which a Player may have to get.
    fn custom_hash(&self) -> Option<[u8; 32]> {
        if self.map.is_shipped() { None } else { map_hash(self.map) }
    }

    /// Whether `member` holds the Room's Map. The Host does; a Shipped Map is on every machine of the
    /// same build (a Player whose copy differs leaves by themselves).
    fn has_the_map(&self, member: &Member) -> bool {
        member.peer == HOST || self.custom_hash().is_none_or(|hash| member.has == Some(hash))
    }

    /// A Player says they hold the whole of the Custom Map `hash`.
    pub fn set_has(&mut self, peer: Peer, hash: [u8; 32]) {
        if let Some(member) = self.seat_of(peer).and_then(|at| self.seats[at].as_mut()) {
            member.has = Some(hash);
        }
    }

    /// A Player says how far they are in getting the Custom Map `hash`, if it is the Room's.
    pub fn set_progress(&mut self, peer: Peer, hash: [u8; 32], percent: u8) {
        let current = self.custom_hash() == Some(hash);
        if let Some(member) = self.seat_of(peer).and_then(|at| self.seats[at].as_mut())
            && current
        {
            member.percent = percent.min(99);
        }
    }

    /// The Players with a Seat and a Name, in Seat order.
    pub fn seated(&self) -> Vec<(Seat, String)> {
        (0..ROOM_SEATS)
            .filter_map(|at| Some((at as Seat, self.seats[at].as_ref()?.name.clone())))
            .collect()
    }

    /// Who is away from the Host and in which Seat, in Seat order.
    pub fn remotes(&self) -> Vec<(Peer, Seat)> {
        (0..ROOM_SEATS)
            .filter_map(|at| {
                let member = self.seats[at].as_ref()?;
                (member.peer != HOST).then_some((member.peer, at as Seat))
            })
            .collect()
    }

    /// What each Player away from the Host comes back by, with their Seat.
    pub fn tokens(&self) -> Vec<(Seat, u64)> {
        (0..ROOM_SEATS)
            .filter_map(|at| {
                let member = self.seats[at].as_ref()?;
                (member.peer != HOST).then_some((at as Seat, member.token))
            })
            .collect()
    }

    /// A Player who was away has come back from a Run's drop by a new link, with a new token.
    pub fn rebind(&mut self, seat: Seat, peer: Peer, token: u64) {
        if let Some(Some(member)) = self.seats.get_mut(seat as usize) {
            member.peer = peer;
            member.token = token;
        }
    }

    /// The party is back from a Run: the Room takes new Players again, and no one is Ready.
    pub fn return_to_room(&mut self) {
        self.started = false;
        self.unready();
    }

    /// Everyone's Ready is taken back: the Room is not what they agreed to.
    fn unready(&mut self) {
        for member in self.seats.iter_mut().flatten().skip(1) {
            member.ready = false;
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if self.mode != mode {
            self.mode = mode;
            self.unready();
        }
    }

    /// A version of a Map the Map Editor is trying is never taken: it is for the editor alone.
    pub fn set_map(&mut self, map: MapId) {
        if self.map != map && !map.is_trial() {
            self.map = map;
            for member in self.seats.iter_mut().flatten() {
                member.percent = 0;
            }
            self.unready();
        }
    }

    pub fn set_heat(&mut self, heat: [u8; 8]) {
        if self.heat != heat {
            self.heat = heat;
            self.unready();
        }
    }

    pub fn set_dev(&mut self, dev: DevMode) {
        if self.dev != dev {
            self.dev = dev;
            self.unready();
        }
    }

    pub fn set_listed(&mut self, listed: bool) {
        if self.listed != listed {
            self.listed = listed;
            self.unready();
        }
    }

    pub fn set_password(&mut self, password: &str) {
        let password: String = password.chars().take(ROOM_PASSWORD_MAX_CHARS).collect();
        if self.password != password {
            self.password = password;
            self.unready();
        }
    }

    /// Takes the Host's own Armory, which the Host's Heat and Offers go by.
    pub fn set_host_unlocks(&mut self, unlocks: Unlocks) {
        if let Some(host) = self.seats[0].as_mut() {
            host.unlocks = unlocks;
        }
    }

    pub fn set_host_name(&mut self, name: &str) {
        if let Some(host) = self.seats[0].as_mut() {
            host.name = clean_name(name);
        }
    }

    /// Answers a Player's first message: a Welcome into the lowest free Seat, or the reason
    /// they are refused. Checked in the order a Player can fix them: version, Run, password,
    /// then room.
    pub fn admit(&mut self, peer: Peer, hello: &ToHost) -> ToPlayer {
        let ToHost::Hello {
            name,
            password,
            unlocks,
            map: held,
            ..
        } = hello
        else {
            return ToPlayer::Refused(Refusal::Version);
        };
        let welcome = answer(hello, 0);
        if matches!(welcome, ToPlayer::Refused(_)) {
            return welcome;
        }
        if self.started {
            return ToPlayer::Refused(Refusal::Started);
        }
        if self.has_password() && *password != self.password {
            return ToPlayer::Refused(Refusal::WrongPassword);
        }
        let Some(free) = self.seats.iter().position(Option::is_none) else {
            return ToPlayer::Refused(Refusal::Full);
        };
        let ToPlayer::Welcome { token, .. } = welcome else {
            return welcome;
        };
        self.seats[free] = Some(Member {
            peer,
            name: clean_name(name),
            ready: false,
            unlocks: unlocks.clone(),
            token,
            has: *held,
            percent: 0,
        });
        ToPlayer::Welcome {
            token,
            seat: free as Seat,
        }
    }

    /// A joiner is Ready or not. The Host is always Ready.
    pub fn set_ready(&mut self, peer: Peer, ready: bool) {
        if let Some(member) = self.seat_of(peer).and_then(|at| self.seats[at].as_mut())
            && peer != HOST
        {
            member.ready = ready;
        }
    }

    /// A joiner's Armory has changed: they are no longer Ready.
    pub fn set_unlocks(&mut self, peer: Peer, unlocks: Unlocks) {
        if let Some(member) = self.seat_of(peer).and_then(|at| self.seats[at].as_mut())
            && member.unlocks != unlocks {
                member.unlocks = unlocks;
                member.ready = peer == HOST;
            }
    }

    /// Frees whoever's Seat this was, if it was anyone's.
    pub fn remove(&mut self, peer: Peer) -> bool {
        match self.seat_of(peer) {
            Some(at) if peer != HOST => {
                self.seats[at] = None;
                true
            }
            _ => false,
        }
    }

    /// The peer in a Seat that the Host may kick: anyone but the Host.
    pub fn kickable(&self, seat: Seat) -> Option<Peer> {
        match self.seats.get(seat as usize)? {
            Some(member) if seat != 0 => Some(member.peer),
            _ => None,
        }
    }

    pub fn view(&self) -> RoomView {
        RoomView {
            code: self.code.clone(),
            mode: self.mode,
            map: RoomMap::of(self.map),
            heat: self.heat,
            dev: self.dev,
            locked: self.has_password(),
            seats: std::array::from_fn(|at| {
                self.seats[at].as_ref().map(|member| SeatView {
                    name: member.name.clone(),
                    ready: member.ready,
                    fetching: (!self.has_the_map(member)).then_some(member.percent),
                })
            }),
        }
    }
}

/// The Host's end of a Room.
pub struct Hosting<L: Link> {
    link: L,
    pub room: Room,
    /// The Room as the Players were last told it.
    told: Option<RoomView>,
    /// The Host has left, and the Players have been told.
    closed: bool,
    /// Where the Host's own and received Maps are, for sending a Custom Map from.
    save_dir: Option<PathBuf>,
    /// The Custom Map on its way to those who lack it.
    sender: Sender,
}

impl<L: Link> Hosting<L> {
    pub fn new(link: L, room: Room) -> Self {
        Hosting {
            link,
            room,
            told: None,
            closed: false,
            save_dir: None,
            sender: Sender::default(),
        }
    }

    /// Where the Host's Maps are, so that a Custom Map can be sent to a Player who lacks it.
    pub fn with_maps(mut self, save_dir: Option<PathBuf>) -> Self {
        self.save_dir = save_dir;
        self
    }

    /// What Players dial to reach this Room, once it is known.
    pub fn address(&self) -> Option<String> {
        self.link.address()
    }

    /// Takes in whatever has arrived, then tells every Player of any change to the Room.
    /// Returns what went wrong with the link itself, if anything.
    pub fn poll(&mut self) -> Option<String> {
        let mut failed = None;
        while let Some(event) = self.link.poll() {
            match event {
                Event::Message(peer, bytes) => self.hear(peer, &bytes),
                Event::Left(peer) | Event::Lost(peer) => {
                    self.room.remove(peer);
                    self.sender.forget(peer);
                }
                Event::Failed(why) => failed = Some(why),
                Event::Joined(_) | Event::Datagram(..) => {}
            }
        }
        self.send_pieces();
        self.tell();
        failed
    }

    /// Sends each Player who asked for the Room's Map the next of it.
    fn send_pieces(&mut self) {
        self.sender.keep_only(self.room.custom_hash());
        for (peer, piece) in self.sender.pump() {
            self.link.send(peer, encode(&ToPlayer::Piece(piece)));
        }
    }

    fn hear(&mut self, peer: Peer, bytes: &[u8]) {
        let Ok(message) = decode::<ToHost>(bytes) else {
            return;
        };
        match message {
            ToHost::Hello { .. } if self.room.seat_of(peer).is_some() => {}
            ToHost::Hello { .. } => {
                let answer = self.room.admit(peer, &message);
                let refused = matches!(answer, ToPlayer::Refused(_));
                self.link.send(peer, encode(&answer));
                if refused {
                    self.link.close(peer);
                } else {
                    // A new Player is sent the Room, even if it looks as it last did.
                    self.told = None;
                }
            }
            ToHost::Ready(ready) => self.room.set_ready(peer, ready),
            ToHost::WantMap { map } if self.room.seat_of(peer).is_some() => {
                let room = RoomMap::of(self.room.map);
                if !self.sender.want_map(peer, &room, map, self.save_dir.as_deref()) {
                    // The Host has lost its own copy, or the Player asks for another Map than the Room's.
                    if room.hash == Some(map) {
                        let why = Refusal::NoMap(map_heading(&room.name, &room.key.creator));
                        self.link.send(peer, encode(&ToPlayer::Refused(why)));
                        self.link.close(peer);
                        self.room.remove(peer);
                    }
                }
            }
            ToHost::WantAssets { map, assets } if self.room.seat_of(peer).is_some() => {
                self.sender.want_assets(peer, map, &assets[..assets.len().min(MAX_ASSETS)]);
            }
            ToHost::Progress { map, percent } => self.room.set_progress(peer, map, percent),
            ToHost::HaveMap { map } => self.room.set_has(peer, map),
            ToHost::WantMap { .. } | ToHost::WantAssets { .. } => {}
            ToHost::Unlocks(unlocks) => self.room.set_unlocks(peer, unlocks),
            ToHost::LeftRun | ToHost::Hit(_) | ToHost::Launch(_) | ToHost::Request(_) => {}
        }
    }

    /// Sends every Player the Room, if it differs from what they were last sent. A Player
    /// who has just been welcomed has not been sent it, and so is.
    fn tell(&mut self) {
        let view = self.room.view();
        if self.told.as_ref() == Some(&view) {
            return;
        }
        for member in self.room.seats.iter().flatten() {
            if member.peer != HOST {
                self.link
                    .send(member.peer, encode(&ToPlayer::Room(view.clone())));
            }
        }
        self.told = Some(view);
    }

    /// Changes the Room, and tells the Players if it did.
    pub fn edit(&mut self, change: impl FnOnce(&mut Room)) {
        change(&mut self.room);
        self.tell();
    }

    /// Sends the Player in `seat` away.
    pub fn kick(&mut self, seat: Seat) {
        if let Some(peer) = self.room.kickable(seat) {
            self.link.send(peer, encode(&ToPlayer::Kicked));
            self.link.close(peer);
            self.room.remove(peer);
            self.tell();
        }
    }

    /// Starts the Run if the Room may: every Player is told, and the Room is kept as it stood.
    /// Returns the link, the Room, and who is in which Seat, ready for the Run to use.
    pub fn start(mut self) -> Result<(L, Room, Vec<(Peer, Seat)>), Self> {
        if !self.room.can_start() {
            return Err(self);
        }
        self.room.set_started(true);
        let roster = self.room.remotes();
        let view = self.room.view();
        for &(peer, _) in &roster {
            self.link.send(peer, encode(&ToPlayer::Start(view.clone())));
        }
        Ok((self.link, self.room, roster))
    }

    /// The party is back from a Run: the Room is as it was, with no one Ready, and every Player
    /// still in it is told to come back.
    pub fn resume(link: L, mut room: Room) -> Self {
        room.return_to_room();
        let mut hosting = Hosting::new(link, room);
        for (peer, _) in hosting.room.remotes() {
            hosting.link.send(peer, encode(&ToPlayer::BackToRoom));
        }
        hosting.tell();
        hosting
    }

    /// The Host leaves: the Room closes, and every Player is told.
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        let peers: Vec<Peer> = self
            .room
            .seats
            .iter()
            .flatten()
            .map(|member| member.peer)
            .filter(|&peer| peer != HOST)
            .collect();
        for peer in peers {
            self.link.send(peer, encode(&ToPlayer::Closed));
            self.link.close(peer);
        }
    }
}

/// Where a joiner is in getting into a Room.
#[derive(Clone, Debug, PartialEq)]
pub enum Joined {
    /// Reaching the Host.
    Dialling,
    /// Hello is said, and the Host has not answered.
    Waiting,
    /// In a Seat.
    In { seat: Seat, view: Option<RoomView> },
    Refused(Refusal),
    Kicked,
    /// The Host has started the Run: the Seat, and the Room as it stood.
    Started { seat: Seat, view: RoomView },
    /// "Host closed the room".
    Closed,
    /// The way to the Host is gone: why.
    Lost(String),
}

impl Joined {
    /// Whether this is the end of the joiner's time in the Room.
    pub fn is_over(&self) -> bool {
        !matches!(
            self,
            Joined::Dialling | Joined::Waiting | Joined::In { .. } | Joined::Started { .. }
        )
    }
}

/// A joiner's end of a Room.
pub struct Joining<L: Link> {
    link: L,
    hello: ToHost,
    pub state: Joined,
    /// What the Host was last told this Player's Armory held.
    sent: Unlocks,
    /// What the Host gave to come back by.
    token: u64,
    /// Where this Player's own and received Maps are, if anywhere.
    save_dir: Option<PathBuf>,
    /// The Room's Map as last heard, and the `MapId` that plays this Player's copy of it.
    here: Option<(RoomMap, MapId)>,
    /// The Host's Custom Map this Player lacks, being received.
    fetch: Option<Fetch>,
    /// The Room's Custom Map, held here but not yet checked for play, being checked off the main
    /// thread (a second or so on a big one): the Map, and the flag that says the check is over.
    checking: Option<(RoomMap, Arc<AtomicBool>)>,
    /// Whether that check is done a slice of each frame (a browser has no thread to put it on)
    /// instead of on a thread of its own.
    sliced: bool,
    /// The check being done a slice at a time, if it is. A `Mutex` for its being `Sync` only.
    slicing: Option<Mutex<Stepper<()>>>,
}

/// How long the check of a Custom Map may take of one frame in a browser: about half of one at 60 Hz.
pub const CHECK_SLICE: Duration = Duration::from_millis(8);

/// Whether this Player has the Room's Map.
#[derive(Debug, PartialEq, Eq)]
enum Found {
    Here,
    /// It is being received from the Host.
    Fetching,
    /// It is here, and being checked for play.
    Checking,
}

impl<L: Link> Joining<L> {
    pub fn new(link: L, name: &str, password: &str, unlocks: Unlocks) -> Self {
        Joining {
            link,
            hello: ToHost::Hello {
                version: PROTOCOL,
                build: BUILD.into(),
                back: None,
                name: clean_name(name),
                password: password.to_string(),
                unlocks: unlocks.clone(),
                map: None,
            },
            state: Joined::Dialling,
            sent: unlocks,
            token: 0,
            save_dir: None,
            here: None,
            fetch: None,
            checking: None,
            sliced: cfg!(target_arch = "wasm32"),
            slicing: None,
        }
    }

    /// Whether the Room's Custom Map is being checked for play, off the main thread.
    pub fn is_checking(&self) -> bool {
        self.checking.is_some()
    }

    /// Looks for Custom Maps the Host picks among those kept under `save_dir`.
    pub fn with_maps(mut self, save_dir: Option<PathBuf>) -> Self {
        self.save_dir = save_dir;
        self
    }

    /// The `MapId` that plays this Player's copy of the Room's Map, once the Room has been heard.
    pub fn map(&self) -> Option<MapId> {
        self.here.as_ref().map(|&(_, map)| map)
    }

    /// Whether this machine has the very version of the Map `room` names, which it must to play it:
    /// finds it, and remembers it. If it is a Custom Map the Player lacks and there is somewhere to
    /// keep it, asks the Host for it (once). If not, why the Player is turned away. Finding a Custom
    /// Map the first time checks it, which takes a second or so, so that is done on another thread
    /// and this answers `Checking` until `poll` hears it is over.
    fn find_map(&mut self, room: &RoomMap) -> Result<Found, Refusal> {
        if self.here.as_ref().is_some_and(|(known, _)| known == room) {
            return Ok(Found::Here);
        }
        if self.fetch.as_ref().is_some_and(|fetch| fetch.room() == room) {
            return Ok(Found::Fetching);
        }
        if self.checking.as_ref().is_some_and(|(checked, _)| checked == room) {
            return Ok(Found::Checking);
        }
        // What was being received, or checked, is for a Map the Room has left.
        self.fetch = None;
        self.checking = None;
        self.slicing = None;
        let heading = || map_heading(&room.name, &room.key.creator);
        let located = if room.key.is_shipped() { None } else { library::locate(room, self.save_dir.as_deref()) };
        if let Some(loaded) = &located
            && custom::checked(loaded.hash).is_none()
        {
            let (room, save_dir) = (room.clone(), self.save_dir.clone());
            let over = Arc::new(AtomicBool::new(false));
            self.checking = Some((room.clone(), Arc::clone(&over)));
            self.here = None;
            // Set whichever way the check ends, even by a panic.
            struct Done(Arc<AtomicBool>);
            impl Drop for Done {
                fn drop(&mut self) {
                    self.0.store(true, Ordering::Release);
                }
            }
            if self.sliced {
                // A browser has one thread: the check is done a slice of each `poll` (#743), so it
                // never holds up a frame by its whole second.
                self.slicing = Some(Mutex::new(Stepper::new(move |pause| async move {
                    let _done = Done(over);
                    library::here_paused(&pause, &room, save_dir.as_deref()).await;
                })));
            } else {
                std::thread::spawn(move || {
                    let _done = Done(over);
                    library::here(&room, save_dir.as_deref());
                });
            }
            return Ok(Found::Checking);
        }
        if let Some(map) = library::here(room, self.save_dir.as_deref()) {
            self.here = Some((room.clone(), map));
            if let Some(hash) = room.hash.filter(|_| !room.key.is_shipped()) {
                self.link.send(HOST, encode(&ToHost::HaveMap { map: hash }));
            }
            return Ok(Found::Here);
        }
        if room.key.is_shipped() {
            return Err(Refusal::Map(room.name.clone()));
        }
        // A copy is here but can't be played: getting the Host's again would be the same.
        if located.is_some() {
            return Err(Refusal::BadMap(heading()));
        }
        let Some(hash) = room.hash else { return Err(Refusal::NoMap(heading())) };
        match self.save_dir.as_deref().and_then(|dir| Fetch::start(room.clone(), dir)) {
            Some(fetch) => {
                self.here = None;
                self.fetch = Some(fetch);
                self.link.send(HOST, encode(&ToHost::WantMap { map: hash }));
                Ok(Found::Fetching)
            }
            None => Err(Refusal::NoMap(heading())),
        }
    }

    /// A part of the Host's Custom Map has arrived: puts it together, asking for what is still
    /// lacking, and tells the Host how far on this Player is.
    fn take_piece(&mut self, piece: Piece) {
        let Some(fetch) = self.fetch.as_mut() else { return };
        let (room, map) = (fetch.room().clone(), fetch.hash());
        match fetch.feed(piece) {
            Err(why) => {
                warn!("The Host's copy of {} can't be had: {why}", room.name);
                self.fetch = None;
                self.state = Joined::Refused(Refusal::BadMap(map_heading(&room.name, &room.key.creator)));
            }
            Ok(fed) => {
                if let Some(assets) = fed.ask {
                    self.link.send(HOST, encode(&ToHost::WantAssets { map, assets }));
                }
                if let Some(percent) = fed.percent {
                    self.link.send(HOST, encode(&ToHost::Progress { map, percent }));
                }
                if fed.done {
                    self.fetch = None;
                    if self.find_map(&room).is_err() {
                        self.state = Joined::Refused(Refusal::BadMap(map_heading(&room.name, &room.key.creator)));
                    }
                }
            }
        }
    }

    /// Takes in whatever the Host has said.
    pub fn poll(&mut self) {
        self.advance_check();
        self.finish_check();
        // Once the Run has started, what comes next is the Run's to read.
        while !matches!(self.state, Joined::Started { .. }) {
            let Some(event) = self.link.poll() else { break };
            if self.state.is_over() {
                continue;
            }
            match event {
                Event::Joined(HOST) => {
                    self.link.send(HOST, encode(&self.hello));
                    self.state = Joined::Waiting;
                }
                Event::Message(HOST, bytes) => self.hear(&bytes),
                Event::Left(_) | Event::Lost(_) => {
                    self.state = Joined::Lost("Lost the connection to the Host".into())
                }
                Event::Failed(why) => self.state = Joined::Lost(why),
                _ => {}
            }
        }
    }

    /// Gives the check of the Room's Map this frame's slice, if it is done that way.
    fn advance_check(&mut self) {
        let Some(stepper) = &self.slicing else { return };
        let mut stepper = stepper.lock().unwrap_or_else(PoisonError::into_inner);
        if stepper.run(CHECK_SLICE).is_some() || stepper.is_over() {
            drop(stepper);
            self.slicing = None;
        }
    }

    /// The check of the Room's Map, if one was under way and is over: the Map is found again, now
    /// that it is known whether it can be played, and the Host told.
    fn finish_check(&mut self) {
        let Some((room, over)) = &self.checking else { return };
        if !over.load(Ordering::Acquire) {
            return;
        }
        let room = room.clone();
        self.checking = None;
        if !matches!(self.state, Joined::In { .. }) {
            return;
        }
        // A check that ended without an answer (it panicked) would only be begun again.
        let answered = room.hash.is_some_and(|hash| custom::checked(MapHash::from_bytes(hash)).is_some());
        let found = if answered { self.find_map(&room) } else { Err(Refusal::BadMap(map_heading(&room.name, &room.key.creator))) };
        if let Err(why) = found {
            self.state = Joined::Refused(why);
        }
    }

    fn hear(&mut self, bytes: &[u8]) {
        let Ok(message) = decode::<ToPlayer>(bytes) else {
            return;
        };
        let message = match message {
            ToPlayer::Piece(piece) => {
                if matches!(self.state, Joined::In { .. }) {
                    self.take_piece(piece);
                }
                return;
            }
            other => other,
        };
        if let (ToPlayer::Room(room) | ToPlayer::Start(room), Joined::In { .. }) = (&message, &self.state) {
            let starting = matches!(message, ToPlayer::Start(_));
            match self.find_map(&room.map) {
                Err(why) => {
                    // The game lets go of a refused joiner's link, and so their Seat.
                    self.state = Joined::Refused(why);
                    return;
                }
                // The Host starts only when every Player has the Map: one that says otherwise is wrong.
                Ok(Found::Fetching | Found::Checking) if starting => {
                    self.state = Joined::Refused(Refusal::NoMap(map_heading(&room.map.name, &room.map.key.creator)));
                    return;
                }
                Ok(_) => {}
            }
        }
        match (message, &mut self.state) {
            (ToPlayer::Welcome { seat, token }, state) => {
                self.token = token;
                *state = Joined::In { seat, view: None }
            }
            (ToPlayer::Refused(why), state) => *state = Joined::Refused(why),
            (ToPlayer::Room(room), Joined::In { view, .. }) => *view = Some(room),
            (ToPlayer::Kicked, state) => *state = Joined::Kicked,
            (ToPlayer::Closed, state) => *state = Joined::Closed,
            (ToPlayer::Start(view), state) => {
                if let Joined::In { seat, .. } = *state {
                    *state = Joined::Started { seat, view };
                }
            }
            (
                ToPlayer::Room(_)
                | ToPlayer::RunOver { .. }
                | ToPlayer::Scoreboard(_)
                | ToPlayer::BackToRoom
                | ToPlayer::Launched(_)
                | ToPlayer::Burst(_)
                | ToPlayer::Fx(_)
                | ToPlayer::Piece(_)
                | ToPlayer::Event(_),
                _,
            ) => {}
        }
    }

    pub fn ready(&mut self, ready: bool) {
        if matches!(self.state, Joined::In { .. }) {
            self.link.send(HOST, encode(&ToHost::Ready(ready)));
        }
    }

    /// Tells the Host the Armory has changed since it was last told, if it has.
    pub fn armory(&mut self, unlocks: &Unlocks) {
        if matches!(self.state, Joined::In { .. }) && self.sent != *unlocks {
            self.sent = unlocks.clone();
            self.link.send(HOST, encode(&ToHost::Unlocks(unlocks.clone())));
        }
    }

    /// The party is back from a Run in `seat`, which it comes back to by `token`: the Host sends
    /// the Room again.
    pub fn resume(link: L, seat: Seat, token: u64, unlocks: Unlocks) -> Self {
        let mut joining = Joining::new(link, "", "", unlocks);
        joining.state = Joined::In { seat, view: None };
        joining.token = token;
        joining
    }

    /// What the Host gave this Player to come back by, and what they said Hello with, for a Run
    /// that has started.
    pub fn rejoin(&self) -> (u64, ToHost) {
        let mut hello = self.hello.clone();
        // Coming back to a Run, this Player has its Map: the Host has nothing to send.
        if let (ToHost::Hello { map, .. }, Some((room, _))) = (&mut hello, &self.here)
            && !room.key.is_shipped()
        {
            *map = room.hash;
        }
        (self.token, hello)
    }

    /// The link, once the Run has started and it is the Run's.
    pub fn into_link(self) -> L {
        self.link
    }

    /// The Player leaves the Room.
    pub fn leave(&mut self) {
        self.link.close(HOST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps::library::tests::{fork_of_the_greybox, pick};
    use crate::net::protocol::map_hash;
    use crate::storage::map_file::MapHash;
    use crate::storage::map_file::load;
    use crate::storage::save::tests::TempDir;
    use crate::net::link::{Hub, Memory};
    use crate::net::protocol::TrackState;

    fn armory(ranks: u32) -> Unlocks {
        Unlocks {
            unlocked: vec!["boon:x".into()],
            tracks: vec![TrackState {
                id: "move_speed".into(),
                ranks,
                on: true,
            }],
            kit: "lead".into(),
        }
    }

    /// A Host with its Room, and a hub to join it on.
    fn open() -> (Hub, Hosting<Memory>) {
        let hub = Hub::new(1, 0.0);
        let room = Room::new("Hostess", Unlocks::default(), Mode::Classic);
        let hosting = Hosting::new(hub.host(), room);
        (hub, hosting)
    }

    fn join(hub: &Hub, name: &str, password: &str) -> Joining<Memory> {
        Joining::new(hub.join(), name, password, armory(1))
    }

    /// Lets the network run until everything said has been heard.
    fn settle<L: Link, M: Link>(
        hub: &Hub,
        hosting: &mut Hosting<L>,
        joiners: &mut [&mut Joining<M>],
    ) {
        for _ in 0..12 {
            hub.step();
            hosting.poll();
            for joiner in joiners.iter_mut() {
                joiner.poll();
            }
        }
    }

    fn names(view: &RoomView) -> Vec<Option<(&str, bool)>> {
        view.seats
            .iter()
            .map(|seat| seat.as_ref().map(|s| (s.name.as_str(), s.ready)))
            .collect()
    }

    fn view_of<L: Link>(joiner: &Joining<L>) -> RoomView {
        match &joiner.state {
            Joined::In { view: Some(view), .. } => view.clone(),
            other => panic!("not in a Room: {other:?}"),
        }
    }

    #[test]
    fn players_take_seats_in_join_order_and_see_the_room() {
        let (hub, mut host) = open();
        host.edit(|room| room.set_code("ABCDE"));
        let mut ada = join(&hub, "Ada", "");
        let mut bo = join(&hub, "Bo", "");
        settle(&hub, &mut host, &mut [&mut ada, &mut bo]);
        assert!(matches!(ada.state, Joined::In { seat: 1, .. }));
        assert!(matches!(bo.state, Joined::In { seat: 2, .. }));
        let view = view_of(&bo);
        assert_eq!(view.code, "ABCDE");
        assert_eq!(
            names(&view),
            [
                Some(("Hostess", true)),
                Some(("Ada", false)),
                Some(("Bo", false)),
                None
            ]
        );
        assert_eq!(view_of(&ada), view);
    }

    #[test]
    fn a_name_is_cut_to_twelve_characters_on_joining() {
        let (hub, mut host) = open();
        let mut long = join(&hub, "Bartholomew The Third", "");
        settle(&hub, &mut host, &mut [&mut long]);
        assert_eq!(view_of(&long).seats[1].as_ref().unwrap().name, "Bartholomew");
    }

    /// A joiner, keeping their Maps under `save`, in a Room whose Host has picked `map`.
    fn joined_on(map: MapId, save: &std::path::Path) -> (Hub, Hosting<Memory>, Joining<Memory>) {
        let (hub, mut host) = open();
        host.room.set_map(map);
        let mut joiner = join(&hub, "Ada", "").with_maps(Some(save.to_path_buf()));
        settle(&hub, &mut host, &mut [&mut joiner]);
        (hub, host, joiner)
    }

    #[test]
    fn a_player_without_the_hosts_custom_map_is_turned_away_saying_which() {
        let (hosts, theirs) = (TempDir::new("room-custom-host"), TempDir::new("room-custom-none"));
        let file = fork_of_the_greybox("Hostess", "Fort");
        let map = pick(&hosts.0, &file);
        // Nothing, or another version of it, is as good as nothing.
        for other in [None, Some("Fort as it was")] {
            if let Some(name) = other {
                load::store(&load::player_map_dir(&theirs.0, file.id), &fork_of_the_greybox("Hostess", name)).unwrap();
            }
            // A Player with nowhere to keep a Map can't be sent one (#569), so is still turned away.
            let (hub, mut host) = open();
            host.room.set_map(map);
            let mut joiner = join(&hub, "Ada", "").with_maps(None);
            settle(&hub, &mut host, &mut [&mut joiner]);
            let Joined::Refused(why) = &joiner.state else { panic!("{:?}", joiner.state) };
            assert_eq!(why, &Refusal::NoMap("Fort by Hostess".into()));
            assert!(why.reason().contains("Fort by Hostess"), "{}", why.reason());
            assert_eq!(joiner.map(), None);
        }
    }

    #[test]
    fn a_player_with_the_very_version_of_a_custom_map_plays_their_own_copy_of_it() {
        let (hosts, theirs) = (TempDir::new("room-copy-host"), TempDir::new("room-copy-joiner"));
        let file = fork_of_the_greybox("Hostess", "Keep");
        let map = pick(&hosts.0, &file);
        let hash = map_hash(map).unwrap();
        // In their received Maps, or saved among their own.
        for kept in [false, true] {
            let save = theirs.0.join(kept.to_string());
            let dir = if kept { load::player_map_dir(&save, file.id) } else { load::cache_map_dir(&save, MapHash::from_bytes(hash)) };
            load::store(&dir, &file).unwrap();
            let (_hub, host, joiner) = joined_on(map, &save);
            let view = view_of(&joiner);
            assert_eq!(view.map, host.room.view().map);
            assert_eq!((view.map.key.creator.as_str(), view.map.name.as_str(), view.map.hash), ("Hostess", "Keep", Some(hash)));
            let here = joiner.map().expect("they have the Map");
            assert_eq!(map_hash(here), Some(hash));
            assert!(!here.is_shipped());
        }
    }

    #[test]
    fn a_version_of_a_map_the_editor_is_trying_is_never_taken_by_a_room() {
        let (_hub, mut host) = open();
        host.room.set_map(MapId::trial(0));
        assert_eq!(host.room.map(), MapId::Greybox);
    }

    #[test]
    fn a_player_whose_copy_of_the_map_differs_from_the_hosts_leaves_the_room() {
        use crate::net::link::Link;
        let (hub, host) = open();
        let mut view = host.room.view();
        assert!(view.map.hash.is_some(), "the Greybox is a Map File");
        view.map.hash = Some([7; 32]);
        for message in [ToPlayer::Room(view.clone()), ToPlayer::Start(view)] {
            let hub = Hub::new(1, 0.0);
            let mut host = hub.host();
            let mut joiner = join(&hub, "Ada", "");
            for step in 0..12 {
                hub.step();
                joiner.poll();
                while host.poll().is_some() {}
                if step == 4 {
                    host.send(1, encode(&ToPlayer::Welcome { token: 1, seat: 1 }));
                    host.send(1, encode(&message));
                }
            }
            assert_eq!(joiner.state, Joined::Refused(Refusal::Map("Greybox".into())));
        }
        drop(hub);
    }

    #[test]
    fn a_full_room_refuses_a_fifth_player() {
        let (hub, mut host) = open();
        let mut joiners: Vec<_> = (0..3).map(|n| join(&hub, &format!("P{n}"), "")).collect();
        let mut refs: Vec<&mut Joining<_>> = joiners.iter_mut().collect();
        settle(&hub, &mut host, &mut refs);
        let mut late = join(&hub, "Late", "");
        settle(&hub, &mut host, &mut [&mut late]);
        assert_eq!(late.state, Joined::Refused(Refusal::Full));
        assert_eq!(host.room.players(), 4);
    }

    #[test]
    fn a_wrong_or_missing_password_is_refused_and_the_right_one_is_not() {
        let (hub, mut host) = open();
        host.edit(|room| room.set_password("hunter2"));
        let (mut none, mut wrong, mut right) = (
            join(&hub, "None", ""),
            join(&hub, "Wrong", "hunter3"),
            join(&hub, "Right", "hunter2"),
        );
        settle(&hub, &mut host, &mut [&mut none, &mut wrong, &mut right]);
        assert_eq!(none.state, Joined::Refused(Refusal::WrongPassword));
        assert_eq!(wrong.state, Joined::Refused(Refusal::WrongPassword));
        assert!(matches!(right.state, Joined::In { seat: 1, .. }));
        assert!(view_of(&right).locked);
    }

    #[test]
    fn nobody_joins_once_the_run_has_started() {
        let (hub, mut host) = open();
        host.edit(|room| room.set_started(true));
        let mut late = join(&hub, "Late", "");
        settle(&hub, &mut host, &mut [&mut late]);
        assert_eq!(late.state, Joined::Refused(Refusal::Started));
    }

    #[test]
    fn a_different_version_is_refused() {
        let (hub, mut host) = open();
        let mut old = join(&hub, "Old", "");
        old.hello = ToHost::Hello {
            version: PROTOCOL + 1,
            build: BUILD.into(),
            back: None,
            name: "Old".into(),
            password: String::new(),
            unlocks: Unlocks::default(),
            map: None,
        };
        settle(&hub, &mut host, &mut [&mut old]);
        assert_eq!(old.state, Joined::Refused(Refusal::Version));
        assert_eq!(host.room.players(), 1);
    }

    #[test]
    fn ready_is_toggled_by_the_joiner() {
        let (hub, mut host) = open();
        let mut ada = join(&hub, "Ada", "");
        settle(&hub, &mut host, &mut [&mut ada]);
        ada.ready(true);
        settle(&hub, &mut host, &mut [&mut ada]);
        assert!(view_of(&ada).seats[1].as_ref().unwrap().ready);
        ada.ready(false);
        settle(&hub, &mut host, &mut [&mut ada]);
        assert!(!view_of(&ada).seats[1].as_ref().unwrap().ready);
    }

    #[test]
    fn every_change_to_the_room_clears_ready() {
        type Change = fn(&mut Room);
        let changes: [(&str, Change); 4] = [
            ("mode", |room| room.set_mode(Mode::Gauntlet)),
            ("listing", |room| room.set_listed(false)),
            ("password", |room| room.set_password("x")),
            ("heat", |room| room.set_heat([3, 0, 0, 0, 0, 0, 0, 0])),
        ];
        for (what, change) in changes {
            let (hub, mut host) = open();
            let mut ada = join(&hub, "Ada", "");
            settle(&hub, &mut host, &mut [&mut ada]);
            ada.ready(true);
            settle(&hub, &mut host, &mut [&mut ada]);
            assert!(view_of(&ada).seats[1].as_ref().unwrap().ready, "{what}");
            host.edit(change);
            settle(&hub, &mut host, &mut [&mut ada]);
            assert!(!view_of(&ada).seats[1].as_ref().unwrap().ready, "{what}");
        }
    }

    #[test]
    fn setting_a_setting_to_what_it_is_clears_nothing() {
        let (hub, mut host) = open();
        let mut ada = join(&hub, "Ada", "");
        settle(&hub, &mut host, &mut [&mut ada]);
        ada.ready(true);
        settle(&hub, &mut host, &mut [&mut ada]);
        host.edit(|room| {
            room.set_mode(Mode::Classic);
            room.set_map(MapId::Greybox);
            room.set_listed(true);
            room.set_password("");
        });
        settle(&hub, &mut host, &mut [&mut ada]);
        assert!(view_of(&ada).seats[1].as_ref().unwrap().ready);
    }

    #[test]
    fn a_changed_armory_is_resent_and_clears_that_players_ready_alone() {
        let (hub, mut host) = open();
        let (mut ada, mut bo) = (join(&hub, "Ada", ""), join(&hub, "Bo", ""));
        settle(&hub, &mut host, &mut [&mut ada, &mut bo]);
        ada.ready(true);
        bo.ready(true);
        settle(&hub, &mut host, &mut [&mut ada, &mut bo]);
        assert_eq!(host.room.unlocks(1), Some(&armory(1)));

        ada.armory(&armory(1));
        ada.armory(&armory(2));
        settle(&hub, &mut host, &mut [&mut ada, &mut bo]);
        assert_eq!(host.room.unlocks(1), Some(&armory(2)));
        let view = view_of(&bo);
        assert!(!view.seats[1].as_ref().unwrap().ready);
        assert!(view.seats[2].as_ref().unwrap().ready);
    }

    #[test]
    fn the_host_kicks_a_player_and_cannot_kick_themselves() {
        let (hub, mut host) = open();
        let (mut ada, mut bo) = (join(&hub, "Ada", ""), join(&hub, "Bo", ""));
        settle(&hub, &mut host, &mut [&mut ada, &mut bo]);
        host.kick(0);
        host.kick(1);
        settle(&hub, &mut host, &mut [&mut ada, &mut bo]);
        assert_eq!(ada.state, Joined::Kicked);
        assert!(matches!(bo.state, Joined::In { seat: 2, .. }));
        assert_eq!(
            names(&view_of(&bo)),
            [Some(("Hostess", true)), None, Some(("Bo", false)), None]
        );
        // The freed Seat is the next one taken.
        let mut cy = join(&hub, "Cy", "");
        settle(&hub, &mut host, &mut [&mut bo, &mut cy]);
        assert!(matches!(cy.state, Joined::In { seat: 1, .. }));
    }

    #[test]
    fn a_player_who_leaves_frees_their_seat() {
        let (hub, mut host) = open();
        let mut ada = join(&hub, "Ada", "");
        settle(&hub, &mut host, &mut [&mut ada]);
        hub.cut(ada.link.peer());
        settle(&hub, &mut host, &mut [&mut ada]);
        assert_eq!(host.room.players(), 1);
    }

    #[test]
    fn the_host_closing_the_room_tells_everyone() {
        let (hub, mut host) = open();
        let (mut ada, mut bo) = (join(&hub, "Ada", ""), join(&hub, "Bo", ""));
        settle(&hub, &mut host, &mut [&mut ada, &mut bo]);
        host.close();
        settle(&hub, &mut host, &mut [&mut ada, &mut bo]);
        assert_eq!(ada.state, Joined::Closed);
        assert_eq!(bo.state, Joined::Closed);
    }

    // ---- sending a Custom Map (#569) ----

    use crate::net::protocol::Wanted;
    use crate::storage::map_file::model::AssetKind;
    use std::sync::{Arc, Mutex};

    /// A Host's link that notes which files it starts sending.
    struct Spy {
        inner: Memory,
        started: Arc<Mutex<Vec<Wanted>>>,
    }

    impl Link for Spy {
        fn send(&mut self, to: Peer, bytes: Vec<u8>) {
            if let Ok(ToPlayer::Piece(piece)) = decode::<ToPlayer>(&bytes)
                && piece.at == 0
            {
                self.started.lock().unwrap().push(piece.file);
            }
            self.inner.send(to, bytes);
        }
        fn datagram(&mut self, to: Peer, bytes: Vec<u8>) {
            self.inner.datagram(to, bytes);
        }
        fn poll(&mut self) -> Option<Event> {
            self.inner.poll()
        }
    }

    type Started = Arc<Mutex<Vec<Wanted>>>;

    /// A Host whose Room is on `map`, a Custom Map kept under `save`, on a network that loses a fifth
    /// of its datagrams (seeded) and takes a step to carry anything.
    fn serving(map: MapId, save: &std::path::Path) -> (Hub, Hosting<Spy>, Started) {
        let hub = Hub::new(1, 0.2);
        let started = Started::default();
        let spy = Spy { inner: hub.host(), started: Arc::clone(&started) };
        let mut host = Hosting::new(spy, Room::new("Hostess", Unlocks::default(), Mode::Classic)).with_maps(Some(save.to_path_buf()));
        host.room.set_map(map);
        (hub, host, started)
    }

    fn keeping(hub: &Hub, name: &str, save: &std::path::Path) -> Joining<Memory> {
        join(hub, name, "").with_maps(Some(save.to_path_buf()))
    }

    fn run_for<L: Link>(hub: &Hub, hosting: &mut Hosting<L>, joiners: &mut [&mut Joining<Memory>], rounds: usize) {
        for _ in 0..rounds {
            hub.step();
            hosting.poll();
            for joiner in joiners.iter_mut() {
                joiner.poll();
            }
        }
    }

    type MapFile = crate::storage::map_file::model::MapFile;

    /// A fork of the Greybox called `name` that names the sounds `assets` (as bytes).
    fn naming(name: &str, assets: &[&[u8]]) -> MapFile {
        let mut file = fork_of_the_greybox("Hostess", name);
        for bytes in assets {
            let hash = MapHash::of_bytes(bytes).to_string();
            file.assets.push(crate::storage::map_file::model::AssetRef { hash, kind: AssetKind::Sound, ext: "ogg".into() });
        }
        file
    }

    /// Keeps `file` and its assets among the Player's Maps under `save`, and picks it.
    fn keeping_map(save: &std::path::Path, file: &MapFile, assets: &[&[u8]]) -> MapId {
        let dir = load::player_map_dir(save, file.id);
        for bytes in assets {
            load::store_asset(&dir, AssetKind::Sound, "ogg", bytes).unwrap();
        }
        pick(save, file)
    }

    /// A fork of the Greybox called `name` carrying `assets`, kept under `save` and picked.
    fn with_assets(save: &std::path::Path, name: &str, assets: &[&[u8]]) -> (MapFile, MapId) {
        let file = naming(name, assets);
        let map = keeping_map(save, &file, assets);
        (file, map)
    }

    fn cached(save: &std::path::Path, hash: [u8; 32]) -> std::path::PathBuf {
        load::cache_map_dir(save, MapHash::from_bytes(hash))
    }

    #[test]
    fn a_client_without_the_map_gets_it() {
        let (hosts, theirs) = (TempDir::new("send-host"), TempDir::new("send-joiner"));
        let file = fork_of_the_greybox("Hostess", "Keep");
        let map = pick(&hosts.0, &file);
        let hash = map_hash(map).unwrap();
        let (hub, mut host, started) = serving(map, &hosts.0);
        let mut ada = keeping(&hub, "Ada", &theirs.0);
        run_for(&hub, &mut host, &mut [&mut ada], 40);

        // They hold the very file the Host has, byte for byte, in the cache, and can play it.
        let sent = std::fs::read(load::player_map_dir(&hosts.0, file.id).join("map.ron")).unwrap();
        assert!(sent.len() > crate::net::protocol::PIECE, "the file takes several pieces");
        assert_eq!(std::fs::read(cached(&theirs.0, hash).join("map.ron")).unwrap(), sent);
        assert!(matches!(ada.state, Joined::In { .. }), "{:?}", ada.state);
        let here = ada.map().expect("they have the Map");
        assert_eq!(map_hash(here), Some(hash));
        assert_eq!(*started.lock().unwrap(), [Wanted::Ron]);
        // Nothing is left half done.
        assert!(!theirs.0.join("incoming").join(MapHash::from_bytes(hash).to_string()).exists());

        // The Room says they are through, and the Run may start once they are Ready.
        assert_eq!(view_of(&ada).seats[1].as_ref().unwrap().fetching, None);
        ada.ready(true);
        run_for(&hub, &mut host, &mut [&mut ada], 10);
        assert!(host.room.can_start());
    }

    #[test]
    fn a_custom_asset_is_sent_to_a_client() {
        let (hosts, theirs) = (TempDir::new("assets-host"), TempDir::new("assets-joiner"));
        let (file, assets) = crate::maps::custom_assets::fixtures::with_custom_assets(&hosts.0, "Hostess", "Dressed");
        let hosts_copy = |asset: &crate::storage::map_file::model::AssetRef| std::fs::read(load::player_map_dir(&hosts.0, file.id).join("assets").join(asset.file_name())).unwrap();
        let map = pick(&hosts.0, &file);
        let hash = map_hash(map).unwrap();
        let (hub, mut host, started) = serving(map, &hosts.0);
        let mut ada = keeping(&hub, "Ada", &theirs.0);
        run_for(&hub, &mut host, &mut [&mut ada], 80);

        // The Map File and each of its three assets (a model, a texture and a sound) were sent.
        let mut files = started.lock().unwrap().clone();
        files.sort_by_key(|file| format!("{file:?}"));
        let mut wanted: Vec<Wanted> = std::iter::once(Wanted::Ron).chain(assets.iter().map(|asset| Wanted::Asset(*MapHash::of_bytes(&hosts_copy(asset)).as_bytes()))).collect();
        wanted.sort_by_key(|file| format!("{file:?}"));
        assert_eq!(files, wanted);
        // They hold every file the Host has, byte for byte, in the cache under the Map's hash.
        for asset in &assets {
            let theirs = std::fs::read(cached(&theirs.0, hash).join("assets").join(asset.file_name())).expect("it was cached");
            assert_eq!(theirs, hosts_copy(asset), "{}", asset.file_name());
        }
        // And can play it: the Map is the Host's, with its model solid and its sounds in their slots.
        assert!(matches!(ada.state, Joined::In { .. }), "{:?}", ada.state);
        let here = ada.map().expect("they have the Map");
        assert_eq!(map_hash(here), Some(hash));
        let custom = here.layout().custom;
        assert_eq!(custom.props.len(), 3);
        assert!(custom.bed.is_some() && custom.stings.len() == 1);
        ada.ready(true);
        run_for(&hub, &mut host, &mut [&mut ada], 10);
        assert!(host.room.can_start());
    }

    #[test]
    fn a_cached_map_is_not_sent_again() {
        let (hosts, theirs) = (TempDir::new("cached-host"), TempDir::new("cached-joiner"));
        let (kept, map) = with_assets(&hosts.0, "Again", &[]);
        let (hub, mut host, started) = serving(map, &hosts.0);
        let mut ada = keeping(&hub, "Ada", &theirs.0);
        run_for(&hub, &mut host, &mut [&mut ada], 60);
        assert_eq!(started.lock().unwrap().len(), 1, "the first time: map.ron");
        let first = ada.map().expect("got it");

        // They leave and come back: the cache has it, so nothing more is sent.
        hub.cut(ada.link.peer());
        run_for(&hub, &mut host, &mut [], 6);
        let mut again = keeping(&hub, "Ada", &theirs.0);
        run_for(&hub, &mut host, &mut [&mut again], 40);
        assert_eq!(started.lock().unwrap().len(), 1);
        assert_eq!(again.map(), Some(first));
        again.ready(true);
        run_for(&hub, &mut host, &mut [&mut again], 10);
        assert!(host.room.can_start());

        // A Player who already has it in their own Maps is never sent it either, and their Hello
        // says so when they come back to the Run.
        let mine = TempDir::new("cached-mine");
        let same = keeping_map(&mine.0, &kept, &[]);
        assert_eq!(map_hash(same), map_hash(map));
        let mut bo = keeping(&hub, "Bo", &mine.0);
        run_for(&hub, &mut host, &mut [&mut again, &mut bo], 40);
        assert_eq!(started.lock().unwrap().len(), 1);
        let (_, hello) = bo.rejoin();
        assert!(matches!(hello, ToHost::Hello { map: Some(held), .. } if Some(held) == map_hash(map)));
    }

    #[test]
    fn the_run_waits_for_every_download() {
        let (hosts, theirs) = (TempDir::new("wait-host"), TempDir::new("wait-joiner"));
        let (file, map) = with_assets(&hosts.0, "Slow", &[]);
        let hash = map_hash(map).unwrap();
        let (hub, mut host, _) = serving(map, &hosts.0);
        // Ada has the Map, Bo doesn't.
        let mine = TempDir::new("wait-ada");
        keeping_map(&mine.0, &file, &[]);
        let (mut ada, mut bo) = (keeping(&hub, "Ada", &mine.0), keeping(&hub, "Bo", &theirs.0));
        let mut was_waiting = false;
        let mut shown = None;
        for _ in 0..80 {
            run_for(&hub, &mut host, &mut [&mut ada, &mut bo], 1);
            // Ready as soon as they are in a Seat, which is before Bo has the Map.
            ada.ready(true);
            bo.ready(true);
            let view = host.room.view();
            if let Some(Some(percent)) = view.seats[2].as_ref().map(|seat| seat.fetching) {
                shown = Some(percent);
                // Everyone Ready, and still not to start: Bo hasn't got the Map.
                was_waiting |= view.seats[2].as_ref().is_some_and(|seat| seat.ready) && !host.room.can_start();
            }
        }
        assert!(shown.is_some_and(|percent| percent < 100), "the Room showed Bo's progress");
        assert!(was_waiting, "the Run did not start while Bo lacked the Map");
        // Then they have it, and it may.
        assert_eq!(map_hash(bo.map().unwrap()), Some(hash));
        assert_eq!(host.room.view().seats[2].as_ref().unwrap().fetching, None);
        assert!(host.room.can_start());
        let Ok((_, _, roster)) = host.start() else { panic!("the Host may start") };
        assert_eq!(roster.len(), 2);
        for _ in 0..6 {
            hub.step();
            ada.poll();
            bo.poll();
        }
        assert!(matches!(ada.state, Joined::Started { .. }) && matches!(bo.state, Joined::Started { .. }));
    }

    #[test]
    fn a_player_who_lacks_the_map_is_not_started_without_it() {
        // A Host that says Start though this Player has not the Map is wrong, and is left.
        let hosts = TempDir::new("start-host");
        let theirs = TempDir::new("start-joiner");
        let file = fork_of_the_greybox("Hostess", "Early");
        let map = pick(&hosts.0, &file);
        let (hub, host, _) = serving(map, &hosts.0);
        let view = host.room.view();
        let mut link = hub.host();
        let mut joiner = keeping(&hub, "Ada", &theirs.0);
        for step in 0..12 {
            hub.step();
            joiner.poll();
            while link.poll().is_some() {}
            if step == 4 {
                link.send(1, encode(&ToPlayer::Welcome { token: 1, seat: 1 }));
                link.send(1, encode(&ToPlayer::Start(view.clone())));
            }
        }
        assert_eq!(joiner.state, Joined::Refused(Refusal::NoMap("Early by Hostess".into())));
    }

    #[test]
    fn a_received_map_is_checked_off_the_main_thread() {
        let (hosts, theirs) = (TempDir::new("check-host"), TempDir::new("check-joiner"));
        let file = fork_of_the_greybox("Hostess", "Checked elsewhere");
        let map = pick(&hosts.0, &file);
        let hash = map_hash(map).unwrap();
        let (hub, mut host, _) = serving(map, &hosts.0);
        // As on another machine, this one has never checked it.
        crate::maps::map::custom::forget_checked(MapHash::from_bytes(hash));
        let mut ada = keeping(&hub, "Ada", &theirs.0);
        let (mut waited, mut rounds) = (false, 0);
        while ada.map().is_none() {
            rounds += 1;
            assert!(rounds < 20_000, "the check never ended: {:?}", ada.state);
            hub.step();
            host.poll();
            ada.poll();
            // Polling goes on, and the Room isn't started, while the Map is being checked.
            if ada.is_checking() {
                waited = true;
                assert!(!host.room.can_start());
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
        assert!(waited, "the check was begun off to the side");
        assert!(matches!(ada.state, Joined::In { .. }), "{:?}", ada.state);
        assert_eq!(map_hash(ada.map().unwrap()), Some(hash));
        // Only now is the Map held, so only now may the Run start.
        ada.ready(true);
        run_for(&hub, &mut host, &mut [&mut ada], 10);
        assert!(host.room.can_start());
    }

    #[test]
    fn a_received_map_can_be_checked_a_slice_of_each_poll_as_in_a_browser() {
        let (hosts, theirs) = (TempDir::new("slice-host"), TempDir::new("slice-joiner"));
        let file = fork_of_the_greybox("Hostess", "Checked in slices");
        let map = pick(&hosts.0, &file);
        let hash = map_hash(map).unwrap();
        let (hub, mut host, _) = serving(map, &hosts.0);
        crate::maps::map::custom::forget_checked(MapHash::from_bytes(hash));
        let mut ada = keeping(&hub, "Ada", &theirs.0);
        ada.sliced = true;
        let (mut polls_checking, mut rounds) = (0, 0);
        while ada.map().is_none() {
            rounds += 1;
            assert!(rounds < 20_000, "the check never ended: {:?}", ada.state);
            hub.step();
            host.poll();
            ada.poll();
            if ada.is_checking() {
                polls_checking += 1;
                assert!(ada.slicing.is_some(), "no thread was spawned for it");
            }
        }
        // It took more than the one frame, and no thread.
        assert!(polls_checking > 1, "the check was done in one go ({polls_checking} polls)");
        assert!(ada.slicing.is_none());
        assert!(matches!(ada.state, Joined::In { .. }), "{:?}", ada.state);
        assert_eq!(map_hash(ada.map().unwrap()), Some(hash));
    }
}
