//! Registry-backed supervisor adapter. Kernel operations remain a separate
//! trusted, session-bound driver. No production driver is installed here.
use crate::{
    enrollment::{App, valid_id},
    network::NetworkGrant,
    network_lifecycle::Step,
    network_registry::NetworkRegistry,
    network_supervisor::Backend,
};
use std::{io, path::PathBuf};

pub trait SessionDriver {
    fn execute(&mut self, step: Step, rules: Option<&str>) -> io::Result<()>;
    fn disconnect(&mut self) -> io::Result<()>;
    fn stop(&mut self) -> io::Result<()>;
}

pub struct RegistryBackend<D> {
    driver: D,
    base: PathBuf,
    id: String,
    uid: u32,
    admin_uid: u32,
    daemon_uid: u32,
}

impl<D: SessionDriver> RegistryBackend<D> {
    /// Trusted construction only. The caller must serialize all operations
    /// with enrollment changes and keep this driver bound to the session.
    pub fn new(
        driver: D,
        base: PathBuf,
        app: &App,
        admin_uid: u32,
        daemon_uid: u32,
    ) -> io::Result<Self> {
        if !base.is_absolute()
            || !valid_id(&app.id)
            || !app.valid()
            || [admin_uid, daemon_uid].contains(&app.uid)
            || admin_uid == 0
            || daemon_uid == 0
            || admin_uid == daemon_uid
        {
            return Err(io::Error::other("invalid backend binding"));
        }
        Ok(Self {
            driver,
            base,
            id: app.id.clone(),
            uid: app.uid,
            admin_uid,
            daemon_uid,
        })
    }
}

impl<D: SessionDriver> Backend for RegistryBackend<D> {
    type Error = io::Error;

    fn authorization(&mut self) -> io::Result<(App, NetworkGrant)> {
        NetworkRegistry::reload_authorization(
            &self.base,
            &self.id,
            Some(self.uid),
            self.admin_uid,
            self.daemon_uid,
        )
    }

    fn execute(&mut self, step: Step, rules: Option<&str>) -> io::Result<()> {
        self.driver.execute(step, rules)
    }

    fn emergency_disconnect(&mut self) -> io::Result<()> {
        self.driver.disconnect()
    }

    fn emergency_stop(&mut self) -> io::Result<()> {
        self.driver.stop()
    }
}
