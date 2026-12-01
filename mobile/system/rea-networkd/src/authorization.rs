use rea_policy::{
    enrollment::{App, valid_id},
    network::{NetworkAction, NetworkGrant},
    network_registry::NetworkRegistry,
};
use std::{
    fs::{self, OpenOptions},
    net::Ipv4Addr,
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::Path,
};

use crate::Error;

/// Opaque to external callers. A future in-crate transport must establish the
/// UID from authenticated OS credentials before creating this value.
#[derive(Clone, Copy)]
pub struct TrustedCaller {
    uid: u32,
}

impl TrustedCaller {
    pub(crate) fn uid(self) -> u32 {
        self.uid
    }

    #[cfg(test)]
    /// Only use on the server side of a directly accepted local connection.
    /// The UID is the kernel's connection-time identity, not message data.
    pub(crate) fn from_socket(socket: &std::os::unix::net::UnixStream) -> Result<Self, Error> {
        let mut credentials = std::mem::MaybeUninit::<libc::ucred>::uninit();
        let mut length = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: the socket is borrowed and the output buffer and length
        // pointer are valid for getsockopt for the duration of the call.
        let result = unsafe {
            libc::getsockopt(
                socket.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                credentials.as_mut_ptr().cast(),
                &mut length,
            )
        };
        if result != 0 || length as usize != std::mem::size_of::<libc::ucred>() {
            return Err(Error::Denied);
        }
        // SAFETY: successful getsockopt returned the complete ucred buffer.
        let credentials = unsafe { credentials.assume_init() };
        if credentials.pid <= 0 || credentials.uid == u32::MAX {
            return Err(Error::Denied);
        }
        Ok(Self { uid: credentials.uid })
    }

    /// Only the broker transport may construct this from a verified record.
    pub(crate) fn from_verified_record(uid: u32) -> Self {
        Self { uid }
    }

    #[cfg(test)]
    pub(crate) fn test_peer(uid: u32) -> Self {
        Self { uid }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    pub application: String,
    pub generation: String,
    pub destination: Ipv4Addr,
    pub port: u16,
    pub action: NetworkAction,
}

pub(crate) trait Registry {
    fn reload(&self, app: &str, uid: u32) -> Result<(App, NetworkGrant), Error>;
}

pub(crate) fn authorize(
    registry: &dyn Registry,
    request: &Request,
    caller: &TrustedCaller,
) -> Result<NetworkGrant, Error> {
    if !valid_id(&request.application) {
        return Err(Error::Denied);
    }
    let (app, grant) = registry.reload(&request.application, caller.uid)?;
    if app.id != request.application
        || app.generation != request.generation
        || !grant.permits(
            &app,
            Some(caller.uid),
            request.destination,
            request.port,
            request.action,
        )
    {
        return Err(Error::Denied);
    }
    Ok(grant)
}

pub(crate) struct HostRegistry {
    admin_uid: u32,
    daemon_uid: u32,
}

impl HostRegistry {
    pub(crate) fn new(admin_uid: u32, daemon_uid: u32) -> Result<Self, Error> {
        if admin_uid == 0
            || daemon_uid == 0
            || admin_uid == daemon_uid
            || [admin_uid, daemon_uid].contains(&u32::MAX)
        {
            return Err(Error::Configuration);
        }
        Ok(Self {
            admin_uid,
            daemon_uid,
        })
    }
}

impl Registry for HostRegistry {
    fn reload(&self, app: &str, uid: u32) -> Result<(App, NetworkGrant), Error> {
        let base = Path::new("/etc/rea-core");
        let unavailable = |_| Error::Registry;
        let metadata = fs::symlink_metadata(base).map_err(unavailable)?;
        if !metadata.is_dir() || metadata.uid() != 0 || metadata.mode() & 0o7777 != 0o755 {
            return Err(Error::Registry);
        }
        let lock = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(base.join("enrollment.lock"))
            .map_err(unavailable)?;
        let metadata = lock.metadata().map_err(unavailable)?;
        if !metadata.is_file()
            || metadata.uid() != 0
            || metadata.mode() & 0o7777 != 0o600
            || metadata.nlink() != 1
            || unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } != 0
        {
            return Err(Error::Registry);
        }
        NetworkRegistry::reload_authorization(base, app, Some(uid), self.admin_uid, self.daemon_uid)
            .map_err(|err| {
                if err.kind() == std::io::ErrorKind::PermissionDenied {
                    Error::Denied
                } else {
                    Error::Registry
                }
            })
    }
}
