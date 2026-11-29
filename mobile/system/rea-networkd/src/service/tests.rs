use super::*;
use crate::{
    authorization::Registry,
    backend::{Operation, Simulation},
};
use rea_policy::{enrollment::App, network::NetworkAction, network_lifecycle::Step};
use std::cell::RefCell;

#[derive(Default)]
struct TestRegistry {
    grants: RefCell<BTreeMap<String, NetworkGrant>>,
    fail: Cell<bool>,
}

impl Registry for TestRegistry {
    fn reload(&self, app: &str, _uid: u32) -> Result<(App, NetworkGrant), Error> {
        if self.fail.get() {
            return Err(Error::Registry);
        }
        self.grants
            .borrow()
            .get(app)
            .map(|grant| (grant.enrollment.clone(), grant.clone()))
            .ok_or(Error::Denied)
    }
}

impl TestRegistry {
    fn insert(&self, id: &str, generation: char, port: u16) -> Request {
        let grant = NetworkGrant {
            enrollment: App {
                id: id.into(),
                uid: 42001,
                generation: generation.to_string().repeat(32),
            },
            destination: [10, 77, 20, 2].into(),
            port,
            action: NetworkAction::ConnectTcp,
        };
        let request = Request {
            application: id.into(),
            generation: grant.enrollment.generation.clone(),
            destination: grant.destination,
            port,
            action: grant.action,
        };
        self.grants.borrow_mut().insert(id.into(), grant);
        request
    }
}

struct StartupFailure;

impl Recovery for StartupFailure {
    fn reconcile(&mut self, _: BootScope, _: Instant) -> Result<(), Error> {
        Err(Error::Recovery)
    }
}

fn boot() -> BootScope {
    BootScope::parse(
        "12345678-1234-4234-8234-123456789abc",
        "22345678-1234-4234-8234-123456789abc",
    )
    .unwrap()
}

fn peer() -> TrustedCaller {
    TrustedCaller::test_peer(42001)
}

fn service(config: Config, owner: impl Recovery + 'static) -> (Service, Rc<TestRegistry>) {
    let registry = Rc::new(TestRegistry::default());
    (
        Service::new(config, boot(), registry.clone(), owner, |_| {}),
        registry,
    )
}

fn activate(service: &mut Service, request: Request) -> (SessionId, Simulation) {
    let simulation = Simulation::default();
    service.next_simulation = Some(simulation.clone());
    (service.request(request, peer()).unwrap(), simulation)
}

fn reconcile_now(service: &mut Service) {
    for session in service.sessions.values_mut() {
        session.next_check = Instant::now();
    }
    service.recheck_due().unwrap();
}

#[test]
fn service_validates_and_rejects_requests_until_ready_and_during_shutdown() {
    let (mut service, registry) = service(Config::default(), OfflineRecovery);
    let request = registry.insert("reader", 'a', 8443);
    assert_eq!(
        service.request(request.clone(), peer()),
        Err(Error::NotReady)
    );
    assert_eq!(service.begin_shutdown(), Err(Error::InvalidTransition));
    service.start().unwrap();
    assert_eq!(service.state(), ServiceState::ReadyOffline);
    assert_eq!(service.start(), Err(Error::InvalidTransition));
    assert_eq!(
        service.request(request.clone(), peer()),
        Err(Error::Activation)
    );
    assert_eq!(service.sessions().count(), 0);
    service.begin_shutdown().unwrap();
    assert_eq!(service.request(request, peer()), Err(Error::NotReady));
    service.finish_shutdown().unwrap();
    assert_eq!(service.state(), ServiceState::Stopped);
}

#[test]
fn startup_failure_and_invalid_configuration_never_report_ready() {
    for (config, expected) in [
        (
            Config {
                schema_version: 2,
                ..Config::default()
            },
            Error::Configuration,
        ),
        (
            Config {
                production_networking_enabled: true,
                ..Config::default()
            },
            Error::ProductionDisabled,
        ),
    ] {
        let (mut service, _) = service(config, OfflineRecovery);
        assert_eq!(service.start(), Err(expected));
        assert_eq!(service.state(), ServiceState::Failed);
        assert_eq!(service.telemetry().unwrap().recovery_attempts, 0);
    }
    let (mut failed, registry) = service(Config::default(), StartupFailure);
    assert_eq!(failed.start(), Err(Error::Recovery));
    assert_eq!(failed.state(), ServiceState::Quarantined);
    assert_eq!(
        failed.request(registry.insert("reader", 'a', 8443), peer()),
        Err(Error::NotReady)
    );
    assert_eq!(failed.telemetry().unwrap().recovery_failures, 1);
}

