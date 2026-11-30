use rea_networkd::{BootScope, Config, Error, Service};
use signal_hook::{
    consts::{SIGINT, SIGTERM},
    iterator::Signals,
};
use std::{
    ffi::OsStr, fs::OpenOptions, io, os::unix::fs::OpenOptionsExt, path::Path, process::ExitCode,
};

const USAGE: &str = "usage: rea-networkd --version | (--check-config | --offline | --offline-dbus) [--config PATH]";

fn load(path: Option<&Path>) -> Result<Config, Error> {
    let Some(path) = path else {
        return Ok(Config::default());
    };
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|_| Error::Configuration)?;
    if !file.metadata().map_err(|_| Error::Configuration)?.is_file() {
        return Err(Error::Configuration);
    }
    Config::read(file)
}

fn run(mode: &OsStr, path: Option<&Path>) -> Result<(), Box<dyn std::error::Error>> {
    let config = load(path)?;
    if mode == "--check-config" {
        println!("Configuration valid for offline operation");
        return Ok(());
    }
    let mut signals = Signals::new([SIGINT, SIGTERM])?;
    let mut service = Service::offline(config, BootScope::local()?, |event| event.journal());
    service.start()?;
    let publisher = rea_networkd::dbus::StatusPublisher::new(&service);
    // Publish only after offline initialization. Withdraw before shutdown.
    let connection = if mode == "--offline-dbus" {
        let admin_uid = std::env::var("REA_ADMIN_UID")?.parse::<u32>()?;
        // Offline bus service must never execute with root privileges or
        // share the administrator's identity. The system bus restricts ownership.
        let daemon_uid = unsafe { libc::geteuid() };
        if daemon_uid == 0 || daemon_uid == admin_uid {
            return Err(Error::Configuration.into());
        }
        let status = rea_networkd::dbus::NetworkStatus::new(admin_uid, daemon_uid, publisher.clone())?;
        Some(zruntime::block_on(
            zbus::connection::Builder::system()
                .serve_at(rea_networkd::dbus::PATH, status)
                .name(rea_networkd::dbus::BUS_NAME)
                .build(),
        )?)
    } else {
        None
    };
    if signals.forever().next().is_none() {
        return Err(io::Error::other("signal iterator stopped").into());
    }
    service.begin_shutdown()?;
    publisher.publish(&service)?;
    drop(connection);
    service.finish_shutdown()?;
    publisher.publish(&service)?;
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.as_slice() == ["--version"] {
        println!("rea-networkd {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let (mode, path) = match args.as_slice() {
        [mode] if matches!(mode.to_str(), Some("--offline" | "--check-config" | "--offline-dbus")) => (mode, None),
        [mode, flag, path]
            if matches!(mode.to_str(), Some("--offline" | "--check-config" | "--offline-dbus"))
                && flag == "--config" =>
        {
            (mode, Some(Path::new(path)))
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(mode, path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rea-networkd: {error}");
            ExitCode::FAILURE
        }
    }
}
