//! Authorization-only broker contract. No listener, delegation or executor.
use crate::{
    Error, Request, TrustedCaller,
    authorization::{HostRegistry, Registry, authorize},
};

/// A positive result is an observation, not a reusable activation token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    GrantMatches,
    Denied,
    Unavailable,
}

pub struct AuthorizationBroker {
    registry: Box<dyn Registry>,
    admin_uid: u32,
    daemon_uid: u32,
}

impl AuthorizationBroker {
    /// Intended for a future independently authenticated privileged process.
    /// Constructing this object neither elevates privileges nor opens IPC.
    pub fn host(admin_uid: u32, daemon_uid: u32) -> Result<Self, Error> {
        Ok(Self {
            registry: Box::new(HostRegistry::new(admin_uid, daemon_uid)?),
            admin_uid,
            daemon_uid,
        })
    }

    #[cfg(test)]
    /// Inspect a request on a directly accepted Unix connection. A future
    /// listener must own the socket and read the request from that same
    /// connection; this method does not implement framing or a listener.
    pub fn inspect_peer(
        &self,
        socket: &std::os::unix::net::UnixStream,
        request: &Request,
    ) -> Decision {
        match TrustedCaller::from_socket(socket) {
            Ok(caller) => self.inspect(request, caller),
            Err(_) => Decision::Denied,
        }
    }

    #[cfg(test)]
    pub(crate) fn test_registry(registry: Box<dyn Registry>, admin_uid: u32, daemon_uid: u32) -> Self {
        Self { registry, admin_uid, daemon_uid }
    }

    /// The opaque caller must originate from a trusted transport.
    /// No caller-supplied UID or forwarded daemon assertion is accepted.
    pub fn inspect(&self, request: &Request, caller: TrustedCaller) -> Decision {
        if [0, u32::MAX, self.admin_uid, self.daemon_uid].contains(&caller.uid()) {
            return Decision::Denied;
        }
        match authorize(self.registry.as_ref(), request, &caller) {
            Ok(_) => Decision::GrantMatches,
            Err(Error::Denied) => Decision::Denied,
            Err(_) => Decision::Unavailable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rea_policy::{
        enrollment::App,
        network::{NetworkAction, NetworkGrant},
    };
    use std::net::Ipv4Addr;

    struct FixedRegistry(Result<(App, NetworkGrant), Error>);

    impl Registry for FixedRegistry {
        fn reload(&self, _app: &str, _uid: u32) -> Result<(App, NetworkGrant), Error> {
            self.0.clone()
        }
    }

    fn request() -> Request {
        Request {
            application: "reader".into(),
            generation: "a".repeat(32),
            destination: Ipv4Addr::new(10, 77, 20, 2),
            port: 8443,
            action: NetworkAction::ConnectTcp,
        }
    }

    fn broker(result: Result<(App, NetworkGrant), Error>) -> AuthorizationBroker {
        AuthorizationBroker {
            registry: Box::new(FixedRegistry(result)),
            admin_uid: 1000,
            daemon_uid: 999,
        }
    }

    #[test]
    fn exact_grant_and_original_identity_required() {
        let request = request();
        let app = App {
            id: request.application.clone(),
            uid: 901,
            generation: request.generation.clone(),
        };
        let grant = NetworkGrant {
            enrollment: app.clone(),
            destination: request.destination,
            port: request.port,
            action: request.action,
        };
        let broker = broker(Ok((app, grant)));
        let peer = TrustedCaller::test_peer(901);
        assert_eq!(broker.inspect(&request, peer), Decision::GrantMatches);
        for uid in [0, 902, 999, 1000, u32::MAX] {
            assert_eq!(
                broker.inspect(&request, TrustedCaller::test_peer(uid)),
                Decision::Denied
            );
        }
        let mut changed = request.clone();
        changed.generation = "b".repeat(32);
        assert_eq!(broker.inspect(&changed, peer), Decision::Denied);
        changed = request.clone();
        changed.port = 443;
        assert_eq!(broker.inspect(&changed, peer), Decision::Denied);
        changed = request.clone();
        changed.application = "writer".into();
        assert_eq!(broker.inspect(&changed, peer), Decision::Denied);
        changed = request;
        changed.destination = Ipv4Addr::LOCALHOST;
        assert_eq!(broker.inspect(&changed, peer), Decision::Denied);
    }

    #[test]
    fn local_socket_identity_is_kernel_supplied() {
        let (server, _client) = std::os::unix::net::UnixStream::pair().unwrap();
        let peer = TrustedCaller::from_socket(&server).unwrap();
        // SAFETY: geteuid takes no pointers and has no side effects.
        let uid = unsafe { libc::geteuid() };
        assert_eq!(peer.uid(), uid);
        let request = request();
        let app = App {
            id: request.application.clone(),
            uid: if uid == 901 { 902 } else { 901 },
            generation: request.generation.clone(),
        };
        let grant = NetworkGrant {
            enrollment: app.clone(),
            destination: request.destination,
            port: request.port,
            action: request.action,
        };
        assert_eq!(
            broker(Ok((app, grant))).inspect_peer(&server, &request),
            Decision::Denied
        );
    }

    #[test]
    fn missing_or_unavailable_registry_never_matches() {
        let peer = TrustedCaller::test_peer(901);
        assert_eq!(
            broker(Err(Error::Denied)).inspect(&request(), peer),
            Decision::Denied
        );
        assert_eq!(
            broker(Err(Error::Registry)).inspect(&request(), peer),
            Decision::Unavailable
        );
        assert!(AuthorizationBroker::host(0, 999).is_err());
        assert!(AuthorizationBroker::host(999, 999).is_err());
    }
}