#[test]
fn configuration_is_bounded_and_denies_unsupported_fields_and_activation() {
    assert!(Config::read(&b"{}"[..]).is_ok());
    for input in [
        r#"{"schema_version":2}"#,
        r#"{"maximum_sessions":0}"#,
        r#"{"maximum_sessions":65}"#,
        r#"{"maximum_sessions_per_application":17}"#,
        r#"{"authorization_recheck_ms":9}"#,
        r#"{"activation_timeout_ms":0}"#,
        r#"{"shutdown_timeout_ms":60001}"#,
        r#"{"recovery_timeout_ms":-1}"#,
        r#"{"command":"/bin/sh"}"#,
        r#"{"maximum_sessions":16,"maximum_sessions":4}"#,
        r#"{"maximum_sessions":"16"}"#,
        "{",
    ] {
        assert!(
            matches!(Config::read(input.as_bytes()), Err(Error::Configuration)),
            "{input}"
        );
    }
    assert!(matches!(
        Config::read(&b"{\"production_networking_enabled\":true}"[..]),
        Err(Error::ProductionDisabled)
    ));
    assert!(Config::read(&vec![b' '; 4097][..]).is_err());
    assert!(BootScope::parse("not-a-uuid", "22345678-1234-4234-8234-123456789abc").is_err());
}

#[test]
fn authorization_checks_current_uid_generation_endpoint_and_action() {
    let (mut service, registry) = service(Config::default(), OfflineRecovery);
    service.start().unwrap();
    let request = registry.insert("reader", 'a', 8443);
    for bad in [
        Request {
            application: "unknown".into(),
            ..request.clone()
        },
        Request {
            application: "../reader".into(),
            ..request.clone()
        },
        Request {
            generation: "b".repeat(32),
            ..request.clone()
        },
        Request {
            port: 0,
            ..request.clone()
        },
        Request {
            port: 8444,
            ..request.clone()
        },
        Request {
            destination: [8, 8, 8, 8].into(),
            ..request.clone()
        },
    ] {
        assert_eq!(service.request(bad, peer()), Err(Error::Denied));
    }
    assert_eq!(
        service.request(request.clone(), TrustedCaller::test_peer(42002)),
        Err(Error::Denied)
    );
    assert!(serde_json::from_str::<NetworkAction>("\"connect_udp\"").is_err());
    registry.fail.set(true);
    assert_eq!(
        service.request(request.clone(), peer()),
        Err(Error::Registry)
    );
    registry.fail.set(false);
    let (id, simulation) = activate(&mut service, request.clone());
    assert_eq!(service.sessions().next().unwrap().id, id);
    assert!(simulation.process_running.get());
    assert!(simulation.policy_installed.get());
    assert_eq!(
        service.sessions().next().unwrap().backend,
        BackendKind::Simulated
    );
    assert_eq!(service.telemetry().unwrap().authorization_denials, 8);
    registry.grants.borrow_mut().remove("reader");
    reconcile_now(&mut service);
    assert_eq!(service.request(request, peer()), Err(Error::Denied));
    assert!(!simulation.prepared.get());
    assert!(!simulation.process_running.get());
    assert!(simulation.isolated.get());
}

#[test]
fn sessions_have_unique_ids_duplicate_and_capacity_checks_and_independent_ownership() {
    let config = Config {
        maximum_sessions: 2,
        maximum_sessions_per_application: 1,
        ..Config::default()
    };
    let (mut service, registry) = service(config, OfflineRecovery);
    service.start().unwrap();
    let request = registry.insert("reader", 'a', 8443);
    let (first, first_backend) = activate(&mut service, request.clone());
    assert_eq!(service.request(request, peer()), Err(Error::Duplicate));
    assert_eq!(
        service.request(registry.insert("reader", 'a', 8444), peer()),
        Err(Error::Capacity)
    );
    let (second, second_backend) = activate(&mut service, registry.insert("other", 'a', 8443));
    assert_ne!(first, second);
    assert_eq!(
        service.request(registry.insert("third", 'a', 8443), peer()),
        Err(Error::Capacity)
    );
    assert_eq!(
        service.recover_session(second),
        Err(Error::InvalidTransition)
    );
    assert_eq!(service.revoke(first), Ok(Outcome::Closed));
    assert!(!first_backend.prepared.get());
    assert!(second_backend.prepared.get());
    assert!(second_backend.process_running.get());
    assert_eq!(service.revoke(first), Err(Error::UnknownSession));
    service.begin_shutdown().unwrap();
    service.finish_shutdown().unwrap();
    assert!(!second_backend.prepared.get());
    assert_eq!(service.telemetry().unwrap().active_sessions, 0);
}

#[test]
fn reenrollment_cannot_inherit_live_or_quarantined_ownership() {
    let (mut service, registry) = service(Config::default(), OfflineRecovery);
    service.start().unwrap();
    let old = registry.insert("reader", 'a', 8443);
    let (old_id, old_backend) = activate(&mut service, old.clone());
    let replacement = registry.insert("reader", 'b', 8443);
    assert_eq!(service.request(old, peer()), Err(Error::Denied));
    assert_eq!(
        service.request(replacement.clone(), peer()),
        Err(Error::Duplicate)
    );
    reconcile_now(&mut service);
    assert!(old_backend.isolated.get());
    let (new_id, _) = activate(&mut service, replacement);
    assert_ne!(old_id, new_id);

    let (mut failed, registry) = self::service(Config::default(), OfflineRecovery);
    failed.start().unwrap();
    let (id, backend) = activate(&mut failed, registry.insert("reader", 'a', 8443));
    backend
        .faults
        .borrow_mut()
        .push(Operation::Step(Step::RemoveResources));
    assert!(matches!(failed.revoke(id), Ok(Outcome::Quarantined { .. })));
    assert_eq!(
        failed.request(registry.insert("reader", 'b', 8443), peer()),
        Err(Error::Duplicate)
    );
}

