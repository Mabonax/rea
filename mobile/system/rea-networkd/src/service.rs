use crate::{
    Config, Error, Request, TrustedCaller,
    authorization::{HostRegistry, Registry, authorize},
    backend::{SessionBackend, SessionFailure},
};
use rea_policy::{
    network::NetworkGrant,
    network_supervisor::{Outcome, Supervisor},
};
use std::{
    cell::Cell,
    collections::BTreeMap,
    fmt, fs,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServiceState {
    Initializing,
    ValidatingConfiguration,
    Reconciling,
    ReadyOffline,
    ShuttingDown,
    Stopped,
    Quarantined,
    Failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EventKind {
    Initialization,
    ConfigurationValidated,
    Ready,
    SessionRequested,
    AuthorizationAllowed,
    AuthorizationDenied,
    SessionActivated,
    SessionRevoked,
    SessionClosed,
    RecoveryAttempt,
    RecoveryFailed,
    Quarantine,
    Shutdown,
    Failed,
}

impl EventKind {
    fn id(self) -> &'static str {
        match self {
            Self::Initialization => "service.initializing",
            Self::ConfigurationValidated => "configuration.validated",
            Self::Ready => "service.ready_offline",
            Self::SessionRequested => "session.requested",
            Self::AuthorizationAllowed => "authorization.allowed",
            Self::AuthorizationDenied => "authorization.denied",
            Self::SessionActivated => "session.activated",
            Self::SessionRevoked => "session.revoked",
            Self::SessionClosed => "session.closed",
            Self::RecoveryAttempt => "recovery.attempt",
            Self::RecoveryFailed => "recovery.failed",
            Self::Quarantine => "ownership.quarantined",
            Self::Shutdown => "service.stopped",
            Self::Failed => "service.failed",
        }
    }
}

#[derive(Debug)]
pub struct Event<'a> {
    pub kind: EventKind,
    pub session: Option<SessionId>,
    pub application: Option<&'a str>,
}

