//! Versioned messages between one authoritative host and remote clients.
//! Gameplay validation stays in simulation. This crate moves bytes, checks the
//! envelope and keeps a client's copy of its authorized view.
mod client;
mod delta;
pub mod loopback;

pub use client::{Client, Outcome};
pub use delta::{Delta, StaleBaseline};

use game_core::{
    commands::{ActorId, Receipt, Rejection, Request},
    view::View,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// Bump on any change to message shape or meaning.
/// Version 2 adds residents and cohorts to nation views. Version 3 adds
/// roads and zones to views and the map commands. Version 4 adds public
/// budgets to nation views and the tax and debt commands. Version 10 adds
/// the actor's next free sequence to the welcome. Version 12 adds milestones,
/// migration, hospitals and the relocation grant. Version 13 gives roads a
/// course and a width, and adds their removal. Version 14 adds zones by density,
/// lots in any shape and the founding of a town. Version 15 makes roads curves of
/// many kinds, tells of every road and lot, and adds demolition. Version 16 paints
/// zones on tiles of four metres and gives lots a size. Version 17 adds the
/// refusal of a town that lies too far from the sea. Version 18 lets lots along a
/// bend be narrower or wider behind than at the road. Version 19 says what the
/// people of a better house earn. Version 20 adds stores that a governor places, and
/// tells offices and such stores from other workplaces.
pub const PROTOCOL_VERSION: u16 = 20;
/// Larger frames are refused before decoding.
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ToHost {
    /// The host maps the credential to an actor. The client never names one.
    Hello {
        credential: String,
    },
    Submit(Request),
    /// Ask for a fresh baseline after a gap or a lost baseline, and for the
    /// welcome again if it never arrived.
    Resync {
        welcome: bool,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ToClient {
    /// The scenario document supplies the static map and opening city.
    /// `next_sequence` follows every request the actor already has, such as
    /// those of an AI governor that held the seat before this client.
    Welcome {
        actor: ActorId,
        scenario: String,
        next_sequence: u64,
    },
    Refused(Refusal),
    /// Admission result for a submitted sequence. Execution comes later as a receipt.
    Admission {
        sequence: u64,
        outcome: Result<(), Rejection>,
    },
    Receipt(Receipt),
    Baseline(View),
    Delta(Delta),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Refusal {
    UnknownCredential,
    NotIdentified,
    AlreadyIdentified,
    Malformed,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<T> {
    version: u16,
    body: T,
}

#[derive(Debug, Eq, PartialEq)]
pub enum DecodeError {
    TooLarge(usize),
    Version(u16),
    Malformed(String),
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge(n) => write!(f, "frame of {n} bytes exceeds the limit"),
            Self::Version(v) => write!(f, "protocol version {v}, expected {PROTOCOL_VERSION}"),
            Self::Malformed(e) => write!(f, "malformed frame: {e}"),
        }
    }
}

impl std::error::Error for DecodeError {}

pub fn encode<T: Serialize>(body: &T) -> Vec<u8> {
    serde_json::to_vec(&Envelope {
        version: PROTOCOL_VERSION,
        body,
    })
    .expect("protocol types always serialize")
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, DecodeError> {
    if bytes.len() > MAX_FRAME_BYTES {
        return Err(DecodeError::TooLarge(bytes.len()));
    }
    #[derive(Deserialize)]
    struct Version {
        version: u16,
    }
    let Version { version } =
        serde_json::from_slice(bytes).map_err(|e| DecodeError::Malformed(e.to_string()))?;
    if version != PROTOCOL_VERSION {
        return Err(DecodeError::Version(version));
    }
    serde_json::from_slice::<Envelope<T>>(bytes)
        .map(|e| e.body)
        .map_err(|e| DecodeError::Malformed(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::{NationId, Tick, commands::Command};

    #[test]
    fn messages_round_trip_and_other_versions_are_refused() {
        let request = Request {
            sequence: 1,
            execute_at: Tick::ZERO.checked_add(5).unwrap(),
            command: Command::SetPermitFee {
                nation: NationId::new(1).unwrap(),
                fee_minor: 2000,
            },
        };
        let bytes = encode(&ToHost::Submit(request));
        assert_eq!(decode::<ToHost>(&bytes), Ok(ToHost::Submit(request)));
        let future = String::from_utf8(bytes)
            .unwrap()
            .replace("\"version\":20", "\"version\":13");
        assert_eq!(
            decode::<ToHost>(future.as_bytes()),
            Err(DecodeError::Version(13))
        );
        assert!(matches!(
            decode::<ToHost>(b"{\"version\":20,\"body\":{\"Submit\":{}}}"),
            Err(DecodeError::Malformed(_))
        ));
        assert!(matches!(
            decode::<ToHost>(&vec![b' '; MAX_FRAME_BYTES + 1]),
            Err(DecodeError::TooLarge(_))
        ));
    }

    #[test]
    fn a_submission_cannot_name_an_actor() {
        let forged = br#"{"version":20,"body":{"Submit":{"actor":102,"sequence":1,"execute_at":5,"command":{"SetPermitFee":{"nation":2,"fee_minor":2000}}}}}"#;
        assert!(matches!(
            decode::<ToHost>(forged),
            Err(DecodeError::Malformed(_))
        ));
    }
}
