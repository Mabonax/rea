//! Planning contract, not an executor. A trusted supervisor must serialize
//! operations and verify kernel/process state before acknowledging a step.
use crate::{
    enrollment::App,
    network::{NetworkAction, NetworkGrant, fixture_rules},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    PrepareDisconnected,
    InstallFirewall,
    EnableLink,
    LaunchUnprivileged,
    BlockTraffic,
    DisableLink,
    StopProcess,
    RemoveResources,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Pending(Step),
    Running,
    Closed,
    Quarantined,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransitionError {
    UnexpectedAcknowledgement,
    NotRunning,
}

pub struct Lifecycle {
    enrollment: App,
    grant: NetworkGrant,
    state: State,
}

impl Lifecycle {
    pub fn new(current: &App, verified_uid: Option<u32>, grant: &NetworkGrant) -> Option<Self> {
        if !grant.permits(
            current,
            verified_uid,
            grant.destination,
            grant.port,
            NetworkAction::ConnectTcp,
        ) {
            return None;
        }
        Some(Self {
            enrollment: current.clone(),
            grant: grant.clone(),
            state: State::Pending(Step::PrepareDisconnected),
        })
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// Only available at the firewall installation step. The supervisor must
    /// independently reload current enrollment and permission under its lock.
    pub fn rules(&self, current: &App, current_grant: Option<&NetworkGrant>) -> Option<String> {
        if self.state != State::Pending(Step::InstallFirewall)
            || current != &self.enrollment
            || current_grant != Some(&self.grant)
        {
            return None;
        }
        Some(fixture_rules(current, Some(current.uid), current_grant))
    }

    /// Call before each forward operation. Losing the grant triggers isolation.
    pub fn revalidate(&mut self, current: Option<&App>, grant: Option<&NetworkGrant>) -> bool {
        if !matches!(
            self.state,
            State::Pending(
                Step::PrepareDisconnected
                    | Step::InstallFirewall
                    | Step::EnableLink
                    | Step::LaunchUnprivileged
            ) | State::Running
        ) {
            return false;
        }
        if current == Some(&self.enrollment) && grant == Some(&self.grant) {
            return true;
        }
        self.state = State::Pending(Step::BlockTraffic);
        false
    }

    pub fn revoke(&mut self) -> Result<(), TransitionError> {
        if self.state != State::Running {
            return Err(TransitionError::NotRunning);
        }
        self.state = State::Pending(Step::BlockTraffic);
        Ok(())
    }

    /// A success acknowledgement means the supervisor verified the operation,
    /// not just that a command returned zero. Failed isolation or cleanup
    /// quarantines the lifecycle; it must never be reported as safely closed.
    pub fn acknowledge(&mut self, step: Step, success: bool) -> Result<(), TransitionError> {
        if self.state != State::Pending(step) {
            return Err(TransitionError::UnexpectedAcknowledgement);
        }
        self.state = match (step, success) {
            (Step::PrepareDisconnected, true) => State::Pending(Step::InstallFirewall),
            (Step::InstallFirewall, true) => State::Pending(Step::EnableLink),
            (Step::EnableLink, true) => State::Pending(Step::LaunchUnprivileged),
            (Step::LaunchUnprivileged, true) => State::Running,
            (Step::BlockTraffic, true) => State::Pending(Step::DisableLink),
            (Step::DisableLink, true) => State::Pending(Step::StopProcess),
            (Step::StopProcess, true) => State::Pending(Step::RemoveResources),
            (Step::RemoveResources, true) => State::Closed,
            (
                Step::PrepareDisconnected
                | Step::InstallFirewall
                | Step::EnableLink
                | Step::LaunchUnprivileged,
                false,
            ) => State::Pending(Step::BlockTraffic),
            // Independent link isolation must still be attempted if nft fails.
            (Step::BlockTraffic, false) => State::Pending(Step::DisableLink),
            (Step::DisableLink | Step::StopProcess | Step::RemoveResources, false) => {
                State::Quarantined
            }
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn grant() -> NetworkGrant {
        NetworkGrant {
            enrollment: App {
                id: "reader".into(),
                uid: 42001,
                generation: "a".repeat(32),
            },
            destination: Ipv4Addr::new(10, 77, 20, 2),
            port: 8443,
            action: NetworkAction::ConnectTcp,
        }
    }

    fn lifecycle(g: &NetworkGrant) -> Lifecycle {
        Lifecycle::new(&g.enrollment, Some(g.enrollment.uid), g).unwrap()
    }

    #[test]
    fn cannot_enable_link_before_firewall() {
        let g = grant();
        let mut l = lifecycle(&g);
        assert!(Lifecycle::new(&g.enrollment, None, &g).is_none());
        assert_eq!(
            l.acknowledge(Step::EnableLink, true),
            Err(TransitionError::UnexpectedAcknowledgement)
        );
        assert!(l.rules(&g.enrollment, Some(&g)).is_none());
        l.acknowledge(Step::PrepareDisconnected, true).unwrap();
        assert!(
            l.rules(&g.enrollment, Some(&g))
                .unwrap()
                .contains("meta skuid 42001")
        );
        assert!(l.rules(&g.enrollment, None).is_none());
        l.acknowledge(Step::InstallFirewall, true).unwrap();
        l.acknowledge(Step::EnableLink, true).unwrap();
        l.acknowledge(Step::LaunchUnprivileged, true).unwrap();
        assert_eq!(l.state(), State::Running);
    }

    #[test]
    fn lost_grant_and_failed_setup_require_isolation() {
        let g = grant();
        let mut l = lifecycle(&g);
        assert!(!l.revalidate(Some(&g.enrollment), None));
        assert_eq!(l.state(), State::Pending(Step::BlockTraffic));
        let mut l = lifecycle(&g);
        l.acknowledge(Step::PrepareDisconnected, true).unwrap();
        l.acknowledge(Step::InstallFirewall, false).unwrap();
        assert_eq!(l.state(), State::Pending(Step::BlockTraffic));
        l.acknowledge(Step::BlockTraffic, false).unwrap();
        assert_eq!(l.state(), State::Pending(Step::DisableLink));
        l.acknowledge(Step::DisableLink, false).unwrap();
        assert_eq!(l.state(), State::Quarantined);
        assert!(l.acknowledge(Step::RemoveResources, true).is_err());
    }

    #[test]
    fn closed_requires_verified_isolation_stop_and_cleanup() {
        let g = grant();
        let mut l = lifecycle(&g);
        for step in [
            Step::PrepareDisconnected,
            Step::InstallFirewall,
            Step::EnableLink,
            Step::LaunchUnprivileged,
        ] {
            l.acknowledge(step, true).unwrap();
        }
        l.revoke().unwrap();
        for step in [
            Step::BlockTraffic,
            Step::DisableLink,
            Step::StopProcess,
            Step::RemoveResources,
        ] {
            l.acknowledge(step, true).unwrap();
        }
        assert_eq!(l.state(), State::Closed);
    }
}
