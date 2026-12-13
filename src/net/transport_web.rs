//! The web build's stand-in for the link that goes over the internet (see ADR 0012).
//!
//! The native `transport` runs iroh on tokio's threads, and neither builds for a browser yet, so
//! a browser game can't host or join a Room: every end it opens says so at once, as `Failed`,
//! which the Room and the Run already show a Player as a link that couldn't be made.

use std::collections::VecDeque;

use super::link::{Event, Link};
use super::protocol::Peer;

/// What a browser game's Co-op ends say.
pub const NO_COOP: &str = "Co-op isn't in the web build yet: play it from the downloaded game";

pub struct Transport {
    events: VecDeque<Event>,
}

impl Transport {
    /// A Host's end, which can't be opened in a browser.
    pub fn host() -> Self {
        Self::failed()
    }

    /// A Player's end, which can't dial from a browser.
    pub fn join(_address: &str) -> Self {
        Self::failed()
    }

    fn failed() -> Self {
        Transport {
            events: VecDeque::from([Event::Failed(NO_COOP.into())]),
        }
    }
}

impl Link for Transport {
    fn send(&mut self, _to: Peer, _bytes: Vec<u8>) {}

    fn datagram(&mut self, _to: Peer, _bytes: Vec<u8>) {}

    fn poll(&mut self) -> Option<Event> {
        self.events.pop_front()
    }
}

/// Whether a game could be dialled at this: none can, from a browser.
pub fn dialled(_address: &str) -> bool {
    false
}
