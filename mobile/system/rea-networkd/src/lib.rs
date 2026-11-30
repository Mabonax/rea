mod authorization;
mod backend;
pub mod broker;
pub mod broker_credentials;
pub mod broker_protocol;
pub mod broker_transport;
mod configuration;
pub mod dbus;
mod service;

pub use authorization::{Request, TrustedCaller};
pub use backend::SessionFailure;
pub use configuration::Config;
pub use service::{
    BackendKind, BootScope, Event, EventKind, OfflineRecovery, Recovery, ResourceCounters,
    ResourcePolicy, ResourceSample, Service, ServiceState, SessionId, SessionView, Telemetry,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Configuration,
    ProductionDisabled,
    NotReady,
    Denied,
    Registry,
    Capacity,
    Duplicate,
    UnknownSession,
    Activation,
    Recovery,
    InvalidTransition,
    Timeout,
    BootIdentity,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Configuration => "invalid daemon configuration",
            Self::ProductionDisabled => "production network activation is disabled",
            Self::NotReady => "network daemon is not ready",
            Self::Denied => "network permission denied",
            Self::Registry => "trusted network registry unavailable",
            Self::Capacity => "network session capacity exhausted",
            Self::Duplicate => "application identity already owns a session",
            Self::UnknownSession => "unknown network session",
            Self::Activation => "network session activation failed",
            Self::Recovery => "network ownership remains unresolved",
            Self::InvalidTransition => "invalid network service transition",
            Self::Timeout => "network operation timed out",
            Self::BootIdentity => "invalid daemon boot identity",
        })
    }
}

impl std::error::Error for Error {}