#[test]
fn partial_preparation_and_firewall_or_activation_failure_roll_back() {
    let (mut service, registry) = service(Config::default(), OfflineRecovery);
    service.start().unwrap();
    let request = registry.insert("reader", 'a', 8443);
    for step in [
        Step::PrepareDisconnected,
        Step::InstallFirewall,
        Step::EnableLink,
        Step::LaunchUnprivileged,
    ] {
        let sim = Simulation::default();
        sim.faults.borrow_mut().push(Operation::Step(step));
        service.next_simulation = Some(sim.clone());
        assert_eq!(
            service.request(request.clone(), peer()),
            Err(Error::Activation)
        );
        assert!(
            sim.operations
                .borrow()
                .contains(&Operation::Step(Step::RemoveResources))
        );
        assert!(!sim.prepared.get());
        assert!(!sim.process_running.get());
        assert!(sim.isolated.get());
    }
    assert_eq!(service.telemetry().unwrap().activation_failures, 4);
}

#[test]
fn supervisor_loss_uses_independent_isolation_and_keeps_ownership_across_retries() {
    let (mut service, registry) = service(Config::default(), OfflineRecovery);
    service.start().unwrap();
    let (id, sim) = activate(&mut service, registry.insert("reader", 'a', 8443));
    sim.supervisor_lost.set(true);
    sim.faults.borrow_mut().push(Operation::Disconnect);
    assert_eq!(
        service.revoke(id),
        Ok(Outcome::Quarantined {
            link_isolated: false,
            process_stopped: true
        })
    );
    assert!(!sim.isolated.get());
    assert_eq!(
        service.recover_session(id),
        Ok(Outcome::Quarantined {
            link_isolated: true,
            process_stopped: true
        })
    );
    assert!(sim.isolated.get());
    assert!(!sim.process_running.get());
    assert!(sim.prepared.get());
    assert_eq!(
        service.recover_session(id),
        Ok(Outcome::Quarantined {
            link_isolated: true,
            process_stopped: true
        })
    );
    assert_eq!(
        sim.operations
            .borrow()
            .iter()
            .filter(|op| **op == Operation::Stop)
            .count(),
        1
    );
    service.begin_shutdown().unwrap();
    assert_eq!(service.finish_shutdown(), Err(Error::Recovery));
    assert_eq!(service.state(), ServiceState::Quarantined);
    assert_eq!(service.sessions().next().unwrap().id, id);
    assert!(service.sessions().next().unwrap().failure.is_some());
    assert_eq!(service.telemetry().unwrap().quarantined_sessions, 1);
}

#[test]
fn audit_is_streamed_and_telemetry_preserves_simulation_provenance() {
    let registry = Rc::new(TestRegistry::default());
    let events = Rc::new(RefCell::new(std::collections::VecDeque::new()));
    let seen = events.clone();
    let mut service = Service::new(
        Config::default(),
        boot(),
        registry.clone(),
        OfflineRecovery,
        move |event| {
            let mut log = seen.borrow_mut();
            if log.len() == 8 {
                log.pop_front();
            }
            log.push_back((
                event.kind,
                event.session,
                event.application.map(str::to_owned),
            ));
        },
    );
    service.start().unwrap();
    let request = registry.insert("reader", 'a', 8443);
    for _ in 0..128 {
        assert_eq!(
            service.request(request.clone(), TrustedCaller::test_peer(900)),
            Err(Error::Denied)
        );
    }
    let (id, sim) = activate(&mut service, request);
    assert_eq!(
        service.telemetry().unwrap().resources,
        ResourceCounters::Unavailable
    );
    service.counters.resources = ResourceCounters::Simulated(ResourceSample {
        cpu_throttles: 1,
        ..Default::default()
    });
    assert!(matches!(
        service.telemetry().unwrap().resources,
        ResourceCounters::Simulated(_)
    ));
    sim.authorization_lost.set(true);
    reconcile_now(&mut service);
    service.begin_shutdown().unwrap();
    service.finish_shutdown().unwrap();
    let telemetry = service.telemetry().unwrap();
    assert_eq!(telemetry.authorization_denials, 129);
    assert_eq!(telemetry.active_sessions, 0);
    assert_eq!(events.borrow().len(), 8);
    assert!(events.borrow().contains(&(
        EventKind::SessionActivated,
        Some(id),
        Some("reader".into())
    )));
    assert!(
        events
            .borrow()
            .contains(&(EventKind::SessionClosed, Some(id), Some("reader".into())))
    );
    assert_eq!(events.borrow().back().unwrap().0, EventKind::Shutdown);
}
