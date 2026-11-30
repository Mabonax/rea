//! Initial read-only system-bus boundary. No session mutation or kernel access.
use crate::{Service, ServiceState, Telemetry};
use rea_policy::enrollment::Enrollments;
use std::{path::Path, sync::{Arc, RwLock}};
use zbus::{Connection, fdo, message::Header, names::BusName};

pub const BUS_NAME: &str = "org.realinux.Mobile1.Network";
pub const PATH: &str = "/org/realinux/Mobile1/Network";

#[derive(Clone, Copy)]
struct Snapshot {
    state: ServiceState,
    telemetry: Option<Telemetry>,
}

/// Only the service owner publishes snapshots. The IPC object cannot mutate
/// the single-threaded supervisor or access its registry.
#[derive(Clone)]
pub struct StatusPublisher(Arc<RwLock<Snapshot>>);

impl StatusPublisher {
    pub fn new(service: &Service) -> Self {
        Self(Arc::new(RwLock::new(Snapshot {
            state: service.state(),
            telemetry: service.telemetry(),
        })))
    }

    pub fn publish(&self, service: &Service) -> Result<(), crate::Error> {
        let mut snapshot = self.0.write().map_err(|_| crate::Error::NotReady)?;
        *snapshot = Snapshot {
            state: service.state(),
            telemetry: service.telemetry(),
        };
        Ok(())
    }

    fn read(&self) -> fdo::Result<Snapshot> {
        self.0.read().map(|value| *value)
            .map_err(|_| fdo::Error::Failed("network state unavailable".into()))
    }
}

fn state_name(state: ServiceState) -> &'static str {
    match state {
        ServiceState::Initializing => "initializing",
        ServiceState::ValidatingConfiguration => "validating_configuration",
        ServiceState::Reconciling => "reconciling",
        ServiceState::ReadyOffline => "ready_offline",
        ServiceState::ShuttingDown => "shutting_down",
        ServiceState::Stopped => "stopped",
        ServiceState::Quarantined => "quarantined",
        ServiceState::Failed => "failed",
    }
}

pub struct NetworkStatus {
    admin_uid: u32,
    daemon_uid: u32,
    publisher: StatusPublisher,
}

impl NetworkStatus {
    pub fn new(admin_uid: u32, daemon_uid: u32, publisher: StatusPublisher) -> Result<Self, crate::Error> {
        if admin_uid == daemon_uid || [admin_uid, daemon_uid].iter().any(|&uid| uid == 0 || uid == u32::MAX) {
            return Err(crate::Error::Configuration);
        }
        Ok(Self { admin_uid, daemon_uid, publisher })
    }

    fn application_uid(&self, uid: Option<u32>) -> fdo::Result<u32> {
        uid.filter(|uid| ![0, u32::MAX, self.admin_uid, self.daemon_uid].contains(uid))
            .ok_or_else(application_denied)
    }

    fn require_admin(&self, uid: Option<u32>) -> fdo::Result<()> {
        if uid == Some(self.admin_uid) {
            return Ok(());
        }
        rea_audit::record_component("rea-networkd", "ipc.denied", &[]);
        Err(fdo::Error::AccessDenied("network status requires administrator".into()))
    }
}

fn application_denied() -> fdo::Error {
    rea_audit::record_component("rea-networkd", "ipc.application_denied", &[]);
    fdo::Error::AccessDenied("application status unavailable".into())
}

async fn verified_uid(connection: &Connection, header: &Header<'_>) -> Option<u32> {
    let sender = header.sender()?.to_owned();
    let bus = fdo::DBusProxy::new(connection).await.ok()?;
    bus.get_connection_unix_user(BusName::Unique(sender)).await.ok()
}

