//! Disposable guest acceptance only: actual registry records, fixed probe.
use rea_policy::{
    enrollment::Enrollments,
    network_backend::RegistryBackend,
    network_fixture_driver::FixtureSession,
    network_registry::NetworkRegistry,
    network_supervisor::{Outcome, Supervisor},
};
use std::{
    fs::{self, OpenOptions},
    io,
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::Path,
};

fn lock(path: &Path) -> io::Result<std::fs::File> {
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(file)
}

fn main() -> io::Result<()> {
    if std::env::consts::ARCH != "aarch64"
        || unsafe { libc::geteuid() } != 0
        || !fs::read_to_string("/etc/os-release")?
            .lines()
            .any(|s| s == "ID=rea-mobile")
        || !fs::read_to_string("/proc/cmdline")?
            .split_whitespace()
            .any(|s| s == "rea.network-fixture=1")
    {
        return Err(io::Error::other("disposable guest required"));
    }
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [admin, daemon] = args.as_slice() else {
        return Err(io::Error::other("expected fixture administrative and daemon UIDs"));
    };
    let admin = admin.parse().map_err(io::Error::other)?;
    let daemon = daemon.parse().map_err(io::Error::other)?;
    let base = Path::new("/etc/rea-core");
    let _fixture = lock(Path::new("/run/rea-network-fixture.lock"))?;
    let _enrollment = lock(&base.join("enrollment.lock"))?;
    let apps = Enrollments::load(&base.join("apps"), admin, daemon)?;
    let app = apps.named("netreader").ok_or_else(|| io::Error::other("missing reader"))?;
    let other = apps.named("netother").ok_or_else(|| io::Error::other("missing other"))?;
    let registry = NetworkRegistry::load(&base.join("network-grants"))?;
    let grant = registry.authorization(&apps, &app.id, Some(app.uid))
        .ok_or_else(|| io::Error::other("missing valid reader grant"))?;
    if registry.authorization(&apps, &app.id, Some(other.uid)).is_some()
        || registry.authorization(&apps, &other.id, Some(other.uid)).is_some()
    {
        return Err(io::Error::other("unexpected other grant"));
    }
    let driver = FixtureSession::new(grant.clone())?;
    let backend = RegistryBackend::new(driver, base.to_owned(), app, admin, daemon)?;
    let mut supervisor = Supervisor::new(backend, app, Some(app.uid), &grant)
        .ok_or_else(|| io::Error::other("supervisor rejected grant"))?;
    if supervisor.reconcile() != Outcome::Running {
        let _ = supervisor.revoke();
        return Err(io::Error::other("fixture session activation failed"));
    }
    println!("REA_ENROLLED_SESSION_RUNNING");
    // Simulate a committed administrative revoke while holding the same lock.
    // Never invoke a second locking process from this transaction.
    if let Err(error) = fs::remove_file(base.join("network-grants/netreader")) {
        let _ = supervisor.revoke();
        return Err(error);
    }
    if supervisor.reconcile() != Outcome::Closed {
        let _ = supervisor.recover_quarantine();
        return Err(io::Error::other("revoked session not closed"));
    }
    println!("REA_ENROLLED_SESSION_REVOKED");
    if NetworkRegistry::reload_authorization(base, &app.id, Some(app.uid), admin, daemon).is_ok() {
        return Err(io::Error::other("revoked grant still authorizes"));
    }
    println!("REA_ENROLLED_SESSION_FIXTURE_OK");
    Ok(())
}
