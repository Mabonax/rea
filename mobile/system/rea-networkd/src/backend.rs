use crate::{
    Error, Request, TrustedCaller,
    authorization::{Registry, authorize},
};
use rea_policy::{
    enrollment::App, network::NetworkGrant, network_lifecycle::Step, network_supervisor::Backend,
};
use std::{cell::Cell, rc::Rc, time::Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SessionFailure {
    pub operation: Option<Step>,
    pub reason: Error,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Operation {
    Step(Step),
    Disconnect,
    Stop,
}

pub(crate) struct SessionBackend {
    registry: Rc<dyn Registry>,
    request: Request,
    caller: TrustedCaller,
    pub(crate) failure: Rc<Cell<Option<SessionFailure>>>,
    pub(crate) deadline: Rc<Cell<Instant>>,
    pub(crate) authorization_error: Rc<Cell<Option<Error>>>,
    #[cfg(test)]
    simulation: Option<Simulation>,
}

#[cfg(test)]
#[derive(Clone, Default)]
pub(crate) struct Simulation {
    pub(crate) operations: Rc<std::cell::RefCell<Vec<Operation>>>,
    pub(crate) faults: Rc<std::cell::RefCell<Vec<Operation>>>,
    pub(crate) authorization_lost: Rc<Cell<bool>>,
    pub(crate) supervisor_lost: Rc<Cell<bool>>,
    pub(crate) prepared: Rc<Cell<bool>>,
    pub(crate) isolated: Rc<Cell<bool>>,
    pub(crate) policy_installed: Rc<Cell<bool>>,
    pub(crate) process_running: Rc<Cell<bool>>,
}

impl SessionBackend {
    pub(crate) fn offline(
        registry: Rc<dyn Registry>,
        request: Request,
        caller: TrustedCaller,
        deadline: Instant,
    ) -> Self {
        Self {
            registry,
            request,
            caller,
            failure: Rc::new(Cell::new(None)),
            deadline: Rc::new(Cell::new(deadline)),
            authorization_error: Rc::new(Cell::new(None)),
            #[cfg(test)]
            simulation: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn simulate(&mut self, simulation: Simulation) {
        self.simulation = Some(simulation);
    }

    fn operation(&self, operation: Operation, activation: bool) -> Result<(), Error> {
        let result = if Instant::now() >= self.deadline.get() {
            Err(Error::Timeout)
        } else {
            self.perform(operation, activation)
        };
        if let Err(reason) = result {
            let step = match operation {
                Operation::Step(step) => Some(step),
                _ => None,
            };
            self.failure.set(Some(SessionFailure {
                operation: step,
                reason,
            }));
        }
        result
    }

    fn perform(&self, operation: Operation, activation: bool) -> Result<(), Error> {
        #[cfg(test)]
        if let Some(simulation) = &self.simulation {
            let mut log = simulation.operations.borrow_mut();
            if log.len() == 64 {
                log.remove(0);
            }
            log.push(operation);
            if simulation.supervisor_lost.get() && matches!(operation, Operation::Step(_)) {
                return Err(Error::Recovery);
            }
            let fault = simulation
                .faults
                .borrow()
                .iter()
                .position(|fault| *fault == operation);
            if operation == Operation::Step(Step::PrepareDisconnected) {
                // Preparation may acquire resources before reporting a failure.
                simulation.prepared.set(true);
                simulation.isolated.set(true);
            }
            if let Some(index) = fault {
                simulation.faults.borrow_mut().remove(index);
                return Err(if activation {
                    Error::Activation
                } else {
                    Error::Recovery
                });
            }
            match operation {
                Operation::Step(Step::InstallFirewall)
                    if simulation.prepared.get() && simulation.isolated.get() =>
                {
                    simulation.policy_installed.set(true);
                }
                Operation::Step(Step::EnableLink) if simulation.policy_installed.get() => {
                    simulation.isolated.set(false);
                }
                Operation::Step(Step::LaunchUnprivileged)
                    if simulation.policy_installed.get() && !simulation.isolated.get() =>
                {
                    simulation.process_running.set(true);
                }
                Operation::Step(
                    Step::InstallFirewall | Step::EnableLink | Step::LaunchUnprivileged,
                ) => {
                    return Err(Error::Activation);
                }
                Operation::Step(Step::BlockTraffic) => simulation.policy_installed.set(false),
                Operation::Step(Step::DisableLink) | Operation::Disconnect => {
                    simulation.isolated.set(true)
                }
                Operation::Step(Step::StopProcess) | Operation::Stop => {
                    simulation.process_running.set(false)
                }
                Operation::Step(Step::RemoveResources)
                    if simulation.isolated.get() && !simulation.process_running.get() =>
                {
                    simulation.policy_installed.set(false);
                    simulation.prepared.set(false);
                }
                Operation::Step(Step::RemoveResources) => return Err(Error::Recovery),
                _ => {}
            }
            return Ok(());
        }
        let _ = operation;
        if activation {
            Err(Error::ProductionDisabled)
        } else {
            Ok(())
        }
    }
}

impl Backend for SessionBackend {
    type Error = Error;

    fn authorization(&mut self) -> Result<(App, NetworkGrant), Error> {
        #[cfg(test)]
        let injected_loss = self
            .simulation
            .as_ref()
            .is_some_and(|s| s.authorization_lost.get());
        #[cfg(not(test))]
        let injected_loss = false;
        let result = if Instant::now() >= self.deadline.get() {
            Err(Error::Timeout)
        } else if injected_loss {
            Err(Error::Denied)
        } else {
            authorize(self.registry.as_ref(), &self.request, &self.caller)
        };
        if let Err(reason) = result {
            self.authorization_error.set(Some(reason));
            self.failure.set(Some(SessionFailure {
                operation: None,
                reason,
            }));
        }
        result.map(|grant| (grant.enrollment.clone(), grant))
    }

    fn execute(&mut self, step: Step, rules: Option<&str>) -> Result<(), Error> {
        if (step == Step::InstallFirewall) != rules.is_some() {
            return Err(Error::Activation);
        }
        let activation = matches!(
            step,
            Step::PrepareDisconnected
                | Step::InstallFirewall
                | Step::EnableLink
                | Step::LaunchUnprivileged
        );
        self.operation(Operation::Step(step), activation)
    }

    fn emergency_disconnect(&mut self) -> Result<(), Error> {
        self.operation(Operation::Disconnect, false)
    }

    fn emergency_stop(&mut self) -> Result<(), Error> {
        self.operation(Operation::Stop, false)
    }
}
