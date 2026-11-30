//! Bounded authorization observation protocol; no transport or activation.
use crate::{Request, broker::Decision};
use rea_policy::{enrollment::App, network::{NetworkAction, NetworkGrant}};
use serde::Deserialize;
use std::net::Ipv4Addr;

pub const MAX_REQUEST_BYTES: usize = 512;
pub const VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProtocolError {
    Size,
    Malformed,
    UnsupportedVersion,
    InvalidRequest,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireRequest {
    version: u16,
    operation: Operation,
    application: String,
    generation: String,
    destination: Ipv4Addr,
    port: u16,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    InspectTcp,
}

/// Parse exactly one complete JSON record. The future transport must enforce
/// the byte limit before allocating or reading a record.
pub fn parse(bytes: &[u8]) -> Result<Request, ProtocolError> {
    if bytes.is_empty() || bytes.len() > MAX_REQUEST_BYTES {
        return Err(ProtocolError::Size);
    }
    let wire: WireRequest = serde_json::from_slice(bytes)
        .map_err(|_| ProtocolError::Malformed)?;
    if wire.version != VERSION {
        return Err(ProtocolError::UnsupportedVersion);
    }
    let action = match wire.operation {
        Operation::InspectTcp => NetworkAction::ConnectTcp,
    };
    // UID 1 is a structural validation placeholder only. It never leaves
    // this function and is not used in any authorization decision.
    let shape = NetworkGrant {
        enrollment: App {
            id: wire.application.clone(),
            uid: 1,
            generation: wire.generation.clone(),
        },
        destination: wire.destination,
        port: wire.port,
        action,
    };
    if !shape.valid() {
        return Err(ProtocolError::InvalidRequest);
    }
    Ok(Request {
        application: wire.application,
        generation: wire.generation,
        destination: wire.destination,
        port: wire.port,
        action,
    })
}

/// Fixed response records disclose no enrollment or endpoint information.
/// Even GrantMatches is an observation, not an activation credential.
pub fn response(decision: Decision) -> &'static [u8] {
    match decision {
        Decision::GrantMatches => br#"{"version":1,"decision":"grant_matches"}"#,
        Decision::Denied => br#"{"version":1,"decision":"denied"}"#,
        Decision::Unavailable => br#"{"version":1,"decision":"unavailable"}"#,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"{"version":1,"operation":"inspect_tcp","application":"reader","generation":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","destination":"10.77.20.2","port":8443}"#;

    #[test]
    fn exact_request_parses() {
        let request = parse(VALID.as_bytes()).unwrap();
        assert_eq!(request.application, "reader");
        assert_eq!(request.port, 8443);
        assert_eq!(request.destination, Ipv4Addr::new(10, 77, 20, 2));
        assert_eq!(request.action, NetworkAction::ConnectTcp);
    }

    #[test]
    fn rejects_identity_injection_and_ambiguous_records() {
        for input in [
            VALID.replace(r#""version":1"#, r#""version":1,"uid":901"#),
            VALID.replace(r#""version":1"#, r#""version":1,"version":1"#),
            VALID.replace("inspect_tcp", "activate"),
            format!("{VALID}{VALID}"),
            VALID.replace("8443", "65536"),
        ] {
            assert_eq!(parse(input.as_bytes()), Err(ProtocolError::Malformed));
        }
        assert_eq!(parse(&[0xff]), Err(ProtocolError::Malformed));
        assert_eq!(parse(&[]), Err(ProtocolError::Size));
        assert_eq!(parse(&[b' '; MAX_REQUEST_BYTES + 1]), Err(ProtocolError::Size));
    }

    #[test]
    fn rejects_invalid_version_and_endpoint() {
        assert_eq!(
            parse(VALID.replace(r#""version":1"#, r#""version":2"#).as_bytes()),
            Err(ProtocolError::UnsupportedVersion)
        );
        for input in [
            VALID.replace("reader", "../reader"),
            VALID.replace("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "bad"),
            VALID.replace("10.77.20.2", "8.8.8.8"),
            VALID.replace("8443", "0"),
        ] {
            assert_eq!(parse(input.as_bytes()), Err(ProtocolError::InvalidRequest));
        }
    }

    #[test]
    fn replies_are_fixed_and_versioned() {
        for (decision, expected) in [
            (Decision::GrantMatches, "grant_matches"),
            (Decision::Denied, "denied"),
            (Decision::Unavailable, "unavailable"),
        ] {
            let value: serde_json::Value = serde_json::from_slice(response(decision)).unwrap();
            assert_eq!(value["version"], 1);
            assert_eq!(value["decision"], expected);
            assert_eq!(value.as_object().unwrap().len(), 2);
        }
    }
}