#[zbus::interface(name = "org.realinux.Mobile1.Network")]
impl NetworkStatus {
    async fn get_status(
        &self,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<(String, bool)> {
        self.require_admin(verified_uid(connection, &header).await)?;
        Ok((state_name(self.publisher.read()?.state).into(), false))
    }

    async fn get_capabilities(
        &self,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<Vec<String>> {
        self.require_admin(verified_uid(connection, &header).await)?;
        let mut capabilities = vec!["offline-status".into()];
        if self.publisher.read()?.telemetry.is_some() {
            capabilities.push("offline-telemetry".into());
        }
        Ok(capabilities)
    }
    /// An enrollment observation only. The unprivileged daemon cannot read
    /// root-only network grants or acquire the administrative enrollment lock.
    /// Never use this observation as a grant or session authorization.
    async fn get_my_network_status(
        &self,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<(String, String, bool)> {
        let uid = self.application_uid(verified_uid(connection, &header).await)?;
        if self.publisher.read()?.state != ServiceState::ReadyOffline {
            return Err(application_denied());
        }
        let enrollments = Enrollments::load(
            Path::new("/etc/rea-core/apps"), self.admin_uid, self.daemon_uid,
        ).map_err(|_| application_denied())?;
        let app = enrollments.for_uid(uid).ok_or_else(application_denied)?;
        // The only permission result exposed here is the effective offline
        // activation capability. No root grant existence or endpoint leaks.
        Ok((app.id.clone(), "grant_unavailable".into(), false))
    }

    /// Counts are service-owned; no simulated or measured kernel samples are
    /// exposed by this offline transport.
    async fn get_telemetry(
        &self,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<(u64, u64, u64, u64, u64, u64, u64)> {
        self.require_admin(verified_uid(connection, &header).await)?;
        let t = self.publisher.read()?.telemetry.ok_or_else(|| {
            fdo::Error::NotSupported("telemetry disabled".into())
        })?;
        Ok((
            t.active_sessions as u64,
            t.quarantined_sessions as u64,
            t.authorization_requests,
            t.authorization_denials,
            t.activation_failures,
            t.recovery_attempts,
            t.recovery_failures,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service() -> Service {
        Service::offline(
            crate::Config::default(),
            crate::BootScope::parse(
                "11111111-1111-1111-1111-111111111111",
                "22222222-2222-2222-2222-222222222222",
            ).unwrap(),
            |_| {},
        )
    }

    #[test]
    fn snapshot_tracks_owner_transitions() {
        let mut service = service();
        let publisher = StatusPublisher::new(&service);
        assert_eq!(publisher.read().unwrap().state, ServiceState::Initializing);
        service.start().unwrap();
        publisher.publish(&service).unwrap();
        let ready = publisher.read().unwrap();
        assert_eq!(ready.state, ServiceState::ReadyOffline);
        assert_eq!(ready.telemetry.unwrap().recovery_attempts, 1);
        service.begin_shutdown().unwrap();
        publisher.publish(&service).unwrap();
        assert_eq!(publisher.read().unwrap().state, ServiceState::ShuttingDown);
        service.finish_shutdown().unwrap();
        publisher.publish(&service).unwrap();
        assert_eq!(publisher.read().unwrap().state, ServiceState::Stopped);
    }

    #[test]
    fn only_configured_nonroot_admin_is_allowed() {
        let service = service();
        let publisher = StatusPublisher::new(&service);
        assert!(NetworkStatus::new(0, 999, publisher.clone()).is_err());
        assert!(NetworkStatus::new(u32::MAX, 999, publisher.clone()).is_err());
        let status = NetworkStatus::new(1000, 999, publisher).unwrap();
        assert!(status.require_admin(Some(1000)).is_ok());
        assert_eq!(status.application_uid(Some(901)).unwrap(), 901);
        for uid in [None, Some(0), Some(999), Some(1000), Some(u32::MAX)] {
            assert!(status.application_uid(uid).is_err());
        }
        for uid in [None, Some(0), Some(999), Some(u32::MAX)] {
            assert!(status.require_admin(uid).is_err());
        }
    }
}
