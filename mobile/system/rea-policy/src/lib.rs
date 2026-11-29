#[derive(Clone, Copy, Debug)]
pub enum Action {
    PublicRead,
    Application,
    Configure,
    Internal,
}

pub fn permits(action: Action, verified_uid: Option<u32>, admin_uid: u32) -> bool {
    match action {
        Action::PublicRead => true,
        Action::Configure => admin_uid != 0 && verified_uid == Some(admin_uid),
        Action::Application | Action::Internal => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_and_unprivileged_callers_cannot_claim_authority() {
        assert!(permits(Action::PublicRead, None, 1000));
        assert!(!permits(Action::Configure, None, 1000));
        assert!(!permits(Action::Configure, Some(1001), 1000));
        assert!(!permits(Action::Configure, Some(0), 1000));
        assert!(permits(Action::Configure, Some(1000), 1000));
        assert!(!permits(Action::Application, Some(1000), 1000));
        assert!(!permits(Action::Internal, Some(1000), 1000));
    }
}

pub mod enrollment;

pub mod network;

pub mod network_lifecycle;

pub mod network_supervisor;

pub mod network_registry;

pub mod network_backend;

pub mod network_fixture_driver;
