use rea_audit::{Event, record};
use rea_common::{BUS_NAME, Health, PATH, SystemInfo, VERSION};
use rea_config::{Error as ConfigError, MAX_VALUE, Store};
use rea_policy::{
    Action,
    enrollment::{ACTION, Enrollments, valid_id},
    permits,
};
use signal_hook::{
    consts::{SIGINT, SIGTERM},
    iterator::Signals,
};
use std::{
    fs::File,
    io::{self, Read},
    mem::MaybeUninit,
    path::Path,
    sync::Mutex,
};
use zbus::{Connection, fdo, message::Header, names::BusName};

struct Core {
    store: Mutex<Store>,
    admin_uid: u32,
}

fn map_error(error: ConfigError) -> fdo::Error {
    match error {
        ConfigError::Invalid => fdo::Error::InvalidArgs("invalid configuration value".into()),
        ConfigError::Unsupported => {
            fdo::Error::NotSupported("unsupported configuration key".into())
        }
        ConfigError::ReadOnly => fdo::Error::AccessDenied("read-only configuration key".into()),
        ConfigError::Unavailable => fdo::Error::IOError("configuration state unavailable".into()),
    }
}

fn bounded(path: &str, max: u64) -> io::Result<String> {
    let mut bytes = Vec::new();
    File::open(path)?.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(io::Error::other("system data exceeds limit"));
    }
    String::from_utf8(bytes).map_err(io::Error::other)
}

fn metric(text: &str, key: &str) -> io::Result<u64> {
    text.lines()
        .find_map(|line| line.strip_prefix(key))
        .and_then(|value| value.split_whitespace().next()?.parse().ok())
        .ok_or_else(|| io::Error::other("missing system metric"))
}

fn system_info() -> io::Result<SystemInfo> {
    let os_release = bounded("/etc/os-release", 8192)?;
    let os = os_release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .or_else(|| {
            os_release
                .lines()
                .find_map(|line| line.strip_prefix("NAME="))
        })
        .ok_or_else(|| io::Error::other("OS identity unavailable"))?;
    let cpuinfo = bounded("/proc/cpuinfo", 64 * 1024)?;
    let cpu = cpuinfo
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(key, _)| matches!(key.trim(), "model name" | "CPU part" | "Processor"))
        .map_or("unavailable", |(_, value)| value.trim());
    let mem = bounded("/proc/meminfo", 16 * 1024)?;
    let uptime = bounded("/proc/uptime", 256)?;
    let mut root = MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: the path is NUL-terminated and the output points to writable storage.
    if unsafe { libc::statvfs(c"/".as_ptr(), root.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a successful statvfs initialized the structure.
    let root = unsafe { root.assume_init() };
    Ok(SystemInfo {
        os: os.trim_matches('"').into(),
        kernel: bounded("/proc/sys/kernel/osrelease", 256)?.trim().into(),
        architecture: std::env::consts::ARCH.into(),
        cpu: cpu.into(),
        cpu_count: std::thread::available_parallelism()?
            .get()
            .try_into()
            .map_err(io::Error::other)?,
        memory_total_kib: metric(&mem, "MemTotal:")?,
        memory_available_kib: metric(&mem, "MemAvailable:")?,
        root_capacity_bytes: root.f_blocks.saturating_mul(root.f_frsize),
        root_available_bytes: root.f_bavail.saturating_mul(root.f_frsize),
        uptime_seconds: uptime
            .split('.')
            .next()
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| io::Error::other("uptime unavailable"))?,
    })
}

impl Core {
    fn store(&self) -> fdo::Result<std::sync::MutexGuard<'_, Store>> {
        self.store
            .lock()
            .map_err(|_| fdo::Error::Failed("configuration lock unavailable".into()))
    }
}

async fn verified_uid(connection: &Connection, header: &Header<'_>) -> Option<u32> {
    let sender = header.sender()?.to_owned();
    let bus = fdo::DBusProxy::new(connection).await.ok()?;
    bus.get_connection_unix_user(BusName::Unique(sender))
        .await
        .ok()
}

fn denied() -> fdo::Error {
    record(Event::Rejected);
    fdo::Error::AccessDenied("application permission denied".into())
}

impl Core {
    fn enrollments(&self) -> fdo::Result<Enrollments> {
        // SAFETY: geteuid has no pointer arguments.
        Enrollments::load(Path::new("/etc/rea-core/apps"), self.admin_uid, unsafe {
            libc::geteuid()
        })
        .map_err(|_| {
            record(Event::StateError);
            fdo::Error::IOError("application enrollment unavailable".into())
        })
    }
}

#[zbus::interface(name = "org.realinux.Mobile1.Core")]
impl Core {
    fn get_system_info(&self) -> fdo::Result<SystemInfo> {
        system_info().map_err(|_| {
            record(Event::HealthDegraded);
            fdo::Error::IOError("system metrics unavailable".into())
        })
    }