impl Event<'_> {
    pub fn journal(&self) {
        let mut fields = Vec::with_capacity(2);
        let session = self.session.map(|id| id.to_string());
        if let Some(id) = session.as_deref() {
            fields.push(("session_id", id));
        }
        if let Some(app) = self.application {
            fields.push(("application", app));
        }
        rea_audit::record_component("rea-networkd", self.kind.id(), &fields);
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ResourceSample {
    pub cpu_throttles: u64,
    pub memory_exhaustions: u64,
    pub task_denials: u64,
    pub storage_read_bytes: u64,
    pub storage_write_bytes: u64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ResourceCounters {
    #[default]
    Unavailable,
    Simulated(ResourceSample),
    Measured(ResourceSample),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Telemetry {
    pub active_sessions: usize,
    pub quarantined_sessions: usize,
    pub authorization_requests: u64,
    pub authorization_denials: u64,
    pub activation_failures: u64,
    pub recovery_attempts: u64,
    pub recovery_failures: u64,
    pub resources: ResourceCounters,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BootScope {
    boot: [u8; 16],
    instance: [u8; 16],
}

fn uuid(input: &str) -> Result<[u8; 16], Error> {
    if input.len() != 36
        || [8, 13, 18, 23]
            .into_iter()
            .any(|i| input.as_bytes()[i] != b'-')
    {
        return Err(Error::BootIdentity);
    }
    let hex: Vec<_> = input
        .bytes()
        .enumerate()
        .filter_map(|(i, byte)| (![8, 13, 18, 23].contains(&i)).then_some(byte))
        .collect();
    let mut bytes = [0; 16];
    for (out, pair) in bytes.iter_mut().zip(hex.chunks_exact(2)) {
        let digit = |byte: u8| match byte {
            b'0'..=b'9' => Ok(byte - b'0'),
            b'a'..=b'f' => Ok(byte - b'a' + 10),
            _ => Err(Error::BootIdentity),
        };
        *out = digit(pair[0])? * 16 + digit(pair[1])?;
    }
    if bytes == [0; 16] {
        return Err(Error::BootIdentity);
    }
    Ok(bytes)
}

impl BootScope {
    pub fn parse(boot: &str, instance: &str) -> Result<Self, Error> {
        Ok(Self {
            boot: uuid(boot)?,
            instance: uuid(instance)?,
        })
    }

    pub fn local() -> Result<Self, Error> {
        let read = |path| fs::read_to_string(path).map_err(|_| Error::BootIdentity);
        Self::parse(
            read("/proc/sys/kernel/random/boot_id")?.trim(),
            read("/proc/sys/kernel/random/uuid")?.trim(),
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SessionId {
    instance: [u8; 16],
    sequence: u64,
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.instance {
            write!(f, "{byte:02x}")?;
        }
        write!(f, "-{}", self.sequence)
    }
}

/// Startup implementations own discovery and must return failure for uncertain
/// ownership. The synchronous contract requires cooperative deadline compliance.
pub trait Recovery {
    fn reconcile(&mut self, scope: BootScope, deadline: Instant) -> Result<(), Error>;
}

pub struct OfflineRecovery;

impl Recovery for OfflineRecovery {
    fn reconcile(&mut self, _scope: BootScope, _deadline: Instant) -> Result<(), Error> {
        // This executable has never created kernel resources or persistent journals.
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackendKind {
    Offline,
    Simulated,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResourcePolicy {
    OfflineFixtureV1,
}

#[derive(Clone, Debug)]
pub struct SessionView {
    pub id: SessionId,
    pub boot: [u8; 16],
    pub created: Instant,
    pub permission: NetworkGrant,
    pub resource_policy: ResourcePolicy,
    pub backend: BackendKind,
    pub outcome: Outcome,
    pub failure: Option<SessionFailure>,
}

struct Session {
    grant: NetworkGrant,
    created: Instant,
    supervisor: Supervisor<SessionBackend>,
    backend: BackendKind,
    outcome: Outcome,
    failure: Rc<Cell<Option<SessionFailure>>>,
    deadline: Rc<Cell<Instant>>,
    authorization_error: Rc<Cell<Option<Error>>>,
    next_check: Instant,
}

struct UnavailableRegistry;

impl Registry for UnavailableRegistry {
    fn reload(
        &self,
        _app: &str,
        _uid: u32,
    ) -> Result<(rea_policy::enrollment::App, NetworkGrant), Error> {
        Err(Error::Registry)
    }
}

pub struct Service {
    config: Config,
    boot: BootScope,
    state: ServiceState,
    registry: Rc<dyn Registry>,
    owner: Box<dyn Recovery>,
    audit: Box<dyn FnMut(Event<'_>)>,
    counters: Telemetry,
    sessions: BTreeMap<SessionId, Session>,
    sequence: u64,
    #[cfg(test)]
    next_simulation: Option<crate::backend::Simulation>,
}

impl Service {
    pub fn offline(
        config: Config,
        boot: BootScope,
        audit: impl FnMut(Event<'_>) + 'static,
    ) -> Self {
        Self::new(
            config,
            boot,
            Rc::new(UnavailableRegistry),
            OfflineRecovery,
            audit,
        )
    }

    /// For a trusted, locally configured integration. It still uses the offline
    /// executor and creates neither a listener nor any privileged resources.
    pub fn with_host_registry(
        config: Config,
        boot: BootScope,
        admin_uid: u32,
        daemon_uid: u32,
        recovery: impl Recovery + 'static,
        audit: impl FnMut(Event<'_>) + 'static,
    ) -> Result<Self, Error> {
        Ok(Self::new(
            config,
            boot,
            Rc::new(HostRegistry::new(admin_uid, daemon_uid)?),
            recovery,
            audit,
        ))
    }

    fn new(
        config: Config,
        boot: BootScope,
        registry: Rc<dyn Registry>,
        recovery: impl Recovery + 'static,
        audit: impl FnMut(Event<'_>) + 'static,
    ) -> Self {
        Self {
            config,
            boot,
            state: ServiceState::Initializing,
            registry,
            owner: Box::new(recovery),
            audit: Box::new(audit),
            counters: Telemetry::default(),
            sessions: BTreeMap::new(),
            sequence: 0,
            #[cfg(test)]
            next_simulation: None,
        }
    }

    pub fn state(&self) -> ServiceState {
        self.state
    }

    fn emit(&mut self, kind: EventKind, session: Option<SessionId>, app: Option<&str>) {
        if self.config.audit_enabled {
            (self.audit)(Event {
                kind,
                session,
                application: app.filter(|app| rea_policy::enrollment::valid_id(app)),
            });
        }
    }

    pub fn start(&mut self) -> Result<(), Error> {
        if self.state != ServiceState::Initializing {
            return Err(Error::InvalidTransition);
        }
        self.emit(EventKind::Initialization, None, None);
        self.state = ServiceState::ValidatingConfiguration;
        if let Err(error) = self.config.validate() {
            self.state = ServiceState::Failed;
            self.emit(EventKind::Failed, None, None);
            return Err(error);
        }
        self.emit(EventKind::ConfigurationValidated, None, None);
        self.state = ServiceState::Reconciling;
        self.note_recovery(None, None);
        let deadline = Instant::now() + Duration::from_millis(self.config.recovery_timeout_ms);
        let result = self.owner.reconcile(self.boot, deadline);
        if result.is_err() || Instant::now() >= deadline {
            self.state = ServiceState::Quarantined;
            self.note_quarantine(None, None);
            return Err(result.err().unwrap_or(Error::Timeout));
        }
        self.state = ServiceState::ReadyOffline;
        self.emit(EventKind::Ready, None, None);
        Ok(())
    }

    fn note_denial(&mut self, id: Option<SessionId>, app: Option<&str>) {
        self.counters.authorization_denials = self.counters.authorization_denials.saturating_add(1);
        self.emit(EventKind::AuthorizationDenied, id, app);
    }

    fn note_recovery(&mut self, id: Option<SessionId>, app: Option<&str>) {
        self.counters.recovery_attempts = self.counters.recovery_attempts.saturating_add(1);
        self.emit(EventKind::RecoveryAttempt, id, app);
    }

    fn note_quarantine(&mut self, id: Option<SessionId>, app: Option<&str>) {
        self.counters.recovery_failures = self.counters.recovery_failures.saturating_add(1);
        self.emit(EventKind::RecoveryFailed, id, app);
        self.emit(EventKind::Quarantine, id, app);
    }

    pub fn request(&mut self, request: Request, caller: TrustedCaller) -> Result<SessionId, Error> {
        if self.state != ServiceState::ReadyOffline {
            return Err(Error::NotReady);
        }
        let app = rea_policy::enrollment::valid_id(&request.application)
            .then(|| request.application.clone());
        let app = app.as_deref();
        self.emit(EventKind::SessionRequested, None, app);
        self.counters.authorization_requests =
            self.counters.authorization_requests.saturating_add(1);
        let grant = match authorize(self.registry.as_ref(), &request, &caller) {
            Ok(grant) => grant,
            Err(error) => {
                self.note_denial(None, app);
                return Err(error);
            }
        };
        self.emit(EventKind::AuthorizationAllowed, None, app);
        self.check_capacity(&grant)?;
        self.sequence = self.sequence.checked_add(1).ok_or(Error::Capacity)?;
        let id = SessionId {
            instance: self.boot.instance,
            sequence: self.sequence,
        };
        let now = Instant::now();
        let mut backend = SessionBackend::offline(
            self.registry.clone(),
            request,
            caller,
            now + Duration::from_millis(self.config.activation_timeout_ms),
        );
        let backend_kind = self.select_backend(&mut backend);
        let mut session = Session {
            created: now,
            backend: backend_kind,
            outcome: Outcome::Closed,
            deadline: backend.deadline.clone(),
            authorization_error: backend.authorization_error.clone(),
            failure: backend.failure.clone(),
            next_check: now + self.config.recheck_interval(),
            supervisor: Supervisor::new(backend, &grant.enrollment, Some(caller.uid()), &grant)
                .ok_or(Error::Denied)?,
            grant,
        };
        session.outcome = session.supervisor.reconcile();
        if session.authorization_error.take().is_some() {
            self.note_denial(Some(id), app);
        }
        if session.outcome != Outcome::Running {
            self.note_recovery(Some(id), app);
        }
        match session.outcome {
            Outcome::Running => self.emit(EventKind::SessionActivated, Some(id), app),
            Outcome::Closed => self.emit(EventKind::SessionClosed, Some(id), app),
            Outcome::Quarantined { .. } => self.note_quarantine(Some(id), app),
        }
        let outcome = session.outcome;
        if outcome != Outcome::Closed {
            self.sessions.insert(id, session);
        }
        if outcome == Outcome::Running {
            return Ok(id);
        }
        self.counters.activation_failures = self.counters.activation_failures.saturating_add(1);
        if outcome == Outcome::Closed {
            Err(Error::Activation)
        } else {
            Err(Error::Recovery)
        }
    }

    fn select_backend(&mut self, backend: &mut SessionBackend) -> BackendKind {
        #[cfg(test)]
        if let Some(simulation) = self.next_simulation.take() {
            backend.simulate(simulation);
            return BackendKind::Simulated;
        }
        #[cfg(not(test))]
        let _ = backend;
        BackendKind::Offline
    }

    fn check_capacity(&self, grant: &NetworkGrant) -> Result<(), Error> {
        let mut count = 0;
        for session in self
            .sessions
            .values()
            .filter(|s| s.grant.enrollment.id == grant.enrollment.id)
        {
            // A former generation retains its ownership until containment is proven.
            if session.grant.enrollment != grant.enrollment || &session.grant == grant {
                return Err(Error::Duplicate);
            }
            count += 1;
        }
        if self.sessions.len() >= self.config.maximum_sessions
            || count >= self.config.maximum_sessions_per_application
        {
            return Err(Error::Capacity);
        }
        Ok(())
    }

    pub fn sessions(&self) -> impl Iterator<Item = SessionView> + '_ {
        self.sessions.iter().map(|(&id, s)| SessionView {
            id,
            boot: self.boot.boot,
            created: s.created,
            permission: s.grant.clone(),
            resource_policy: ResourcePolicy::OfflineFixtureV1,
            backend: s.backend,
            outcome: s.outcome,
            failure: s.failure.get(),
        })
    }

    pub fn telemetry(&self) -> Option<Telemetry> {
        self.config.telemetry_enabled.then(|| {
            let mut result = self.counters;
            for session in self.sessions.values() {
                match session.outcome {
                    Outcome::Running => result.active_sessions += 1,
                    Outcome::Quarantined { .. } => result.quarantined_sessions += 1,
                    Outcome::Closed => {}
                }
            }
            result
        })
    }

    pub fn recheck_due(&mut self) -> Result<(), Error> {
        if self.state != ServiceState::ReadyOffline {
            return Err(Error::NotReady);
        }
        let now = Instant::now();
        let due: Vec<_> = self
            .sessions
            .iter()
            .filter(|(_, s)| s.outcome == Outcome::Running && s.next_check <= now)
            .map(|(&id, _)| id)
            .collect();
        for id in due {
            self.drive(
                id,
                false,
                now + Duration::from_millis(self.config.recovery_timeout_ms),
            )?;
        }
        Ok(())
    }

    pub fn recover_session(&mut self, id: SessionId) -> Result<Outcome, Error> {
        if !matches!(
            self.state,
            ServiceState::ReadyOffline | ServiceState::Quarantined
        ) {
            return Err(Error::NotReady);
        }
        let session = self.sessions.get(&id).ok_or(Error::UnknownSession)?;
        if !matches!(session.outcome, Outcome::Quarantined { .. }) {
            return Err(Error::InvalidTransition);
        }
        self.drive(
            id,
            true,
            Instant::now() + Duration::from_millis(self.config.recovery_timeout_ms),
        )
    }

    pub fn revoke(&mut self, id: SessionId) -> Result<Outcome, Error> {
        if self.state != ServiceState::ReadyOffline {
            return Err(Error::NotReady);
        }
        self.drive(
            id,
            true,
            Instant::now() + Duration::from_millis(self.config.recovery_timeout_ms),
        )
    }

    fn drive(&mut self, id: SessionId, revoke: bool, deadline: Instant) -> Result<Outcome, Error> {
        let session = self.sessions.get_mut(&id).ok_or(Error::UnknownSession)?;
        let app = session.grant.enrollment.id.clone();
        session.deadline.set(deadline);
        let retry = matches!(session.outcome, Outcome::Quarantined { .. });
        if revoke {
            self.emit(
                if retry {
                    EventKind::RecoveryAttempt
                } else {
                    EventKind::SessionRevoked
                },
                Some(id),
                Some(&app),
            );
            if retry {
                self.counters.recovery_attempts = self.counters.recovery_attempts.saturating_add(1);
            }
        }
        let session = self.sessions.get_mut(&id).expect("owned session");
        let outcome = if retry {
            session
                .supervisor
                .recover_quarantine()
                .expect("quarantined ownership")
        } else if revoke {
            session.supervisor.revoke()
        } else {
            session.supervisor.reconcile()
        };
        session.next_check = Instant::now() + self.config.recheck_interval();
        session.outcome = outcome;
        let denial = session.authorization_error.take();
        if !revoke {
            self.counters.authorization_requests =
                self.counters.authorization_requests.saturating_add(1);
            if denial.is_some() {
                self.note_denial(Some(id), Some(&app));
                self.emit(EventKind::SessionRevoked, Some(id), Some(&app));
                self.note_recovery(Some(id), Some(&app));
            }
        }
        match outcome {
            Outcome::Running => {}
            Outcome::Closed => {
                self.sessions.remove(&id);
                self.emit(EventKind::SessionClosed, Some(id), Some(&app));
            }
            Outcome::Quarantined { .. } => self.note_quarantine(Some(id), Some(&app)),
        }
        Ok(outcome)
    }

    pub fn begin_shutdown(&mut self) -> Result<(), Error> {
        if self.state != ServiceState::ReadyOffline {
            return Err(Error::InvalidTransition);
        }
        self.state = ServiceState::ShuttingDown;
        Ok(())
    }

    pub fn finish_shutdown(&mut self) -> Result<(), Error> {
        if self.state != ServiceState::ShuttingDown {
            return Err(Error::InvalidTransition);
        }
        let deadline = Instant::now() + Duration::from_millis(self.config.shutdown_timeout_ms);
        for id in self.sessions.keys().copied().collect::<Vec<_>>() {
            self.drive(id, true, deadline)?;
        }
        if !self.sessions.is_empty() {
            self.state = ServiceState::Quarantined;
            return Err(Error::Recovery);
        }
        self.state = ServiceState::Stopped;
        self.emit(EventKind::Shutdown, None, None);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
