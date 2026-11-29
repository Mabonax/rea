//! Synchronous orchestration boundary. Not a Linux backend or IPC service.
//! The trusted caller must hold the enrollment/session lock for each call.
//! Backend operations must be bounded, idempotent and verify actual state.
use crate::{
    enrollment::App,
    network::NetworkGrant,
    network_lifecycle::{Lifecycle, State, Step},
};

pub trait Backend {
    type Error;
    /// Reload both records from the trusted registry, not client input.
    fn authorization(&mut self) -> Result<(App, NetworkGrant), Self::Error>;
    /// Perform and verify an operation for the bound session only.
    fn execute(&mut self, step: Step, rules: Option<&str>) -> Result<(), Self::Error>;
    /// Independent emergency operations must not rely on the failed path.
    fn emergency_disconnect(&mut self) -> Result<(), Self::Error>;
    fn emergency_stop(&mut self) -> Result<(), Self::Error>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Running,
    Closed,
    Quarantined {
        link_isolated: bool,
        process_stopped: bool,
    },
}

pub struct Supervisor {
    lifecycle: Lifecycle,
    emergency: Option<Outcome>,
}

impl Supervisor {
    pub fn new(app: &App, verified_uid: Option<u32>, grant: &NetworkGrant) -> Option<Self> {
        Some(Self {
            lifecycle: Lifecycle::new(app, verified_uid, grant)?,
            emergency: None,
        })
    }

    /// Drives the finite transition sequence, rechecking authorization before
    /// each activation operation and before returning a running session.
    pub fn reconcile<B: Backend>(&mut self, backend: &mut B) -> Outcome {
        if let Some(outcome) = self.emergency {
            return outcome;
        }
        loop {
            let state = self.lifecycle.state();
            let forward = matches!(
                state,
                State::Running
                    | State::Pending(
                        Step::PrepareDisconnected
                            | Step::InstallFirewall
                            | Step::EnableLink
                            | Step::LaunchUnprivileged
                    )
            );
            let mut rules = None;
            if forward {
                match backend.authorization() {
                    Ok((app, grant)) => {
                        if !self.lifecycle.revalidate(Some(&app), Some(&grant)) {
                            continue;
                        }
                        if state == State::Pending(Step::InstallFirewall) {
                            rules = self.lifecycle.rules(&app, Some(&grant));
                            if rules.is_none() {
                                self.lifecycle
                                    .acknowledge(Step::InstallFirewall, false)
                                    .expect("matching pending step");
                                continue;
                            }
                        }
                    }
                    Err(_) => {
                        self.lifecycle.revalidate(None, None);
                        continue;
                    }
                }
            }
            match state {
                State::Running => return Outcome::Running,
                State::Closed => return Outcome::Closed,
                State::Quarantined => {
                    // Attempt both even if the first fails. Never claim closure.
                    let link_isolated = backend.emergency_disconnect().is_ok();
                    let process_stopped = backend.emergency_stop().is_ok();
                    let outcome = Outcome::Quarantined {
                        link_isolated,
                        process_stopped,
                    };
                    self.emergency = Some(outcome);
                    return outcome;
                }
                State::Pending(step) => {
                    let success = backend.execute(step, rules.as_deref()).is_ok();
                    self.lifecycle
                        .acknowledge(step, success)
                        .expect("matching pending step");
                }
            }
        }
    }

    pub fn revoke<B: Backend>(&mut self, backend: &mut B) -> Outcome {
        if self.lifecycle.state() == State::Running {
            self.lifecycle.revoke().expect("running session");
        } else if matches!(self.lifecycle.state(), State::Pending(_)) {
            self.lifecycle.revalidate(None, None);
        }
        self.reconcile(backend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::NetworkAction;

    struct Fake {
        grant: NetworkGrant,
        authorized: bool,
        calls: Vec<Step>,
        fail: Vec<Step>,
        emergency_calls: Vec<&'static str>,
        lose_after: Option<Step>,
    }

    impl Backend for Fake {
        type Error = ();

        fn authorization(&mut self) -> Result<(App, NetworkGrant), ()> {
            if !self.authorized {
                return Err(());
            }
            Ok((self.grant.enrollment.clone(), self.grant.clone()))
        }

        fn execute(&mut self, step: Step, rules: Option<&str>) -> Result<(), ()> {
            self.calls.push(step);
            if step == Step::InstallFirewall {
                assert!(rules.unwrap().contains("meta skuid 42001"));
            } else {
                assert!(rules.is_none());
            }
            if self.lose_after == Some(step) {
                self.authorized = false;
            }
            if self.fail.contains(&step) {
                Err(())
            } else {
                Ok(())
            }
        }

        fn emergency_disconnect(&mut self) -> Result<(), ()> {
            self.emergency_calls.push("disconnect");
            Err(())
        }

        fn emergency_stop(&mut self) -> Result<(), ()> {
            self.emergency_calls.push("stop");
            Ok(())
        }
    }

    fn setup() -> (Supervisor, Fake) {
        let grant = NetworkGrant {
            enrollment: App {
                id: "reader".into(),
                uid: 42001,
                generation: "a".repeat(32),
            },
            destination: "10.77.20.2".parse().unwrap(),
            port: 8443,
            action: NetworkAction::ConnectTcp,
        };
        let supervisor = Supervisor::new(&grant.enrollment, Some(42001), &grant).unwrap();
        (
            supervisor,
            Fake {
                grant,
                authorized: true,
                calls: Vec::new(),
                fail: Vec::new(),
                emergency_calls: Vec::new(),
                lose_after: None,
            },
        )
    }

    #[test]
    fn starts_and_revokes_in_order() {
        let (mut s, mut b) = setup();
        assert_eq!(s.reconcile(&mut b), Outcome::Running);
        assert_eq!(s.revoke(&mut b), Outcome::Closed);
        assert_eq!(
            b.calls,
            [
                Step::PrepareDisconnected,
                Step::InstallFirewall,
                Step::EnableLink,
                Step::LaunchUnprivileged,
                Step::BlockTraffic,
                Step::DisableLink,
                Step::StopProcess,
                Step::RemoveResources,
            ]
        );
    }

    #[test]
    fn authorization_loss_before_activation_prevents_link_enable() {
        let (mut s, mut b) = setup();
        b.lose_after = Some(Step::InstallFirewall);
        assert_eq!(s.reconcile(&mut b), Outcome::Closed);
        assert!(!b.calls.contains(&Step::EnableLink));
        assert!(!b.calls.contains(&Step::LaunchUnprivileged));
    }

    #[test]
    fn emergency_attempts_both_paths_and_never_claims_closure() {
        let (mut s, mut b) = setup();
        b.fail = vec![Step::BlockTraffic, Step::DisableLink];
        assert_eq!(s.reconcile(&mut b), Outcome::Running);
        let expected = Outcome::Quarantined {
            link_isolated: false,
            process_stopped: true,
        };
        assert_eq!(s.revoke(&mut b), expected);
        assert_eq!(b.emergency_calls, ["disconnect", "stop"]);
        assert_eq!(s.reconcile(&mut b), expected);
        assert_eq!(b.emergency_calls.len(), 2);
    }

    #[test]
    fn revoke_before_start_never_activates() {
        let (mut s, mut b) = setup();
        assert_eq!(s.revoke(&mut b), Outcome::Closed);
        assert!(!b.calls.contains(&Step::PrepareDisconnected));
        assert!(!b.calls.contains(&Step::EnableLink));
    }
}