    fn get_version(&self) -> String {
        VERSION.into()
    }

    fn get_health(&self) -> fdo::Result<Health> {
        let healthy = self.store()?.healthy();
        if !healthy {
            record(Event::HealthDegraded);
        }
        Ok(Health {
            status: if healthy { "ready" } else { "degraded" }.into(),
            config_status: if healthy { "ok" } else { "unavailable" }.into(),
        })
    }

    fn list_capabilities(&self) -> Vec<String> {
        [
            "system-info",
            "config",
            "policy",
            "journal-audit",
            "application-permissions",
        ]
        .map(str::to_owned)
        .into()
    }

    fn get_config(&self, key: &str) -> fdo::Result<String> {
        if key.len() > 64 {
            record(Event::Rejected);
            return Err(fdo::Error::InvalidArgs(
                "configuration key exceeds limit".into(),
            ));
        }
        self.store()?.get(key).map_err(map_error)
    }

    async fn set_config(
        &self,
        key: &str,
        value: &str,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        let uid = verified_uid(connection, &header).await;
        if !permits(Action::Configure, uid, self.admin_uid) {
            record(Event::Rejected);
            return Err(fdo::Error::AccessDenied(
                "configuration requires the local administrator".into(),
            ));
        }
        if key.len() > 64 || value.len() > MAX_VALUE {
            record(Event::Rejected);
            return Err(fdo::Error::InvalidArgs(
                "configuration request exceeds limit".into(),
            ));
        }
        record(Event::Allowed);
        match self.store()?.set(key, value) {
            Ok(()) => {
                record(Event::Updated);
                Ok(())
            }
            Err(error) => {
                record(if error == ConfigError::Unavailable {
                    Event::StateError
                } else {
                    Event::Rejected
                });
                Err(map_error(error))
            }
        }
    }

    async fn list_applications(
        &self,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<Vec<(String, u32, bool)>> {
        if !permits(
            Action::Configure,
            verified_uid(connection, &header).await,
            self.admin_uid,
        ) {
            return Err(denied());
        }
        let store = self.store()?;
        self.enrollments()?
            .apps()
            .map(|app| {
                Ok((
                    app.id.clone(),
                    app.uid,
                    store.app_allowed(app).map_err(map_error)?,
                ))
            })
            .collect()
    }

    async fn set_application_permission(
        &self,
        id: &str,
        action: &str,
        allowed: bool,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        if !permits(
            Action::Configure,
            verified_uid(connection, &header).await,
            self.admin_uid,
        ) {
            return Err(denied());
        }
        if !valid_id(id) || action.len() > 64 {
            record(Event::Rejected);
            return Err(fdo::Error::InvalidArgs(
                "invalid application permission request".into(),
            ));
        }
        if action != ACTION {
            record(Event::Rejected);
            return Err(fdo::Error::NotSupported(
                "unsupported application action".into(),
            ));
        }
        let mut store = self.store()?;
        let enrollment = self.enrollments()?;
        let app = enrollment.named(id).ok_or_else(|| {
            record(Event::Rejected);
            fdo::Error::InvalidArgs("application is not enrolled".into())
        })?;
        store
            .set_app_allowed(app, allowed, |old| enrollment.named(&old.id) == Some(old))
            .map_err(|error| {
                record(Event::StateError);
                map_error(error)
            })?;
        record(if allowed {
            Event::PermissionGranted
        } else {
            Event::PermissionRevoked
        });
        Ok(())
    }

    async fn get_application_status(
        &self,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<String> {
        let uid = verified_uid(connection, &header).await.ok_or_else(denied)?;
        let store = self.store()?;
        let enrollment = self.enrollments()?;
        let app = enrollment.for_uid(uid).ok_or_else(denied)?;
        if !store.app_allowed(app).map_err(|error| {
            record(Event::StateError);
            map_error(error)
        })? {
            return Err(denied());
        }
        record(Event::Allowed);
        Ok(app.id.clone())
    }

    fn get_audit_status(&self) -> (bool, String) {
        (true, "journald".into())
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let admin_uid = std::env::var("REA_ADMIN_UID")?.parse::<u32>()?;
    if admin_uid == 0 {
        return Err("administrator UID must be nonzero".into());
    }
    let mut signals = Signals::new([SIGINT, SIGTERM])?;
    let store = Mutex::new(Store::open(Path::new("/var/lib/rea-core"))?);
    let connection = zruntime::block_on(
        zbus::connection::Builder::system()
            .serve_at(PATH, Core { store, admin_uid })
            .name(BUS_NAME)
            .build(),
    )?;
    record(Event::Startup);
    signals.forever().next();
    drop(connection);
    record(Event::Shutdown);
    Ok(())
}

fn main() -> std::process::ExitCode {
    if run().is_err() {
        record(Event::StateError);
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
