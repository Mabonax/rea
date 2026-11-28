//! Network policy contracts only. No network access is enabled by this module.
use crate::enrollment::App;
use std::net::Ipv4Addr;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NetworkAction {
    ConnectTcp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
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
}
