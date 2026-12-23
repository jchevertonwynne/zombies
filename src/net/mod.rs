//! Co-op's network layer: how a Host and its Players talk. Solo builds none of it.
//!
//! The Room (`room`) gathers a Host and its Players; when the Host starts the Run, the same `Link`
//! goes to `play`, which carries the Run (see `party`).

#![allow(dead_code, reason = "the Co-op systems that use the network layer are built next")]

pub mod away;
pub mod fx;
pub mod hits;
pub mod link;
pub mod lobby;
pub mod play;
pub mod protocol;
pub mod remote;
pub mod room;
pub mod state;
pub mod transfer;
// iroh, natively and in the browser alike (ADR 0014).
pub mod transport;
pub mod world;
pub mod zombies;

#[cfg(test)]
mod movement;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod loopback;

#[cfg(test)]
mod tests {
    use super::link::{Event, Hub, Link};
    use super::protocol::{
        BUILD, DATAGRAM, HOST, PROTOCOL, Refusal, ToHost, ToPlayer, answer, decode, encode,
    };

    /// Lets the network run until a link has something to say.
    fn next(hub: &Hub, link: &mut impl Link) -> Event {
        for _ in 0..100 {
            if let Some(event) = link.poll() {
                return event;
            }
            hub.step();
        }
        panic!("nothing arrived");
    }

    /// A Player joins and says `Hello`; returns what the Host answered.
    fn join_with(version: u32) -> ToPlayer {
        join(version, BUILD)
    }

    fn join_on(build: &str) -> ToPlayer {
        join(PROTOCOL, build)
    }

    fn join(version: u32, build: &str) -> ToPlayer {
        let hub = Hub::new(2, 0.0);
        let (mut host, mut player) = (hub.host(), hub.join());
        assert_eq!(next(&hub, &mut host), Event::Joined(player.peer()));
        assert_eq!(next(&hub, &mut player), Event::Joined(HOST));
        player.send(
            HOST,
            encode(&ToHost::Hello {
                version,
                build: build.into(),
                back: None,
                name: "Ada".into(),
                password: String::new(),
                unlocks: Default::default(),
                map: None,
            }),
        );
        let Event::Message(peer, bytes) = next(&hub, &mut host) else {
            panic!("expected the Hello");
        };
        host.send(peer, encode(&answer(&decode(&bytes).unwrap(), 1)));
        let Event::Message(from, bytes) = next(&hub, &mut player) else {
            panic!("expected an answer");
        };
        assert_eq!(from, HOST);
        decode(&bytes).unwrap()
    }

    #[test]
    fn a_player_joins_and_exchanges_a_message_and_a_datagram() {
        let ToPlayer::Welcome { token, seat } = join_with(PROTOCOL) else {
            panic!("expected a Welcome");
        };
        assert_ne!(token, 0);
        assert_eq!(seat, 1);

        let hub = Hub::new(1, 0.0);
        let (mut host, mut player) = (hub.host(), hub.join());
        player.datagram(HOST, vec![7; DATAGRAM]);
        host.datagram(player.peer(), vec![8; 60]);
        assert_eq!(next(&hub, &mut host), Event::Joined(player.peer()));
        assert_eq!(
            next(&hub, &mut host),
            Event::Datagram(player.peer(), vec![7; DATAGRAM])
        );
        assert_eq!(next(&hub, &mut player), Event::Joined(HOST));
        assert_eq!(next(&hub, &mut player), Event::Datagram(HOST, vec![8; 60]));
    }

    #[test]
    fn a_player_on_another_version_is_refused_with_its_reason() {
        let ToPlayer::Refused(why) = join_with(PROTOCOL + 1) else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Version);
        assert_eq!(why.reason(), "Host is on a different version");
    }

    /// The Quarantine's `WorldEvent` broke the wire format (#519), so a game on the version before it,
    /// 21, is refused.
    #[test]
    fn a_player_on_the_version_before_the_quarantine_is_refused() {
        let ToPlayer::Refused(why) = join_with(21) else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Version);
    }

    /// Barriers became each Map's own numbers (#546), so the number in `WorldEvent::Planks` means another
    /// window than it did on the version before, 23, which is refused.
    #[test]
    fn a_player_on_the_version_before_barriers_were_numbered_per_map_is_refused() {
        let ToPlayer::Refused(why) = join_with(23) else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Version);
    }

    /// The Room now carries the hash of the Map File it plays (#551), which broke the wire format, so
    /// a game on the version before it, 24, is refused.
    #[test]
    fn a_player_on_the_version_before_the_map_hash_is_refused() {
        let ToPlayer::Refused(why) = join_with(24) else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Version);
    }

    /// The Host now tells every Player when a Map's Scripts stop (`WorldEvent::ScriptsStopped`,
    /// #735), which a game on the version before, 28, can't read, so it is refused.
    #[test]
    fn a_player_on_the_version_before_scripts_stopping_is_told_is_refused() {
        let ToPlayer::Refused(why) = join_with(28) else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Version);
    }

    /// The Host now tells every Player a Script's text and sounds (`WorldEvent::ScriptText` and
    /// `ScriptSound`, #733), which a game on the version before, 29, can't read, so it is refused.
    #[test]
    fn a_player_on_the_version_before_script_text_and_sounds_is_refused() {
        let ToPlayer::Refused(why) = join_with(29) else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Version);
    }

    /// The Host now tells every Player a Script's own-sound plays and Door changes
    /// (`WorldEvent::ScriptAssetSound` and `DoorTuned`, #733), which a game on the version before,
    /// 30, can't read, so it is refused.
    #[test]
    fn a_player_on_the_version_before_script_doors_and_map_sounds_is_refused() {
        let ToPlayer::Refused(why) = join_with(30) else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Version);
    }

    /// The Host now tells every Player the Round's Hold (`WorldEvent::Hold`), which a game on the version
    /// before, 31, can't read, so it is refused.
    #[test]
    fn a_player_on_the_version_before_holds_is_refused() {
        let ToPlayer::Refused(why) = join_with(31) else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Version);
    }

    /// A Hold became one kind of Hotspot (`WorldEvent::Hotspot`), which a game on the version before, 32,
    /// can't read, so it is refused.
    #[test]
    fn a_player_on_the_version_before_hunts_and_blackouts_is_refused() {
        let ToPlayer::Refused(why) = join_with(32) else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Version);
    }

    /// The Room now names its Map by key, name and hash, so that it can be a Custom Map (#567),
    /// which broke the wire format, so a game on the version before it, 25, is refused.
    #[test]
    fn a_player_on_the_version_before_custom_maps_in_the_room_is_refused() {
        assert_eq!(PROTOCOL, 33);
        let ToPlayer::Refused(why) = join_with(25) else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Version);
    }

    /// A Host now sends a Custom Map a Player lacks (#569), which broke the wire format again, so a
    /// game on the version before it, 26, is refused.
    #[test]
    fn a_player_on_the_version_before_maps_were_sent_is_refused() {
        let ToPlayer::Refused(why) = join_with(26) else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Version);
    }

    /// The Fuel Lines' `WorldEvent` (and the Developer step's `Cheat`) broke the wire format again (#560), so a game on the version
    /// before it, 22, is refused.
    #[test]
    fn a_player_on_the_version_before_the_fuel_lines_is_refused() {
        let ToPlayer::Refused(why) = join_with(22) else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Version);
    }

    #[test]
    fn a_player_on_another_build_is_refused_over_the_wire() {
        let ToPlayer::Refused(why) = join_on("9.9.9-other") else {
            panic!("expected a refusal");
        };
        assert_eq!(why, Refusal::Build(BUILD.into()));
    }
}
