//! Network policy contracts only. No network access is enabled by this module.
use crate::enrollment::App;
use serde::{Deserialize, Serialize};
use std::{fmt::Write as _, net::Ipv4Addr};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkAction {
    ConnectTcp,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkGrant {
    pub enrollment: App,
    pub destination: Ipv4Addr,
    pub port: u16,
    pub action: NetworkAction,
}

fn supported_destination(ip: Ipv4Addr) -> bool {
    // First enforcement target is a dedicated private test subnet only.
    let [a, b, c, d] = ip.octets();
    a == 10 && b == 77 && c == 20 && (2..=254).contains(&d)
}

impl NetworkGrant {
    pub fn valid(&self) -> bool {
        self.enrollment.valid() && supported_destination(self.destination) && self.port != 0
    }

    pub fn permits(
        &self,
        current: &App,
        verified_uid: Option<u32>,
        destination: Ipv4Addr,
        port: u16,
        action: NetworkAction,
    ) -> bool {
        self.valid()
            && current.valid()
            && verified_uid == Some(current.uid)
            && &self.enrollment == current
            && self.destination == destination
            && self.port == port
            && self.action == action
    }
}

/// Render a complete, default-deny fixture ruleset only after authorization.
/// The caller must install this atomically in the dedicated namespace.
/// No shell execution, namespace mutation or grant persistence occurs here.
pub fn fixture_rules(
    current: &App,
    verified_uid: Option<u32>,
    grant: Option<&NetworkGrant>,
) -> String {
    let mut input = String::new();
    let mut output = String::new();
    if let Some(g) = grant.filter(|g| {
        g.permits(
            current,
            verified_uid,
            g.destination,
            g.port,
            NetworkAction::ConnectTcp,
        )
    }) {
        writeln!(
            input,
            "        ip saddr {} tcp sport {} ct state established accept",
            g.destination, g.port
        )
        .expect("writing to String cannot fail");
        writeln!(
            output,
            "        meta skuid {} ip daddr {} tcp dport {} ct state {{ new, established }} accept",
            current.uid, g.destination, g.port
        )
        .expect("writing to String cannot fail");
    }
    format!(
        "table inet rea_app {{\n    chain input {{\n        type filter hook input priority 0; policy drop;\n{input}    }}\n    chain output {{\n        type filter hook output priority 0; policy drop;\n{output}    }}\n    chain forward {{\n        type filter hook forward priority 0; policy drop;\n    }}\n}}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        App {
            id: "reader".into(),
            uid: 901,
            generation: "a".repeat(32),
        }
    }

    fn grant() -> NetworkGrant {
        NetworkGrant {
            enrollment: app(),
            destination: Ipv4Addr::new(10, 77, 20, 2),
            port: 8443,
            action: NetworkAction::ConnectTcp,
        }
    }

    #[test]
    fn exact_enrollment_and_endpoint_are_required() {
        let g = grant();
        let a = app();
        let allowed = |current: &App, uid, ip, port| {
            g.permits(current, uid, ip, port, NetworkAction::ConnectTcp)
        };
        assert!(allowed(&a, Some(901), g.destination, 8443));
        assert!(!allowed(&a, None, g.destination, 8443));
        assert!(!allowed(&a, Some(902), g.destination, 8443));
        assert!(!allowed(&a, Some(901), g.destination, 443));
        assert!(!allowed(&a, Some(901), Ipv4Addr::new(10, 77, 20, 3), 8443));
        let mut replaced = a.clone();
        replaced.generation = "b".repeat(32);
        assert!(!allowed(&replaced, Some(901), g.destination, 8443));
        replaced = a;
        replaced.id = "writer".into();
        assert!(!allowed(&replaced, Some(901), g.destination, 8443));
    }

    #[test]
    fn unsupported_destinations_and_invalid_grants_fail_closed() {
        for ip in [
            Ipv4Addr::UNSPECIFIED,
            Ipv4Addr::LOCALHOST,
            Ipv4Addr::BROADCAST,
            Ipv4Addr::new(1, 1, 1, 1),
            Ipv4Addr::new(10, 77, 20, 0),
            Ipv4Addr::new(10, 77, 20, 1),
            Ipv4Addr::new(10, 77, 20, 255),
        ] {
            let mut g = grant();
            g.destination = ip;
            assert!(!g.valid());
        }
        let mut g = grant();
        g.port = 0;
        assert!(!g.valid());
        g.port = 8443;
        g.enrollment.uid = 0;
        assert!(!g.valid());
    }

    #[test]
    fn rules_are_uid_bound_and_fail_closed() {
        let g = grant();
        let a = app();
        let deny = fixture_rules(&a, Some(a.uid), None);
        assert_eq!(deny.matches("policy drop;").count(), 3);
        assert!(!deny.contains("accept"));
        let allow = fixture_rules(&a, Some(a.uid), Some(&g));
        assert!(allow.contains("meta skuid 901 ip daddr 10.77.20.2 tcp dport 8443"));
        assert!(allow.contains("ip saddr 10.77.20.2 tcp sport 8443"));
        assert_eq!(allow.matches("policy drop;").count(), 3);
        assert_eq!(fixture_rules(&a, Some(902), Some(&g)), deny);
        assert_eq!(fixture_rules(&a, None, Some(&g)), deny);
        let mut replaced = a;
        replaced.generation = "b".repeat(32);
        assert_eq!(fixture_rules(&replaced, Some(901), Some(&g)), deny);
        let mut invalid = g;
        invalid.port = 0;
        assert_eq!(fixture_rules(&replaced, Some(901), Some(&invalid)), deny);
    }
}
