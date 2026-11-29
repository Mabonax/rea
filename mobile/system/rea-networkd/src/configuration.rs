use serde::Deserialize;
use std::{io::Read, time::Duration};

use crate::Error;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub schema_version: u16,
    pub production_networking_enabled: bool,
    pub maximum_sessions: usize,
    pub maximum_sessions_per_application: usize,
    pub authorization_recheck_ms: u64,
    pub activation_timeout_ms: u64,
    pub shutdown_timeout_ms: u64,
    pub recovery_timeout_ms: u64,
    pub telemetry_enabled: bool,
    pub audit_enabled: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: 1,
            production_networking_enabled: false,
            maximum_sessions: 16,
            maximum_sessions_per_application: 2,
            authorization_recheck_ms: 1000,
            activation_timeout_ms: 5000,
            shutdown_timeout_ms: 10000,
            recovery_timeout_ms: 5000,
            telemetry_enabled: true,
            audit_enabled: true,
        }
    }
}

impl Config {
    pub fn read(mut input: impl Read) -> Result<Self, Error> {
        const LIMIT: u64 = 4096;
        let mut bytes = Vec::new();
        input
            .by_ref()
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Configuration)?;
        if bytes.len() > LIMIT as usize {
            return Err(Error::Configuration);
        }
        let config: Self = serde_json::from_slice(&bytes).map_err(|_| Error::Configuration)?;
        config.validate()?;
        Ok(config)
    }

    pub(crate) fn validate(&self) -> Result<(), Error> {
        if self.production_networking_enabled {
            return Err(Error::ProductionDisabled);
        }
        if self.schema_version != 1
            || !(1..=64).contains(&self.maximum_sessions)
            || !(1..=self.maximum_sessions).contains(&self.maximum_sessions_per_application)
            || ![
                self.authorization_recheck_ms,
                self.activation_timeout_ms,
                self.shutdown_timeout_ms,
                self.recovery_timeout_ms,
            ]
            .into_iter()
            .all(|ms| (10..=60_000).contains(&ms))
        {
            return Err(Error::Configuration);
        }
        Ok(())
    }

    pub fn recheck_interval(&self) -> Duration {
        Duration::from_millis(self.authorization_recheck_ms)
    }
}
