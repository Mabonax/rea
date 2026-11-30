//! Initial read-only system-bus boundary. No session mutation or kernel access.
use zbus::{Connection, fdo, message::Header, names::BusName};

pub const BUS_NAME: &str = "org.realinux.Mobile1.Network";
pub const PATH: &str = "/org/realinux/Mobile1/Network";

pub struct NetworkStatus {
    admin_uid: u32,
}

impl NetworkStatus {
    pub fn new(admin_uid: u32) -> Result<Self, crate::Error> {
        if admin_uid == 0 || admin_uid == u32::MAX {
            return Err(crate::Error::Configuration);
        }
        Ok(Self { admin_uid })
    }

    fn require_admin(&self, uid: Option<u32>) -> fdo::Result<()> {
        if uid == Some(self.admin_uid) {
            return Ok(());
        }
        rea_audit::record_component("rea-networkd", "ipc.denied", &[]);
        Err(fdo::Error::AccessDenied("network status requires administrator".into()))
    }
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
        Ok(("ready_offline".into(), false))
    }

    async fn get_capabilities(
        &self,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<Vec<String>> {
        self.require_admin(verified_uid(connection, &header).await)?;
        Ok(vec!["offline-status".into()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_configured_nonroot_admin_is_allowed() {
        assert!(NetworkStatus::new(0).is_err());
        assert!(NetworkStatus::new(u32::MAX).is_err());
        let status = NetworkStatus::new(1000).unwrap();
        assert!(status.require_admin(Some(1000)).is_ok());
        for uid in [None, Some(0), Some(999), Some(u32::MAX)] {
            assert!(status.require_admin(uid).is_err());
        }
    }
}
